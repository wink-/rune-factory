#![forbid(unsafe_code)]
use rune_extras::{Field, Form, FormBuilder, FormValues, Value};
use rune_workbench::*;
use workbench_core::project::{Board, Stage, Ticket, project_file};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Intent {
    Save,
    Load,
}
const APP: &[Spec] = &[
    Spec::new("project.new", "New task", "mod+n"),
    Spec::new("project.save", "Save project", "mod+s"),
    Spec::new("project.load", "Load project", "mod+o"),
    Spec::new("project.cancel", "Cancel task edit", "mod+shift+x").in_field(),
];
struct State {
    keys: Shortcuts,
    file: Result<std::path::PathBuf, String>,
    look: Appearance,
    board: Board,
    form: Form,
    editing: Option<(u32, Stage)>,
    error: String,
    note: String,
    dirty: bool,
    confirm: Option<Intent>,
}
fn editor(t: Option<&Ticket>) -> Form {
    FormBuilder::default()
        .field(Field::text(
            "title",
            "Task title",
            t.map_or("", |t| &t.title),
            true,
        ))
        .field(Field::text(
            "owner",
            "Owner",
            t.map_or("", |t| &t.owner),
            true,
        ))
        .field(Field::number(
            "days",
            "Days",
            t.map_or(1, |t| t.days as i64),
            1,
            365,
        ))
        .field(Field::number(
            "after",
            "Requires task # (0 for none)",
            t.and_then(|t| t.after).unwrap_or(0) as i64,
            0,
            999999,
        ))
        .build("task")
        .expect("static schema")
}
impl Default for State {
    fn default() -> Self {
        Self {
            file: project_file(),
            keys: Shortcuts::new(&[WINDOW, APP], &[shortcuts::FORM]).expect("default bindings"),
            look: Appearance::default(),
            board: Board::default(),
            form: editor(None),
            editing: None,
            error: String::new(),
            note: "Sample project".into(),
            dirty: false,
            confirm: None,
        }
    }
}
impl State {
    fn reset(&mut self) {
        self.confirm = None;
        self.error.clear();
        self.editing = None;
    }
    fn edit(&mut self, id: u32) {
        self.reset();
        let t = self.board.get(id);
        self.editing = Some((id, t.map_or(Stage::Backlog, |t| t.stage)));
        self.form = editor(t);
    }
    fn update(&mut self, t: Ticket) -> bool {
        self.confirm = None;
        if let Err(e) = self.board.apply(t) {
            self.error = e;
            return false;
        }
        self.reset();
        self.dirty = true;
        self.note = "Unsaved changes".into();
        true
    }
    fn commit(&mut self, v: &FormValues) -> bool {
        let Some((id, stage)) = self.editing else {
            return false;
        };
        let (Value::Text(title), Value::Text(owner), Value::Number(days), Value::Number(after)) =
            (&v["title"], &v["owner"], &v["days"], &v["after"])
        else {
            return false;
        };
        self.update(Ticket {
            id,
            stage,
            title: title.trim().into(),
            owner: owner.trim().into(),
            days: *days as u32,
            after: (*after != 0).then_some(*after as u32),
        })
    }
    fn advance(&mut self, id: u32) {
        if let Some(mut t) = self.board.get(id).cloned() {
            t.stage = t.stage.next();
            self.update(t);
        }
    }
    fn local(&mut self, intent: Intent) {
        let Ok(path) = self.file.clone() else {
            self.error = "Local state folder unavailable".into();
            return;
        };
        if self.confirm != Some(intent)
            && match intent {
                Intent::Load => self.dirty,
                Intent::Save => path.exists(),
            }
        {
            self.confirm = Some(intent);
            self.error = match intent {
                Intent::Load => "Discard unsaved changes?",
                Intent::Save => "Replace the saved project?",
            }
            .into();
            return;
        }
        self.reset();
        let result = match intent {
            Intent::Save => self.board.save(&path).map(|_| "Saved locally"),
            Intent::Load => Board::load(&path).map(|b| {
                self.board = b;
                "Loaded local project"
            }),
        };
        match result {
            Ok(msg) => {
                self.dirty = false;
                self.note = msg.into()
            }
            Err(e) => self.error = e,
        }
    }
}
fn lane(s: &State, d: &Design, stage: Stage) -> El {
    let (tone, button) = match stage {
        Stage::Backlog => (Tone::Warning, "Start"),
        Stage::Active => (Tone::Accent, "Finish"),
        Stage::Done => (Tone::Good, "Reopen"),
    };
    let tickets: Vec<_> = s
        .board
        .tickets
        .iter()
        .filter(|t| t.stage == stage)
        .collect();
    let mut lane = col().gap(d.gap).min_w(0.).child(
        d.line()
            .child(d.status(stage.title(), tone))
            .child(spacer())
            .child(d.caption(format!("{} tasks", tickets.len()))),
    );
    if !d.narrow {
        lane = lane
            .grow(1.)
            .min_h(0.)
            .scroll(Default::default())
            .padding(3.);
    }
    for t in tickets {
        let id = t.id;
        let req = t
            .after
            .map_or_else(|| "No links".to_string(), |p| format!("Requires #{p}"));
        let actions = d
            .line()
            .child(d.caption(req))
            .child(spacer())
            .child(action(
                d,
                &format!("edit-{id}"),
                "Edit",
                false,
                move |s: &mut State| s.edit(id),
            ))
            .child(action(
                d,
                &format!("step-{id}"),
                button,
                stage == Stage::Active,
                move |s: &mut State| s.advance(id),
            ));
        lane = lane.child(
            d.card()
                .key(format!("ticket-{id}"))
                .child(
                    d.line()
                        .child(d.label(format!("#{id:02}")))
                        .child(d.heading(&t.title)),
                )
                .child(d.caption(format!("{}    /    {}d", t.owner, t.days)))
                .child(actions),
        );
    }
    lane
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let d = Design::new(s.look, Accent::Iris, cx.window_size());
    let problem = || d.status(&s.error, Tone::Error).key("issue");
    let content = if let Some((id, stage)) = s.editing {
        let mut form = d.card().key(format!("properties-{id}")).grow(1.).child(
            d.line()
                .child(d.heading(format!("Task #{id}   /   {}", stage.title())))
                .child(spacer())
                .child(action(&d, "cancel", "Cancel", false, State::reset)),
        );
        if !s.error.is_empty() {
            form = form.child(problem());
        }
        form.child(Form::view_checked(
            s,
            &d.kit,
            bind!(form),
            "Apply task",
            State::commit,
        ))
    } else {
        let remaining: u64 = s
            .board
            .tickets
            .iter()
            .filter(|t| t.stage != Stage::Done)
            .map(|t| t.days as u64)
            .sum();
        let mut header = d
            .line()
            .child(d.heading(format!("{remaining} days left")))
            .child(spacer());
        if s.confirm.is_some() {
            header = header.child(action(&d, "dismiss", "Cancel", false, State::reset));
        }
        let header = header
            .child(action(
                &d,
                "load",
                if s.confirm == Some(Intent::Load) {
                    "Discard & load"
                } else {
                    "Load"
                },
                false,
                |s: &mut State| s.local(Intent::Load),
            ))
            .child(action(
                &d,
                "save",
                if s.confirm == Some(Intent::Save) {
                    "Replace"
                } else {
                    "Save"
                },
                false,
                |s: &mut State| s.local(Intent::Save),
            ))
            .child(action(&d, "new", "New task", true, |s: &mut State| {
                s.edit(s.board.next_id())
            }));
        let mut board = if d.narrow {
            col().scroll(Default::default())
        } else {
            row()
        }
        .grow(1.)
        .min_h(0.)
        .gap(d.gap);
        for stage in [Stage::Backlog, Stage::Active, Stage::Done] {
            board = board.child(lane(s, &d, stage).key(format!("lane-{stage:?}")));
        }
        d.stack()
            .key("board")
            .child(header)
            .child(if s.error.is_empty() {
                d.status(&s.note, if s.dirty { Tone::Warning } else { Tone::Good })
                    .key("notice")
            } else {
                problem()
            })
            .child(board)
    };
    let mut commands = Actions::new(bind!(keys));
    if s.editing.is_some() {
        Form::actions(&mut commands, bind!(form), Some(State::commit));
        commands.on("project.cancel", |s, _| s.reset());
    } else {
        commands.on("project.new", |s, _| s.edit(s.board.next_id()));
        commands.on("project.save", |s, _| s.local(Intent::Save));
        commands.on("project.load", |s, _| s.local(Intent::Load));
    }
    window(
        s,
        &d,
        bind!(look),
        commands,
        "Project board",
        "Studio   /   Print launch",
        content,
    )
}
fn main() {
    rune::run(AppSpec {
        init: || {
            let mut s = State::default();
            if !rune::is_headless() {
                s.keys.use_local_profile("projects");
            }
            s
        },
        scenes: &[
            ("board", |_: &mut State| {}),
            ("editing", |s| {
                s.look.dark = true;
                s.edit(5)
            }),
            ("blocked", |s| s.advance(5)),
        ],
        ..spec("Project board", view)
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune_workbench::check::*;
    #[test]
    fn dependencies_and_transactional_drafts() {
        let mut u = ui(State::default(), view, 1120.);
        tap(&mut u, "step-5");
        assert!(u.find("issue").is_some());
        tap(&mut u, "step-3");
        tap(&mut u, "step-5");
        assert_eq!(u.state.board.get(5).unwrap().stage, Stage::Active);
        tap(&mut u, "edit-5");
        fill(&mut u, "task-after", "999");
        tap(&mut u, "task-submit");
        assert!(u.find("issue").is_some());
        assert_eq!(u.state.form.submissions, 0);
        tap(&mut u, "task-revert");
        fill(&mut u, "task-days", "8");
        tap(&mut u, "task-submit");
        assert_eq!(u.state.board.get(5).unwrap().days, 8);
        tap(&mut u, "new");
        tap(&mut u, "task-submit");
        assert!(u.find("task-error-title").is_some());
        u.paste("Release");
        settle(&mut u);
        fill(&mut u, "task-owner", "Kim");
        tap(&mut u, "task-submit");
        assert_eq!(u.state.board.get(8).unwrap().title, "Release");
        tap(&mut u, "load");
        assert_eq!(u.state.confirm, Some(Intent::Load));
        tap(&mut u, "dismiss");
        assert!(u.state.dirty);
    }
    #[test]
    fn saving_loading_and_invalid_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("board.json");
        let mut u = ui(
            State {
                file: Ok(file.clone()),
                ..Default::default()
            },
            view,
            1120.,
        );
        tap(&mut u, "step-3");
        tap(&mut u, "save");
        assert!(file.exists() && !u.state.dirty);
        tap(&mut u, "step-5");
        tap(&mut u, "save");
        assert_eq!(u.state.confirm, Some(Intent::Save));
        tap(&mut u, "dismiss");
        tap(&mut u, "load");
        tap(&mut u, "load");
        assert_eq!(u.state.board.get(5).unwrap().stage, Stage::Backlog);
        let old = u.state.board.clone();
        std::fs::write(file, "broken").unwrap();
        tap(&mut u, "load");
        assert!(!u.state.error.is_empty());
        assert_eq!(old, u.state.board);
    }
    #[test]
    fn responsive() {
        sizes(view, &["new", "load", "save", "step-5"]);
    }
    #[test]
    fn keyboard_projects() {
        let mut u = ui(State::default(), view, 1120.);
        press(&mut u, "mod+n");
        press(&mut u, "mod+enter");
        assert!(u.find("task-error-title").is_some());
        key(&mut u, Key::Text("Release".into()));
        key(&mut u, Key::Tab);
        key(&mut u, Key::Text("Kim".into()));
        press(&mut u, "mod+enter");
        assert_eq!(u.state.board.get(8).unwrap().title, "Release");
        assert!(u.state.editing.is_none());
    }
}
