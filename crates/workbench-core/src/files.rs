//! File browser. Copy operations create a new file and never replace an existing entry.
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub folder: bool,
    pub size: u64,
}
impl Entry {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
    pub fn kind(&self) -> String {
        if self.folder {
            "Folder".into()
        } else {
            self.path
                .extension()
                .map(|s| s.to_string_lossy().to_uppercase())
                .unwrap_or_else(|| "File".into())
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Browser {
    pub root: Option<PathBuf>,
    pub current: PathBuf,
    entries: Vec<Entry>,
}
impl Browser {
    pub fn sample() -> Self {
        let entries = [
            ("Design", 0),
            ("Documents", 0),
            ("Archive", 0),
            ("Photos", 0),
            ("Design/Proofs", 0),
            ("Design/Poster.pdf", 640892),
            ("Design/Brief.txt", 923),
            ("Design/Proofs/Version 3.pdf", 820480),
            ("Documents/Plan.md", 18309),
            ("Photos/Window.jpg", 1240001),
            ("Brand guide.pdf", 2176000),
            ("Event budget.csv", 48102),
            ("Notes.md", 1204),
            ("Proof sheet.png", 709321),
            ("Schedule.csv", 6310),
            ("Type samples.pdf", 457891),
        ]
        .into_iter()
        .map(|(name, size)| Entry {
            path: name.into(),
            folder: size == 0,
            size,
        })
        .collect();
        Self {
            root: None,
            current: PathBuf::new(),
            entries,
        }
    }
    pub fn open(path: &Path) -> Result<Self, String> {
        if path.as_os_str().is_empty() {
            return Err("Enter a local directory".into());
        }
        let root = path.canonicalize().map_err(|e| e.to_string())?;
        let mut b = Self {
            root: Some(root),
            ..Self::default()
        };
        b.navigate(Path::new(""))?;
        Ok(b)
    }
    pub fn items(&self) -> Vec<&Entry> {
        let mut rows: Vec<_> = self
            .entries
            .iter()
            .filter(|e| e.path.parent() == Some(&self.current))
            .collect();
        rows.sort_by_key(|r| (!r.folder, r.name().to_lowercase()));
        rows
    }
    fn location(&self, p: &Path) -> Result<PathBuf, String> {
        let root = self.root.as_ref().ok_or("No local directory")?;
        if p.components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return Err("Choose a relative path within the open folder".into());
        }
        let dest = root.join(p).canonicalize().map_err(|e| e.to_string())?;
        if !dest.starts_with(root) {
            return Err("Choose a path within the open folder".into());
        }
        Ok(dest)
    }
    pub fn navigate(&mut self, p: &Path) -> Result<(), String> {
        if self.root.is_some() {
            let dir = self.location(p)?;
            let mut entries = vec![];
            for e in fs::read_dir(dir).map_err(|e| e.to_string())? {
                let e = e.map_err(|e| e.to_string())?;
                let t = e.file_type().map_err(|e| e.to_string())?;
                if !t.is_file() && !t.is_dir() {
                    continue;
                }
                entries.push(Entry {
                    path: p.join(e.file_name()),
                    folder: t.is_dir(),
                    size: e.metadata().map_err(|e| e.to_string())?.len(),
                });
            }
            self.entries = entries;
        } else if !p.as_os_str().is_empty() && !self.entries.iter().any(|e| e.path == p && e.folder)
        {
            return Err("Unknown folder".into());
        }
        self.current = p.to_owned();
        Ok(())
    }
    pub fn copy_to(&mut self, src: &Path, dir: &Path) -> Result<(), String> {
        let name = src.file_name().ok_or("Choose a file")?;
        if self.root.is_some() {
            let source = self.location(src)?;
            let folder = self.location(dir)?;
            if !source.is_file() || !folder.is_dir() {
                return Err("Copy a regular file to a folder".into());
            }
            let mut input = fs::File::open(source).map_err(|e| e.to_string())?;
            let mut stage = tempfile::NamedTempFile::new_in(&folder).map_err(|e| e.to_string())?;
            io::copy(&mut input, &mut stage)
                .and_then(|_| stage.flush())
                .map_err(|e| e.to_string())?;
            stage
                .persist_noclobber(folder.join(name))
                .map_err(|e| e.error.to_string())?;
            if dir == self.current {
                self.navigate(dir)?
            }
        } else {
            if !dir.as_os_str().is_empty()
                && !self.entries.iter().any(|e| e.path == dir && e.folder)
            {
                return Err("Choose a destination folder".into());
            }
            let target = dir.join(name);
            if self.entries.iter().any(|e| e.path == target) {
                return Err("That file already exists".into());
            }
            let file = self
                .entries
                .iter()
                .find(|e| e.path == src && !e.folder)
                .ok_or("Choose a file")?;
            self.entries.push(Entry {
                path: target,
                folder: false,
                size: file.size,
            });
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disk_copy_retains_source_and_existing_destination() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        fs::write(p.join("draft"), "v1").unwrap();
        fs::create_dir(p.join("copies")).unwrap();
        let mut b = Browser::open(p).unwrap();
        b.copy_to(Path::new("draft"), Path::new("copies")).unwrap();
        fs::write(p.join("draft"), "v2").unwrap();
        assert!(b.copy_to(Path::new("draft"), Path::new("copies")).is_err());
        assert_eq!(fs::read_to_string(p.join("copies/draft")).unwrap(), "v1");
        assert!(b.navigate(Path::new("..")).is_err());
        assert_eq!(b.items().len(), 2);
        b.navigate(Path::new("copies")).unwrap();
        assert_eq!(b.items()[0].name(), "draft");
    }
}
