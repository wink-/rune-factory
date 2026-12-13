//! Window-local commands, configurable single-stroke shortcuts and a shared recorder.
//! The host supplies the available handlers and owns the optional preferences file.
mod catalog;
mod panel;
#[cfg(test)]
mod tests;
use crate::CommandPalette;
pub use catalog::*;
pub use panel::{Actions, CommandInfo, CommandSource};
use rune::{KeyBinding, KeyPlatform, KeySequence, Keymap, Shortcut, TextEdit};
use rune_kit_core::ShortcutRecorderState;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
pub struct Spec {
    pub id: &'static str,
    pub title: &'static str,
    pub default: &'static str,
    in_field: bool,
}
impl Spec {
    pub const fn new(id: &'static str, title: &'static str, default: &'static str) -> Self {
        Self {
            id,
            title,
            default,
            in_field: false,
        }
    }
    /// Allow a deliberate command in a text field. Editing chords always stay local.
    pub const fn in_field(mut self) -> Self {
        self.in_field = true;
        self
    }
}
struct Entry {
    spec: Spec,
    group: usize,
    default: Option<Shortcut>,
    recorder: ShortcutRecorderState,
}
impl Entry {
    fn tag(&self) -> String {
        format!("Active_{}", self.spec.id.replace(['.', '-'], "_"))
    }
}
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Preferences {
    bindings: BTreeMap<String, Option<String>>,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Screen {
    #[default]
    App,
    Commands,
    Settings,
}

pub struct Shortcuts {
    entries: Vec<Entry>,
    prefs: Preferences,
    file: Option<PathBuf>,
    screen: Screen,
    previous: Option<(Option<String>, String)>,
    search: TextEdit,
    palette: CommandPalette,
    notice: String,
    error: bool,
}

fn parse(key: &str) -> Result<Shortcut, String> {
    let sc: Shortcut = key
        .parse()
        .map_err(|e: rune::ShortcutError| e.to_string())?;
    sc.require_modifier().map_err(|e| e.to_string())?;
    Ok(sc)
}
fn editing(key: &Shortcut) -> bool {
    let m = key.modifiers();
    use rune::ChordKey::*;
    let key = key.to_chord().key();
    if matches!(key, Char(_)) && m.alt && !m.logo {
        return true;
    }
    match key {
        Char('a' | 'c' | 'v' | 'x' | 'y') => m.cmd && !m.shift,
        Char('z') => m.cmd,
        // Do not steal word navigation, selection or deletion from focused fields.
        Left | Right | Up | Down | Home | End | Backspace | Delete | Insert => true,
        _ => false,
    }
}

impl Shortcuts {
    /// Global sets coexist. Each exclusive set belongs to a separate page.
    pub fn new(global: &[&[Spec]], exclusive: &[&[Spec]]) -> Result<Self, String> {
        let mut entries: Vec<Entry> = vec![];
        for (group, specs) in std::iter::once((0, SYSTEM))
            .chain(global.iter().map(|a| (0, *a)))
            .chain(exclusive.iter().enumerate().map(|(i, a)| (i + 1, *a)))
        {
            for &spec in specs {
                if spec.id.is_empty()
                    || !spec
                        .id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
                    || spec.title.trim().is_empty()
                {
                    return Err(format!("Invalid action {}", spec.id));
                }
                let default = if spec.default.is_empty() {
                    None
                } else {
                    Some(parse(spec.default)?)
                };
                let entry = Entry {
                    spec,
                    group,
                    recorder: ShortcutRecorderState::new(default.clone()),
                    default,
                };
                if entries.iter().any(|e| e.tag() == entry.tag()) {
                    return Err(format!("Duplicate action {}", spec.id));
                }
                entries.push(entry);
            }
        }
        let hub = Self {
            entries,
            prefs: Preferences::default(),
            file: None,
            screen: Screen::App,
            previous: None,
            search: TextEdit::default(),
            palette: CommandPalette::new("action-menu", vec![]),
            notice: String::new(),
            error: false,
        };
        hub.resolve(&hub.prefs)?;
        Ok(hub)
    }
    pub fn label(&self, id: &str) -> Option<String> {
        self.entries
            .iter()
            .find(|e| e.spec.id == id)?
            .recorder
            .shortcut()
            .map(Shortcut::menu_display)
    }
    pub fn settings_open(&self) -> bool {
        self.screen == Screen::Settings
    }
    pub fn commands_open(&self) -> bool {
        self.screen == Screen::Commands
    }
    pub fn keymap(&self) -> Keymap {
        let mut map = Keymap::new();
        for e in &self.entries {
            if let Some(sc) = e.recorder.shortcut() {
                let mut when = e.tag();
                if !e.spec.in_field || editing(sc) {
                    when.push_str(" && !Typing");
                }
                let binding = KeyBinding::new(KeySequence::single(sc.to_chord()), e.spec.id)
                    .when_str(&when)
                    .expect("valid action context");
                map.push(binding);
            }
        }
        map
    }
    fn resolve(&self, p: &Preferences) -> Result<Vec<Option<Shortcut>>, String> {
        for id in p.bindings.keys() {
            if !self.entries.iter().any(|e| e.spec.id == id) {
                return Err(format!("Unknown command {id}"));
            }
        }
        let mut result: Vec<Option<Shortcut>> = vec![];
        for e in &self.entries {
            let key = match p.bindings.get(e.spec.id) {
                Some(s) => s.as_deref().map(parse).transpose()?,
                None => e.default.clone(),
            };
            if let Some(sc) = &key {
                let seq = KeySequence::single(sc.to_chord());
                for (other, prior) in self.entries.iter().zip(&result) {
                    let overlaps = other.group == 0 || e.group == 0 || e.group == other.group;
                    if overlaps
                        && prior.as_ref().is_some_and(|k| {
                            seq.clashes_with(
                                &KeySequence::single(k.to_chord()),
                                KeyPlatform::current(),
                            )
                        })
                    {
                        return Err(format!(
                            "{} conflicts with {} and {}",
                            sc.menu_display(),
                            other.spec.title,
                            e.spec.title
                        ));
                    }
                }
            }
            result.push(key);
        }
        Ok(result)
    }
    pub fn export(&self) -> String {
        serde_json::to_string_pretty(&self.prefs).expect("string map")
    }
    pub fn import(&mut self, json: &str) -> Result<(), String> {
        let p =
            serde_json::from_str(json).map_err(|e| format!("Invalid keyboard preferences. {e}"))?;
        self.apply(p, false)
    }
    /// Attach once, during interactive startup. Corrupt settings leave the active values alone.
    pub fn attach(&mut self, path: impl Into<PathBuf>) -> Result<(), String> {
        let path = path.into();
        match fs::read_to_string(&path) {
            Ok(json) => self.import(&json)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        self.file = Some(path);
        Ok(())
    }
    pub fn use_local_profile(&mut self, name: &str) {
        let result = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
            .ok_or_else(|| "No settings directory".to_string())
            .and_then(|root| {
                if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                {
                    return Err("Invalid profile name".into());
                }
                self.attach(
                    root.join("rune-workbench/keys")
                        .join(format!("{name}.json")),
                )
            });
        if let Err(e) = result {
            self.notice = format!("Session only. {e}");
            self.error = true;
        }
    }
    fn save(file: &Path, p: &Preferences) -> Result<(), String> {
        let parent = file
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?;
        temp.write_all(&bytes)
            .and_then(|()| temp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        temp.persist(file).map_err(|e| e.error.to_string())?;
        Ok(())
    }
    fn apply(&mut self, p: Preferences, write: bool) -> Result<(), String> {
        let keys = self.resolve(&p)?;
        if write && let Some(file) = &self.file {
            Self::save(file, &p)?;
        }
        for (e, key) in self.entries.iter_mut().zip(keys) {
            e.recorder = ShortcutRecorderState::new(key);
        }
        self.prefs = p;
        self.error = false;
        self.notice.clear();
        Ok(())
    }
    pub fn rebind(&mut self, id: &str, key: Option<&str>) -> Result<(), String> {
        let mut next = self.prefs.clone();
        let entry = self
            .entries
            .iter()
            .find(|e| e.spec.id == id)
            .ok_or("Unknown command")?;
        let sc = key.map(parse).transpose()?;
        if sc == entry.default {
            next.bindings.remove(id);
        } else {
            next.bindings.insert(id.into(), sc.map(|v| v.to_string()));
        }
        self.apply(next, true)
    }
    pub fn reset(&mut self, id: &str) -> Result<(), String> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.spec.id == id)
            .ok_or("Unknown command")?;
        self.rebind(id, entry.default.as_ref().map(|v| v.to_string()).as_deref())
    }
    pub fn reset_all(&mut self) -> Result<(), String> {
        self.apply(Preferences::default(), true)
    }
}
