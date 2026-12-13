#![forbid(unsafe_code)]
use rune::Latest;
use rune_extras::{Branch, TreeGrid};
use rune_workbench::*;
use std::path::{Path, PathBuf};
use workbench_core::files::{Browser, Entry};

const PAGE: usize = 60;
fn name(p: &Path) -> String {
    p.file_name()
        .map_or_else(|| "Root".into(), |s| s.to_string_lossy().into_owned())
}
fn tree(browser: &Browser) -> (TreeGrid, Vec<PathBuf>) {
    let mut paths = vec![];
    let mut branch = |p: &Path, children| {
        let id = format!("dir-{}", paths.len());
        paths.push(p.to_path_buf());
        Branch::new(&id, &[&name(p)], children)
    };
    let mut level = browser
        .items()
        .iter()
        .filter(|e| e.folder)
        .map(|e| branch(&e.path, vec![]))
        .collect();
    for p in browser.current.ancestors() {
        level = vec![branch(p, level)];
    }
    (
        TreeGrid::new("folders", &["Folders"], level).unwrap(),
        paths,
    )
}
enum Job {
    Open(PathBuf),
    Visit(PathBuf),
    Copy(PathBuf, PathBuf),
}
struct Update {
    browser: Browser,
    note: String,
    reset: bool,
}
impl Job {
    fn run(self, mut browser: Browser) -> Result<Update, String> {
        let reset = matches!(self, Self::Open(_));
        let note = match self {
            Self::Open(p) => {
                browser = Browser::open(&p)?;
                "Local folder".into()
            }
            Self::Visit(p) => {
                browser.navigate(&p)?;
                "Folder opened".into()
            }
            Self::Copy(src, dest) => {
                browser.copy_to(&src, &dest)?;
                format!("Copied {} to {}", name(&src), name(&dest))
            }
        };
        Ok(Update {
            browser,
            note,
            reset,
        })
    }
}
const APP: &[Spec] = &[
    Spec::new("files.open", "Open local folder", "mod+o").in_field(),
    Spec::new("files.up", "Parent folder", "alt+up"),
    Spec::new("files.paste", "Paste copy", "mod+v"),
    Spec::new("files.go", "Open selected folder", "mod+enter"),
];
struct State {
    keys: Shortcuts,
    look: Appearance,
    path: TextEdit,
    browser: Browser,
    tree: TreeGrid,
    paths: Vec<PathBuf>,
    page: usize,
    copied: Option<PathBuf>,
    status: String,
    error: bool,
    worker: Latest<Result<Update, String>>,
    busy: bool,
}
impl Default for State {
    fn default() -> Self {
        let browser = Browser::sample();
        let (tree, paths) = tree(&browser);
        Self {
            keys: Shortcuts::new(&[WINDOW, APP], &[shortcuts::TREE]).expect("default bindings"),
            look: Appearance::default(),
            path: TextEdit::default(),
            browser,
            tree,
            paths,
            page: 0,
            copied: None,
            status: "Drag a file to a folder or select a file to copy".into(),
            error: false,
            worker: Latest::default(),
            busy: false,
        }
    }
}
impl State {
    fn accept(&mut self, r: Result<Update, String>) {
        self.busy = false;
        self.error = r.is_err();
        match r {
            Ok(u) => {
                if u.reset {
                    self.copied = None;
                }
                self.page = 0;
                self.browser = u.browser;
                self.status = u.note;
                (self.tree, self.paths) = tree(&self.browser);
            }
            Err(e) => self.status = e,
        }
    }
    fn submit(&mut self, job: Job) {
        if self.busy {
            return;
        }
        if self.browser.root.is_none() && !matches!(job, Job::Open(_)) {
            self.accept(job.run(self.browser.clone()));
        } else {
            self.busy = true;
            self.error = false;
            self.status = "Working…".into();
            let browser = self.browser.clone();
            self.worker.request(job, move |j| j.run(browser));
        }
    }
    fn collect(&mut self) -> bool {
        if let Some(result) = self.worker.take() {
            self.accept(result);
            true
        } else {
            false
        }
    }
    fn open(&mut self) {
        self.submit(Job::Open(self.path.text.trim().into()));
    }
    fn up(&mut self) {
        if let Some(p) = self.browser.current.parent() {
            self.submit(Job::Visit(p.to_owned()));
        }
    }
    fn choose(&mut self) {
        if let Some(i) = self
            .tree
            .selection()
            .and_then(|id| id.strip_prefix("dir-"))
            .and_then(|n| n.parse::<usize>().ok())
        {
            self.submit(Job::Visit(self.paths[i].clone()));
        } else {
            self.status = "Select a folder in the tree".into();
            self.error = true;
        }
    }
    fn activate(&mut self, p: &Path, folder: bool) {
        if self.busy {
            return;
        }
        if folder {
            self.submit(Job::Visit(p.to_owned()));
        } else {
            self.copied = Some(p.to_owned());
            self.status = format!("{} ready to paste", name(p));
            self.error = false;
        }
    }
    fn paste(&mut self) {
        if let Some(p) = &self.copied {
            self.submit(Job::Copy(p.clone(), self.browser.current.clone()));
        }
    }
}
fn target(el: El, dest: PathBuf) -> El {
    el.on_payload_drop_as::<State, PathBuf>(move |s, p, _, _| {
        s.submit(Job::Copy(p.clone(), dest.clone()))
    })
}
static DIRECTORY: rune::Icon = rune::Icon {
    name: "directory",
    view: 24.,
    body: r#"<path d="M2 6a2 2 0 0 1 2-2h5l3 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z" fill="currentColor"/>"#,
};
static FILE: rune::Icon = rune::Icon {
    name: "sheet",
    view: 24.,
    body: r#"<path d="M5 3h9l5 5v13H5z M14 3v6h5M8 13h8M8 16h6" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/>"#,
};
fn entry(d: &Design, item: &Entry, index: usize, count: usize) -> El {
    let p = item.path.clone();
    let folder = item.folder;
    let target_path = p.clone();
    let key = format!("item-{index}");
    let mut button = Button::new(item.name())
        .variant(ButtonVariant::Ghost)
        .on_press(move |s: &mut State| s.activate(&p, folder))
        .build(&d.kit)
        .key(&key)
        .shrink()
        .min_w(0.)
        .help(item.name())
        .on_key_preview(move |s: &mut State, e, tx| {
            match e.key {
                Key::Enter => s.activate(&target_path, folder),
                Key::Down if index + 1 < count => tx.focus(format!("item-{}", index + 1), true),
                Key::Up if index > 0 => tx.focus(format!("item-{}", index - 1), true),
                _ => return false,
            }
            true
        });
    if !folder {
        button = button.drag_payload(item.path.clone());
    }
    let mut line = d
        .line()
        .h(d.density.row() + 2.)
        .child(
            rune::icon(if folder { &DIRECTORY } else { &FILE }, 18.).color(d.color(if folder {
                Tone::Accent
            } else {
                Tone::Secondary
            })),
        )
        .child(button)
        .child(spacer())
        .child(
            d.words(
                item.kind(),
                Type::Label,
                if folder {
                    Tone::Accent
                } else {
                    Tone::Secondary
                },
            )
            .w(62.),
        )
        .child(
            d.caption(if folder {
                "—".to_string()
            } else {
                format!("{} KiB", item.size.div_ceil(1024))
            })
            .w(85.),
        );
    if folder {
        line = target(line, item.path.clone());
    }
    line
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let d = Design::new(s.look, Accent::Ochre, cx.window_size());
    let path = d
        .line()
        .child(field(
            &d,
            "path",
            "Local folder path",
            &s.path,
            |s: &mut State| &mut s.path,
        ))
        .child(action(&d, "open", "Open", true, |s: &mut State| s.open()))
        .child(action(&d, "sample", "Sample", false, |s: &mut State| {
            if !s.busy {
                s.path = TextEdit::default();
                s.accept(Ok(Update {
                    browser: Browser::sample(),
                    note: "Drag a file to a folder or select a file to copy".into(),
                    reset: true,
                }));
            }
        }));
    let items = s.browser.items();
    let count = items.len();
    let start = s.page * PAGE;
    let page = &items[start..count.min(start + PAGE)];
    let current = &s.browser.current;
    let mut tools = d
        .line()
        .child(d.heading(name(current)))
        .child(d.caption(format!("{count} items")))
        .child(spacer());
    if let Some(p) = current.parent() {
        tools = tools.child(target(
            action(&d, "up", "Up", false, State::up),
            p.to_owned(),
        ));
    }
    if s.copied.is_some() {
        tools = tools.child(action(&d, "paste", "Paste copy", true, State::paste));
    }
    let mut list = col()
        .key(format!(
            "contents-{:x?}-{}",
            current.as_os_str().as_encoded_bytes(),
            s.page
        ))
        .min_h(0.)
        .grow(1.)
        .scroll(Default::default())
        .padding(3.);
    if items.is_empty() {
        list = list.child(d.caption("Empty folder"));
    }
    for (i, e) in page.iter().enumerate() {
        let identity = e.path.file_name().unwrap_or_default().as_encoded_bytes();
        list = list.child(entry(&d, e, i, page.len()).key(format!("entry-{identity:x?}")));
    }
    let labels = d
        .line()
        .padding(3.)
        .child(d.label("NAME"))
        .child(spacer())
        .child(d.label("TYPE").w(62.))
        .child(d.label("SIZE").w(85.));
    let mut detail = d.card().grow(1.).child(tools).child(labels).child(list);
    if count > PAGE {
        let mut pager = d
            .line()
            .child(d.caption(format!("Page {} of {}", s.page + 1, count.div_ceil(PAGE))))
            .child(spacer());
        if start > 0 {
            pager = pager.child(action(&d, "prev", "Previous", false, |s: &mut State| {
                s.page -= 1
            }));
        }
        if start + PAGE < count {
            pager = pager.child(action(&d, "next", "Next", false, |s: &mut State| {
                s.page += 1
            }));
        }
        detail = detail.child(pager.key("pager"));
    }
    detail = detail
        .child(
            d.status(
                &s.status,
                if s.error {
                    Tone::Error
                } else {
                    Tone::Secondary
                },
            )
            .key("status"),
        )
        .on_key_preview(|s: &mut State, e, _| {
            if e.key == Key::Backspace {
                s.up();
            } else {
                return false;
            }
            true
        });
    let mut body = row().grow(1.).gap(d.gap).min_h(0.);
    if !d.narrow {
        body = body.child(
            d.card()
                .w(302.)
                .child(TreeGrid::view(s, &d.kit, bind!(tree), "Folder navigation"))
                .child(action(&d, "go", "Go to selection", false, State::choose)),
        );
    }
    body = body.child(detail);
    let place = if s.browser.root.is_some() {
        "Local files"
    } else {
        "Sample files"
    };
    let subtitle = if let Some(root) = &s.browser.root {
        root.join(current).display().to_string()
    } else {
        format!("In memory   /   Root   {}", current.display())
    };
    let body = d.stack().child(path).child(body);
    let mut commands = Actions::new(bind!(keys));
    if !s.busy {
        commands.on("files.open", |s, _| s.open());
        if s.browser.current.parent().is_some() {
            commands.on("files.up", |s, _| s.up());
        }
        if !d.narrow {
            TreeGrid::actions(&mut commands, bind!(tree));
            commands.on("files.go", |s, _| s.choose());
        }
        if s.copied.is_some() {
            commands.on("files.paste", |s, _| s.paste());
        }
    }
    window(s, &d, bind!(look), commands, place, &subtitle, body)
}
fn main() {
    rune::run(AppSpec {
        init: || {
            let mut s = State::default();
            if !rune::is_headless() {
                s.keys.use_local_profile("folders");
            }
            s
        },
        setup: Some(|s: &mut State, w| s.worker.set_waker(w)),
        poll: Some(|s, _, _| s.collect()),
        scenes: &[
            ("files", |_| {}),
            ("nested", |s| {
                s.look.dark = true;
                s.activate(Path::new("Notes.md"), false);
                s.activate(Path::new("Design"), true)
            }),
            ("collision", |s| {
                s.activate(Path::new("Notes.md"), false);
                s.paste()
            }),
        ],
        ..spec("Files", view)
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune_workbench::check::*;
    #[test]
    fn drag_and_keyboard_copy() {
        let mut u = ui(State::default(), view, 1120.);
        let (x, y) = u.find("item-4").unwrap();
        let (a, b) = u.find("item-0").unwrap();
        u.pointer_down(x, y);
        u.frame(0.);
        for i in 1..=8 {
            u.pointer_move(x + (a - x) * i as f32 / 8., y + (b - y) * i as f32 / 8.);
            u.frame(0.);
        }
        u.pointer_up(a, b);
        settle(&mut u);
        assert!(u.state.status.starts_with("Copied"), "{}", u.state.status);
        tap(&mut u, "item-0");
        assert_eq!(u.state.browser.items()[0].name(), "Brand guide.pdf");
        tap(&mut u, "up");
        u.update(|_, tx| tx.focus("item-4", true));
        settle(&mut u);
        key(&mut u, Key::Down);
        u.update(|_, tx| assert_eq!(tx.focused(), Some("item-5")));
        key(&mut u, Key::Enter);
        assert_eq!(
            u.state.copied.as_deref(),
            Some(Path::new("Event budget.csv"))
        );
        tap(&mut u, "item-1");
        tap(&mut u, "paste");
        assert!(!u.state.error);
        tap(&mut u, "paste");
        assert!(u.state.error);
        key(&mut u, Key::Backspace);
        assert!(u.state.browser.current.as_os_str().is_empty());
    }
    #[test]
    fn tree_navigation() {
        let mut u = ui(State::default(), view, 1120.);
        tap(&mut u, "dir-1");
        tap(&mut u, "go");
        assert_eq!(u.state.browser.current, Path::new("Design"));
        tap(&mut u, "item-0");
        assert_eq!(u.state.browser.current, Path::new("Design/Proofs"));
    }
    #[test]
    fn local_worker_and_copy_buffer() {
        use std::{
            fs,
            time::{Duration, Instant},
        };
        fn wait(u: &mut rune::Runtime<State>) {
            let start = Instant::now();
            while u.state.busy {
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(4));
                u.update(|s, _| {
                    s.collect();
                });
                settle(u);
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("out")).unwrap();
        fs::write(root.join("Notes.md"), "v1").unwrap();
        let mut u = ui(State::default(), view, 1120.);
        fill(&mut u, "path", root.to_str().unwrap());
        tap(&mut u, "open");
        wait(&mut u);
        tap(&mut u, "item-1");
        tap(&mut u, "item-0");
        wait(&mut u);
        tap(&mut u, "paste");
        tap(&mut u, "sample");
        wait(&mut u);
        assert_eq!(fs::read_to_string(root.join("out/Notes.md")).unwrap(), "v1");
        assert!(u.state.browser.root.is_some());
        tap(&mut u, "sample");
        assert!(u.state.browser.root.is_none() && u.state.copied.is_none());
    }
    #[test]
    fn responsive() {
        sizes(view, &["path", "open", "item-0"]);
    }
    #[test]
    fn keyboard_folders() {
        let mut u = ui(State::default(), view, 1120.);
        u.update(|_, tx| tx.focus("item-5", true));
        settle(&mut u);
        key(&mut u, Key::Enter);
        assert!(u.state.copied.is_some());
        u.update(|_, tx| tx.focus("item-0", true));
        settle(&mut u);
        key(&mut u, Key::Enter);
        assert!(!u.state.browser.current.as_os_str().is_empty());
        press(&mut u, "mod+v");
        assert!(u.state.status.starts_with("Copied"), "{}", u.state.status);
        press(&mut u, "alt+up");
        assert!(u.state.browser.current.as_os_str().is_empty());
        let board = rune::clipboard::memory();
        u.use_clipboard(&board);
        board.set_text("sample");
        u.update(|_, tx| tx.focus("path", true));
        settle(&mut u);
        press(&mut u, "mod+v");
        assert_eq!(u.state.path.text, "sample");
        assert!(!u.state.error);
    }
}
