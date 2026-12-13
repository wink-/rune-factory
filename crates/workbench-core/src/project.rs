//! A small dependency-aware project with explicit, atomic saves.
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Backlog,
    Active,
    Done,
}
impl Stage {
    pub fn title(self) -> &'static str {
        match self {
            Self::Backlog => "Planned",
            Self::Active => "In progress",
            Self::Done => "Complete",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Backlog => Self::Active,
            Self::Active => Self::Done,
            Self::Done => Self::Backlog,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub id: u32,
    pub title: String,
    pub owner: String,
    pub days: u32,
    pub after: Option<u32>,
    pub stage: Stage,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub tickets: Vec<Ticket>,
}
impl Default for Board {
    fn default() -> Self {
        use Stage::*;
        let tickets = [
            ("Approve creative brief", "Noah", 2, None, Done),
            ("Define print sizes", "Mina", 1, None, Done),
            ("Cover illustration", "Jules", 4, Some(1), Active),
            ("Write launch copy", "Ada", 3, Some(1), Active),
            ("Prepare proof sheets", "Mina", 2, Some(3), Backlog),
            ("Review copy", "Noah", 2, Some(4), Backlog),
            ("Send to production", "Jules", 1, Some(5), Backlog),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (title, owner, days, after, stage))| Ticket {
            id: i as u32 + 1,
            title: title.into(),
            owner: owner.into(),
            days,
            after,
            stage,
        })
        .collect();
        Self { tickets }
    }
}
impl Board {
    pub fn next_id(&self) -> u32 {
        self.tickets.iter().map(|t| t.id).max().unwrap_or(0) + 1
    }
    pub fn get(&self, id: u32) -> Option<&Ticket> {
        self.tickets.iter().find(|t| t.id == id)
    }
    pub fn validate(&self) -> Result<(), String> {
        let mut by_id = HashMap::new();
        for t in &self.tickets {
            if t.id == 0 || t.id >= 1_000_000 || by_id.insert(t.id, t).is_some() {
                return Err("Invalid or duplicate task ID".into());
            }
            if t.title.trim().is_empty() || t.owner.trim().is_empty() {
                return Err("Enter both a title and an owner".into());
            }
            if !(1..=365).contains(&t.days) {
                return Err("Duration must be 1 to 365 days".into());
            }
        }
        let mut complete = HashSet::new();
        for t in &self.tickets {
            let mut seen = HashSet::new();
            let mut cursor = t;
            while let Some(parent) = cursor.after {
                if complete.contains(&cursor.id) {
                    break;
                }
                if !seen.insert(cursor.id) {
                    return Err("Dependencies cannot form a cycle".into());
                }
                let prev = by_id
                    .get(&parent)
                    .ok_or_else(|| format!("Task #{parent} does not exist"))?;
                if cursor.stage != Stage::Backlog && prev.stage != Stage::Done {
                    return Err(format!("Complete #{parent} before starting #{}", cursor.id));
                }
                cursor = prev;
            }
            complete.extend(seen);
        }
        Ok(())
    }
    pub fn apply(&mut self, t: Ticket) -> Result<(), String> {
        let mut trial = self.clone();
        if let Some(index) = trial.tickets.iter().position(|v| v.id == t.id) {
            trial.tickets[index] = t
        } else if t.id == trial.next_id() {
            trial.tickets.push(t)
        } else {
            return Err("Task no longer exists".into());
        }
        trial.validate()?;
        *self = trial;
        Ok(())
    }
    pub fn save(&self, file: &Path) -> Result<(), String> {
        self.validate()?;
        let parent = file.parent().ok_or("Missing directory")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let mut next = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        next.write_all(&data)
            .and_then(|()| next.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        next.persist(file).map_err(|e| e.to_string())?;
        Ok(())
    }
    pub fn load(file: &Path) -> Result<Self, String> {
        let board: Self = serde_json::from_reader(
            fs::File::open(file).map_err(|e| format!("Unable to open project. {e}"))?,
        )
        .map_err(|e| e.to_string())?;
        board.validate()?;
        Ok(board)
    }
}
pub fn project_file() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_STATE_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .map(|p| p.join("rune-workbench/project.json"))
        .ok_or_else(|| "Local state folder unavailable".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_before_replacing_state() {
        let mut board = Board::default();
        let initial = board.clone();
        let mut t = board.get(5).unwrap().clone();
        t.stage = Stage::Active;
        assert!(board.apply(t.clone()).is_err());
        t.stage = Stage::Backlog;
        t.after = Some(7);
        assert!(board.apply(t.clone()).is_err());
        t.after = Some(999);
        assert!(board.apply(t).is_err());
        assert_eq!(initial, board);
        let mut first = board.get(1).unwrap().clone();
        first.stage = Stage::Backlog;
        assert!(board.apply(first).is_err());
    }
    #[test]
    fn durable_and_invalid_load() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tasks.json");
        let mut board = Board::default();
        board.save(&file).unwrap();
        board.tickets[0].title = "New brief".into();
        board.save(&file).unwrap();
        assert_eq!(Board::load(&file).unwrap(), board);
        board.tickets[0].after = Some(100);
        fs::write(&file, serde_json::to_vec(&board).unwrap()).unwrap();
        assert!(Board::load(&file).is_err());
    }
}
