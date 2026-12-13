use super::{Screen, Shortcuts, editing};
use crate::{Bind, Command, label, muted};
use rune::{El, Key, ShortcutError, TextEdit, TextStyle, Tx, col, row, spacer, text};
use rune_kit_core::{Button, ButtonVariant, Kit, ShortcutRecorder, TextInput, root};
use std::rc::Rc;

/// The route that delivered an action. A binding can also be dispatched by the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandSource {
    Binding,
    Palette,
}

/// Only public command metadata. Never contains values from controls or recorder input.
#[derive(Debug, serde::Serialize)]
pub struct CommandInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub shortcut: Option<String>,
    pub in_field: bool,
    pub enabled: bool,
    pub disabled_reason: Option<&'static str>,
}

type Handler<S> = Rc<dyn Fn(&mut S, &mut Tx, CommandSource)>;
type Routes<S> = Vec<(&'static str, Handler<S>)>;
/// Register only commands for this page. Rebuild from the current state on each view.
pub struct Actions<S> {
    bind: Bind<S, Shortcuts>,
    routes: Routes<S>,
    disabled: Vec<(&'static str, &'static str)>,
}
impl<S: 'static> Actions<S> {
    pub fn new(bind: Bind<S, Shortcuts>) -> Self {
        Self {
            bind,
            routes: vec![],
            disabled: vec![],
        }
    }
    pub fn on(&mut self, id: &'static str, f: impl Fn(&mut S, &mut Tx) + 'static) {
        self.register(id, None, move |s, tx, _| f(s, tx));
    }
    /// A disabled command is inspectable but installs neither a binding nor a palette item.
    pub fn register(
        &mut self,
        id: &'static str,
        disabled_reason: Option<&'static str>,
        f: impl Fn(&mut S, &mut Tx, CommandSource) + 'static,
    ) {
        assert!(
            !self.routes.iter().any(|(other, _)| *other == id)
                && !self.disabled.iter().any(|(other, _)| *other == id),
            "duplicate handler {id}"
        );
        if let Some(reason) = disabled_reason {
            self.disabled.push((id, reason));
        } else {
            self.routes.push((id, Rc::new(f)));
        }
    }
    /// The page's registered commands, independent of the current palette search.
    pub fn inspect(&self, s: &S) -> Vec<CommandInfo> {
        let hub = (self.bind.get)(s);
        hub.entries
            .iter()
            .filter_map(|entry| {
                let id = entry.spec.id;
                let mut reason = self
                    .disabled
                    .iter()
                    .find(|(other, _)| *other == id)
                    .map(|(_, why)| *why);
                if reason.is_none() && !self.routes.iter().any(|(other, _)| *other == id) {
                    return None;
                }
                if hub.settings_open() {
                    reason = Some("Shortcut settings are open");
                }
                Some(CommandInfo {
                    id,
                    title: entry.spec.title,
                    shortcut: hub.label(id),
                    in_field: entry.spec.in_field
                        && !entry.recorder.shortcut().is_some_and(editing),
                    enabled: reason.is_none(),
                    disabled_reason: reason,
                })
            })
            .collect()
    }
    pub fn button(&self, s: &S, k: &Kit) -> El {
        let b = self.bind;
        let keys = (b.get)(s);
        Button::new("Keys")
            .variant(ButtonVariant::Outline)
            .help(keys.hint("app.keys", "Keyboard shortcuts"))
            .on_press(move |s: &mut S, tx: &mut Tx| (b.edit)(s).open_settings(tx))
            .build(k)
            .key("open-keys")
            .label("Keyboard shortcuts")
    }
    /// Wrap the finished window root. Only active handlers receive keymap contexts.
    pub fn wrap(self, s: &S, k: &Kit, mut content: El) -> El {
        let b = self.bind;
        let hub = (b.get)(s);

        let open = move |s: &mut S, tx: &mut Tx| (b.edit)(s).open_commands(tx);
        let settings = move |s: &mut S, tx: &mut Tx| (b.edit)(s).open_settings(tx);
        if hub.screen != Screen::App {
            let close = move |s: &mut S, tx: &mut Tx| (b.edit)(s).close(tx);
            let panel = hub.screen;
            let (title, toggle) = if panel == Screen::Settings {
                (
                    "Keyboard shortcuts",
                    Button::new("Commands")
                        .help(hub.hint("app.commands", "Commands"))
                        .on_press(open),
                )
            } else {
                (
                    "Commands",
                    Button::new("Edit shortcuts")
                        .help(hub.hint("app.keys", "Keyboard shortcuts"))
                        .on_press(settings),
                )
            };
            let bar = row()
                .gap(8.)
                .center_y()
                .child(
                    text(title)
                        .font(TextStyle::new(19., 660.))
                        .color(k.c.text_strong)
                        .shrink()
                        .min_w(0.)
                        .truncate(),
                )
                .child(spacer())
                .child(toggle.build(k).key("keys-switch"))
                .child(
                    Button::new("Done")
                        .variant(ButtonVariant::Submit)
                        .on_press(close)
                        .build(k)
                        .key("keys-done"),
                );
            let body = if panel == Screen::Settings {
                hub.settings(k, b)
            } else {
                let routes = Rc::new(self.routes);
                let choices = hub
                    .entries
                    .iter()
                    .filter(|e| {
                        e.spec.id == "app.keys" || routes.iter().any(|(id, _)| *id == e.spec.id)
                    })
                    .map(|e| Command {
                        id: e.spec.id,
                        title: e.spec.title,
                        shortcut: "",
                    })
                    .collect();
                hub.palette.render(
                    k,
                    choices,
                    move |s| &mut (b.edit)(s).palette,
                    move |s, id, tx| {
                        if id == "app.keys" {
                            settings(s, tx);
                        } else if let Some((_, f)) = routes.iter().find(|(key, _)| *key == id) {
                            close(s, tx);
                            f(s, tx, CommandSource::Palette);
                        }
                    },
                    close,
                    |cmd| hub.label(cmd.id).unwrap_or_else(|| "Unassigned".into()),
                )
            };
            let shell = col()
                .key("keyboard-panel")
                .fill(k.c.page)
                .padding(16.)
                .gap(14.)
                .child(bar)
                .child(body)
                .on_key_preview(move |s: &mut S, e, tx| {
                    if e.key != Key::Escape {
                        return false;
                    }
                    let hub = (b.edit)(s);
                    if let Some(record) = hub
                        .entries
                        .iter_mut()
                        .find(|entry| entry.recorder.is_recording())
                    {
                        record.recorder.cancel();
                    } else {
                        close(s, tx);
                    }
                    true
                });
            return root(shell, vec![]);
        }
        let select_all = "mod+a".parse::<rune::Shortcut>().expect("select all");
        let mut bound = false;
        let mut active_page = None;
        for (id, f) in self.routes.into_iter().chain([
            (
                "app.keys",
                Rc::new(move |s: &mut S, tx: &mut Tx, _| settings(s, tx)) as Handler<S>,
            ),
            (
                "app.commands",
                Rc::new(move |s: &mut S, tx: &mut Tx, _| open(s, tx)) as Handler<S>,
            ),
        ]) {
            let e = hub
                .entries
                .iter()
                .find(|e| e.spec.id == id)
                .unwrap_or_else(|| panic!("undeclared action {id}"));
            if e.group != 0 {
                assert_eq!(
                    *active_page.get_or_insert(e.group),
                    e.group,
                    "Actions from separate pages must not be active together"
                );
            }
            bound |= e.recorder.shortcut() == Some(&select_all);
            let allow = e.spec.in_field && !e.recorder.shortcut().is_some_and(editing);
            content = content
                .key_context(e.tag())
                .on_action_id(id, move |s: &mut S, tx| {
                    if tx.text_focused() && !allow {
                        return false;
                    }
                    if !tx.key_repeat() {
                        f(s, tx, CommandSource::Binding);
                    }
                    true
                });
        }
        // Kit's multi-select table has a built-in Ctrl+A. After a remap,
        // suppress only that physical fallback. The grid can still send its
        // logical Select All without modifiers and other bindings can reuse it.
        if !bound {
            content = content.chain_on_key_preview(|_: &mut S, e, tx| {
                e.mods.cmd
                    && e.edit_command() == Some('a')
                    && !tx.text_focused()
                    && tx.has_key_context("NativeGrid")
            });
        }
        content
            .key_context("Managed")
            .on_mount(move |s: &mut S, tx| tx.set_keymap((b.get)(s).keymap()))
    }
}

impl Shortcuts {
    pub fn hint(&self, id: &str, title: &str) -> String {
        self.label(id)
            .map_or_else(|| title.to_owned(), |key| format!("{title}  ·  {key}"))
    }
    fn remember(&mut self, tx: &Tx) {
        if self.screen == Screen::App {
            self.previous = tx.focused().map(|leaf| {
                // Kit fields share the leaf key "input". Restore the containing named field.
                let scope = tx
                    .focused_path()
                    .and_then(|p| p.rsplit('/').skip(1).find(|id| !id.starts_with('#')))
                    .map(str::to_owned);
                (scope, leaf.to_owned())
            });
        }
        for e in &mut self.entries {
            e.recorder.cancel();
        }
    }
    pub fn open_settings(&mut self, tx: &mut Tx) {
        self.remember(tx);
        self.show_settings();
        tx.focus("keys-search", true);
    }
    pub fn open_commands(&mut self, tx: &mut Tx) {
        self.remember(tx);
        self.show_commands();
        tx.focus("action-menu-search", true);
    }
    /// Start a window or deterministic scene on the settings page.
    pub fn show_settings(&mut self) {
        self.screen = Screen::Settings;
        self.search = TextEdit::default();
    }
    /// Start a window or deterministic scene on its active command list.
    pub fn show_commands(&mut self) {
        self.screen = Screen::Commands;
        self.palette.reset();
    }
    fn close(&mut self, tx: &mut Tx) {
        self.screen = Screen::App;
        for e in &mut self.entries {
            e.recorder.cancel();
        }
        tx.set_keymap(self.keymap());
        if let Some((scope, key)) = self.previous.take() {
            if let Some(scope) = scope {
                tx.focus_in(scope, key, true);
            } else {
                tx.focus(key, true);
            }
        } else {
            tx.focus("open-keys", true);
        }
    }
    fn feedback(&mut self, result: Result<(), String>, tx: &mut Tx) -> Result<(), ShortcutError> {
        match result {
            Ok(()) => {
                self.notice = if self.file.is_some() {
                    "Shortcuts saved"
                } else {
                    "Updated for this session"
                }
                .into();
                self.error = false;
                tx.set_keymap(self.keymap());
                Ok(())
            }
            Err(msg) => {
                self.error = true;
                self.notice = msg.clone();
                Err(ShortcutError::Backend(msg))
            }
        }
    }
    fn settings<S: 'static>(&self, k: &Kit, b: Bind<S, Self>) -> El {
        let find = TextInput::new(&self.search)
            .width(None)
            .large()
            .label("Search shortcuts")
            .placeholder("Search by command or key")
            .leading_icon(k.glyph.search)
            .on_edit(move |s: &mut S| &mut (b.edit)(s).search)
            .on_change(move |_: &mut S, tx| tx.scroll_to_y("keys-list", 0.))
            .build(k)
            .key("keys-search")
            .shrink()
            .min_w(0.);
        let query = self.search.text.trim().to_lowercase();
        let mut list = col()
            .padding(4.)
            .gap(7.)
            .min_h(0.)
            .grow(1.)
            .scroll(Default::default())
            .key("keys-list");
        let mut count = 0;
        for (i, e) in self.entries.iter().enumerate() {
            let id = e.spec.id;
            let title = e.spec.title;
            let current = self.label(id).unwrap_or_default();
            if !format!("{title} {id} {current}")
                .to_lowercase()
                .contains(&query)
            {
                continue;
            }
            count += 1;
            let record =
                ShortcutRecorder::new(format!("record-{id}"), &e.recorder, move |s: &mut S| {
                    &mut (b.edit)(s).entries[i].recorder
                })
                .width(162.)
                .label(format!("Shortcut for {title}"))
                .on_change(move |s: &mut S, key, tx| {
                    let hub = (b.edit)(s);
                    let result = hub.rebind(id, key.map(ToString::to_string).as_deref());
                    hub.feedback(result, tx)
                })
                .error_message(|err, _| match err {
                    ShortcutError::InvalidAccelerator(_) => "Use a modifier or function key".into(),
                    _ => "Binding unchanged".into(),
                })
                .build(k);
            let default = e
                .default
                .as_ref()
                .map(|d| d.menu_display())
                .unwrap_or_else(|| "None".into());
            let info = col()
                .grow(1.)
                .shrink()
                .min_w(0.)
                .gap(4.)
                .child(label(title, k).help(title))
                .child(muted(format!("Default   {default}"), k));
            let reset = Button::new("Reset")
                .variant(ButtonVariant::Outline)
                .disabled(!self.prefs.bindings.contains_key(id))
                .on_press(move |s: &mut S, tx: &mut Tx| {
                    let hub = (b.edit)(s);
                    let result = hub.reset(id);
                    let _ = hub.feedback(result, tx);
                })
                .build(k)
                .key(format!("reset-{id}"))
                .label(format!("Reset {title}"));
            list = list.child(
                row()
                    .key(format!("binding-{id}"))
                    .center_y()
                    .padding(10.)
                    .gap(10.)
                    .fill(k.c.bg_base)
                    .radius(8.)
                    .border(1., k.c.border_weak)
                    .child(info)
                    .child(record)
                    .child(reset),
            );
        }
        if count == 0 {
            list = list.child(muted("No matching shortcuts", k).key("keys-empty"));
        }
        let status = if self.notice.is_empty() {
            "Select a shortcut and press new keys. Backspace clears it. Esc cancels."
        } else {
            &self.notice
        };
        col()
            .grow(1.)
            .min_h(0.)
            .gap(10.)
            .child(
                row().gap(10.).center_y().child(find).child(
                    Button::new("Reset all")
                        .variant(ButtonVariant::Outline)
                        .on_press(move |s: &mut S, tx: &mut Tx| {
                            let hub = (b.edit)(s);
                            let result = hub.reset_all();
                            let _ = hub.feedback(result, tx);
                        })
                        .build(k)
                        .key("keys-reset-all"),
                ),
            )
            .child(
                text(status.to_owned())
                    .font(TextStyle::new(12., 500.))
                    .wrap()
                    .key("keys-status")
                    .color(if self.error {
                        k.c.danger.fg
                    } else {
                        k.c.text_weak
                    }),
            )
            .child(list)
    }
}
