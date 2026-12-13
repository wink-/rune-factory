//! Offline index of public Rust declarations from committed Git blobs.
//! No compilation, procedural macro execution, working-tree reads or network.
use crate::{Result, source};
use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
};
use syn::{ImplItem, Item, Visibility, spanned::Spanned};

pub fn crate_name(name: &str) -> Result<&str> {
    if (name == "rune" || name.starts_with("rune-"))
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        Ok(name)
    } else {
        Err("expected rune or a rune-* crate name".into())
    }
}

struct Entry {
    path: String,
    line: usize,
    signature: String,
    docs: String,
    cfg: Vec<String>,
    normalized: String,
}
struct Index {
    rev: String,
    root: PathBuf,
    entries: BTreeMap<String, Vec<Entry>>,
    skipped: Vec<String>,
}
impl Index {
    fn location(&self, name: &str, e: &Entry) -> Value {
        json!({"symbol":name,"kind":"source","path":e.path,"line":e.line,"code":e.signature,"docs":e.docs,"cfg":e.cfg,
            "url":format!("{}/blob/{}/{}#L{}",source::REPO,self.rev,e.path,e.line)})
    }
    fn add(&mut self, name: String, entry: Entry) {
        self.entries.entry(name).or_default().push(entry);
    }
    fn methods(&mut self, file: &File<'_>, owner: &str, block: &syn::ItemImpl) {
        for item in &block.items {
            match item {
                ImplItem::Fn(f) if public(&f.vis) => {
                    let sig = &f.sig;
                    let code = file.text.get(sig.span().byte_range()).unwrap_or("");
                    let normalized = sig.to_token_stream().to_string();
                    let signature = if code.contains("fn ") {
                        code.split_whitespace().collect::<Vec<_>>().join(" ")
                    } else {
                        normalized.clone()
                    };
                    self.add(
                        format!("{owner}::{}", sig.ident),
                        Entry {
                            path: file.path.into(),
                            line: sig.ident.span().start().line,
                            signature: format!("pub {signature}"),
                            normalized,
                            cfg: gates(&block.attrs, &f.attrs),
                            docs: docs(&f.attrs),
                        },
                    );
                }
                ImplItem::Macro(m) => {
                    self.generated(file, owner, &m.mac, &gates(&block.attrs, &m.attrs))
                }
                _ => {}
            }
        }
    }

    // Rune's declarative setters and context forwarders have regular signatures.
    // Handle only these known forms. Never evaluate arbitrary macro bodies.
    fn generated(&mut self, file: &File<'_>, owner: &str, mac: &syn::Macro, inherited: &[String]) {
        let Some(kind) = mac.path.segments.last().map(|p| p.ident.to_string()) else {
            return;
        };
        let tokens: Vec<_> = mac.tokens.clone().into_iter().collect();
        if kind == "cx_core_forwarders" {
            let mutable = tokens.get(1).is_some_and(|t| t.to_string() == "mut");
            let mut start = 2;
            for (i, t) in tokens.iter().enumerate().skip(start) {
                if matches!(t, TokenTree::Punct(p) if p.as_char()==';') {
                    let declaration: TokenStream = tokens[start..=i].iter().cloned().collect();
                    start = i + 1;
                    if let Ok(f) = syn::parse2::<syn::ForeignItemFn>(declaration)
                        && public(&f.vis)
                    {
                        let mut sig = f.sig;
                        let arg = if mutable {
                            syn::parse_quote!(&mut self)
                        } else {
                            syn::parse_quote!(&self)
                        };
                        sig.inputs.insert(0, arg);
                        let normalized = sig.to_token_stream().to_string();
                        self.add(
                            format!("{owner}::{}", sig.ident),
                            Entry {
                                path: file.path.into(),
                                line: sig.ident.span().start().line,
                                signature: format!("pub {normalized}"),
                                normalized,
                                cfg: inherited
                                    .iter()
                                    .cloned()
                                    .chain(gates(&[], &f.attrs))
                                    .collect(),
                                docs: docs(&f.attrs),
                            },
                        );
                    }
                }
            }
        } else if owner == "El"
            && matches!(
                kind.as_str(),
                "el_setter_pairs" | "el_cold_setters" | "el_setters"
            )
        {
            for (idx, t) in tokens.iter().enumerate() {
                let TokenTree::Group(g) = t else { continue };
                if g.delimiter() != proc_macro2::Delimiter::Bracket {
                    continue;
                }
                let Some(TokenTree::Ident(first)) = tokens.get(idx + 1) else {
                    continue;
                };
                let pair =
                    matches!(tokens.get(idx+2),Some(TokenTree::Punct(p)) if p.as_char()=='/');
                let Some(TokenTree::Group(params)) = tokens.get(idx + if pair { 4 } else { 2 })
                else {
                    continue;
                };
                if params.delimiter() != proc_macro2::Delimiter::Parenthesis {
                    continue;
                }
                let args = params.stream().to_string();
                let sep = if args.is_empty() { "" } else { ", " };
                for (name, recv, result) in [
                    (Some(first.to_string()), "mut self", " -> Self"),
                    (
                        pair.then(|| tokens[idx + 3].to_string()),
                        "&mut self",
                        " -> &mut Self",
                    ),
                ] {
                    let Some(name) = name else { continue };
                    let signature = format!("pub fn {name}({recv}{sep}{args}){result}");
                    let normalized =
                        syn::parse_str::<syn::Signature>(signature.trim_start_matches("pub "))
                            .map(|s| s.to_token_stream().to_string())
                            .unwrap_or_else(|_| signature.clone());
                    self.add(
                        format!("{owner}::{name}"),
                        Entry {
                            path: file.path.into(),
                            line: first.span().start().line,
                            signature,
                            normalized,
                            docs: String::new(),
                            cfg: inherited.to_vec(),
                        },
                    );
                }
            }
        }
    }
    fn parse(&mut self, file: &File<'_>, wanted: Option<&str>) {
        let Ok(ast) = syn::parse_file(file.text) else {
            self.skipped.push(file.path.into());
            return;
        };
        for item in ast.items {
            if wanted.is_none() {
                let declaration = match &item {
                    Item::Enum(v) if public(&v.vis) => Some(("enum", &v.ident, &v.attrs)),
                    Item::Struct(v) if public(&v.vis) => Some(("struct", &v.ident, &v.attrs)),
                    Item::Trait(v) if public(&v.vis) => Some(("trait", &v.ident, &v.attrs)),
                    Item::Type(v) if public(&v.vis) => Some(("type", &v.ident, &v.attrs)),
                    _ => None,
                };
                if let Some((kind, ident, attrs)) = declaration {
                    let signature = format!("pub {kind} {ident}");
                    self.add(
                        ident.to_string(),
                        Entry {
                            path: file.path.into(),
                            line: ident.span().start().line,
                            normalized: signature.clone(),
                            signature,
                            docs: docs(attrs),
                            cfg: gates(&[], attrs),
                        },
                    );
                }
            }
            match item {
                Item::Impl(block) if block.trait_.is_none() => {
                    if let syn::Type::Path(ty) = &*block.self_ty
                        && let Some(seg) = ty.path.segments.last()
                    {
                        let owner = seg.ident.to_string();
                        if wanted.is_none_or(|ty| ty == owner) {
                            self.methods(file, &owner, &block)
                        }
                    }
                }
                Item::Fn(f) if public(&f.vis) && wanted.is_none() => {
                    let signature = f.sig.to_token_stream().to_string();
                    self.add(
                        f.sig.ident.to_string(),
                        Entry {
                            path: file.path.into(),
                            line: f.sig.ident.span().start().line,
                            signature: format!("pub {signature}"),
                            normalized: signature,
                            cfg: gates(&[], &f.attrs),
                            docs: docs(&f.attrs),
                        },
                    );
                }
                _ => {}
            }
        }
    }
}

fn public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}
fn gates(parent: &[syn::Attribute], own: &[syn::Attribute]) -> Vec<String> {
    parent
        .iter()
        .chain(own)
        .filter(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
        .map(|a| a.meta.to_token_stream().to_string())
        .collect()
}

fn docs(attrs: &[syn::Attribute]) -> String {
    let mut summary = String::new();
    for attr in attrs {
        if attr.path().is_ident("doc")
            && let syn::Meta::NameValue(pair) = &attr.meta
            && let syn::Expr::Lit(l) = &pair.value
            && let syn::Lit::Str(s) = &l.lit
        {
            let value = s.value();
            for line in value.split('\n').map(str::trim) {
                if line.is_empty() {
                    if !summary.is_empty() {
                        return summary;
                    }
                } else {
                    if !summary.is_empty() {
                        summary.push(' ');
                    }
                    summary.push_str(line);
                }
            }
        }
    }
    summary
}
struct File<'a> {
    path: &'a str,
    text: &'a str,
}

fn index(sha: &str, krate: &str, wanted: Option<&str>) -> Result<Index> {
    let rev = source::revision(sha)?;
    let root = source::checkout(&rev)?;
    let mut out = Index {
        rev,
        root,
        entries: BTreeMap::new(),
        skipped: vec![],
    };
    let git = || {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&out.root);
        cmd
    };
    let listing = git()
        .args([
            "ls-tree",
            "-r",
            &out.rev,
            "--",
            &format!("crates/{krate}/src"),
        ])
        .output()?;
    if !listing.status.success() || listing.stdout.is_empty() {
        return Err(format!("missing sources for {krate} at {sha}").into());
    }
    let mut child = git()
        .arg("cat-file")
        .arg("--batch")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let result = (|| -> Result<()> {
        for line in std::str::from_utf8(&listing.stdout)?.lines() {
            let Some((meta, path)) = line.split_once('\t') else {
                continue;
            };
            if !path.ends_with(".rs")
                || path.ends_with("tests.rs")
                || path.contains("/tests/")
                || !meta.contains(" blob ")
            {
                continue;
            }
            writeln!(input, "{}", meta.split_whitespace().last().unwrap())?;
            input.flush()?;
            let mut header = String::new();
            output.read_line(&mut header)?;
            let size: usize = header
                .split_whitespace()
                .nth(2)
                .ok_or("missing Rune source blob")?
                .parse()?;
            if size > 32 * 1024 * 1024 {
                return Err("oversized source".into());
            }
            let mut buf = vec![0; size + 1];
            output.read_exact(&mut buf)?;
            let text = std::str::from_utf8(&buf[..size])?;
            if wanted.is_some_and(|name| {
                !text.contains(name)
                    || !text.lines().any(|line| {
                        line.trim_start().starts_with("impl")
                            && (line.contains(name) || !line.contains('{'))
                    })
            }) {
                continue;
            }
            if text.contains("pub ") || text.contains("impl ") || text.contains("impl<") {
                out.parse(&File { path, text }, wanted);
            }
        }
        Ok(())
    })();
    drop(input);
    drop(output);
    let status = child.wait()?;
    result?;
    if !status.success() {
        return Err("git cat-file failed".into());
    }
    Ok(out)
}

fn compare(a: Index, b: Index, limit: usize, machine: bool) -> Result<()> {
    let mut added = vec![];
    let mut removed = vec![];
    let mut changed = vec![];
    for (name, group) in &a.entries {
        if let Some(other) = b.entries.get(name) {
            let signature = |g: &Vec<Entry>| {
                let mut v: Vec<_> = g.iter().map(|e| e.normalized.clone()).collect();
                v.sort();
                v
            };
            if signature(group) != signature(other) {
                changed.push(json!({"symbol":name,"before":group.iter().map(|e|a.location(name,e)).collect::<Vec<_>>(),
                    "after":other.iter().map(|e|b.location(name,e)).collect::<Vec<_>>() }));
            }
        } else {
            removed.push(a.location(name, &group[0]))
        }
    }
    for (name, group) in &b.entries {
        if !a.entries.contains_key(name) {
            added.push(b.location(name, &group[0]))
        }
    }
    let totals = json!({"added":added.len(),"removed":removed.len(),"changed":changed.len()});
    for group in [&mut added, &mut removed, &mut changed] {
        group.truncate(limit)
    }
    if machine {
        println!(
            "{}",
            json!({"before":a.rev,"after":b.rev,"totals":totals,"added":added,"removed":removed,"changed":changed,
        "skipped_before":a.skipped,"skipped_after":b.skipped})
        )
    } else {
        println!("{}..{} {totals}", a.rev, b.rev);
        for (tag, items) in [("+", added), ("-", removed), ("~", changed)] {
            for entry in items {
                println!("{tag} {}", entry["symbol"].as_str().unwrap())
            }
        }
        if !a.skipped.is_empty() || !b.skipped.is_empty() {
            eprintln!("Skipped unparsed files {:?} {:?}", a.skipped, b.skipped)
        }
    }
    Ok(())
}

pub fn run(
    name: &str,
    args: &[&str],
    methods: bool,
    limit: Option<usize>,
    krate: &str,
    machine: bool,
) -> Result<()> {
    let krate = crate_name(krate)?;
    let limit = limit.unwrap_or(usize::MAX);
    if name == "--diff" {
        let [range] = args else {
            return Err("use rf api --diff SHA..SHA".into());
        };
        let (a, b) = range.split_once("..").ok_or("expected SHA..SHA")?;
        if methods {
            return Err("choose --methods or --diff".into());
        }
        return compare(
            index(a, krate, None)?,
            index(b, krate, None)?,
            limit,
            machine,
        );
    }
    let owner = if methods {
        name
    } else {
        name.split_once("::").ok_or("use Type::member")?.0
    };
    if syn::parse_str::<syn::Ident>(owner).is_err() {
        return Err("invalid type identifier".into());
    }
    let pin = source::resolve(args)?;
    let idx = index(&pin, krate, Some(owner))?;
    let mut hits = vec![];
    for (key, entries) in &idx.entries {
        if methods || key == name {
            hits.extend(entries.iter().map(|e| idx.location(key, e)))
        }
    }
    let next = if methods {
        hits.first()
            .map(|h| {
                format!(
                    "rf api {} --crate {krate} --rev {pin}",
                    h["symbol"].as_str().unwrap()
                )
            })
            .unwrap_or_default()
    } else {
        format!("rf api {owner} --methods --crate {krate} --rev {pin}")
    };
    let total = hits.len();
    if total == 0 {
        return Err(format!("no indexed public method for {name} at {pin}. {} unparsed files. Try rf api {owner} --methods --crate {krate} --rev {pin} or a plain identifier search.",idx.skipped.len()).into());
    }
    hits.truncate(limit);
    if machine {
        println!(
            "{}",
            json!({"rev":pin,"root":idx.root,"total":total,"matches":hits,"skipped":idx.skipped,"next":next})
        )
    } else {
        println!("Rune {pin} · {total} matches");
        for hit in hits {
            println!(
                "{}:{}  {}\n  {}",
                hit["path"].as_str().unwrap(),
                hit["line"],
                hit["code"].as_str().unwrap(),
                hit["docs"].as_str().unwrap()
            );
            for gate in hit["cfg"].as_array().unwrap() {
                println!("  #[{}]", gate.as_str().unwrap());
            }
            println!("  {}", hit["url"].as_str().unwrap());
        }
        println!("Next lookup: {next}");
        if !idx.skipped.is_empty() {
            eprintln!("Skipped {:?}", idx.skipped)
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexes_real_methods_and_recognized_setters_without_executing_macros() {
        let mut index = Index {
            rev: "0".repeat(40),
            root: ".".into(),
            entries: BTreeMap::new(),
            skipped: vec![],
        };
        let src = r#"
            /// # pub fn fake() {}
            pub struct El;
            impl El{
                /// Focus the control.
                pub fn focusable(mut self,
                    enabled:bool)->Self {self}
                fn internal(&self){}
                el_setter_pairs!{ [fn(e)] role / set_role(role: &'static str) => {}; }
                el_cold_setters!{ [focus(press_on_return)] press_on_return() => true; }
                unknown!{ pub fn never(); }
            }
            #[cfg(windows)]
            impl<T> Cx<T>{
                /// Observe the rect only
                /// when its projection changes.
                ///
                /// Excluded details.
                #[cfg(feature="layout")]
                pub fn layout_with(&self) {}

                cx_core_forwarders!{@ref pub fn system_dark() -> bool;}
                cx_core_forwarders!{@mut pub fn focus_ring(size: f32);}
            }
        "#;
        index.parse(
            &File {
                path: "test.rs",
                text: src,
            },
            None,
        );
        assert!(index.skipped.is_empty());
        let get = |name: &str| &index.entries[name][0];
        assert_eq!(get("El::focusable").docs, "Focus the control.");
        assert_eq!(get("El::focusable").line, 6);
        assert!(get("El::set_role").signature.contains("-> &mut Self"));
        assert!(get("El::press_on_return").signature.contains("-> Self"));
        assert_eq!(
            get("Cx::layout_with").docs,
            "Observe the rect only when its projection changes."
        );
        assert_eq!(get("Cx::layout_with").cfg.len(), 2);
        assert!(get("Cx::system_dark").signature.contains("bool"));
        assert!(get("Cx::focus_ring").signature.contains("mut self"));
        assert!(!index.entries.contains_key("El::internal"));
        assert!(!index.entries.contains_key("El::never"));
        assert!(!index.entries.contains_key("fake"));
        assert!(crate_name("../outside").is_err());
    }
}
