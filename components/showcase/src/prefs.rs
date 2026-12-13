//! Save and load only on explicit user actions. Scene creation never reads disk.
use crate::{PAGES, State};
use rune_extras::GridLayout;
use std::{fs, path::PathBuf};

impl State {
    pub fn encode(&self) -> Result<String, String> {
        let layout = match self.page {
            0 => self.services.layout(),
            1 => self.ledger.layout(),
            2 => self.stock.layout(),
            6 => return self.panels.json(),
            _ => return Err("No layout".into()),
        };
        serde_json::to_string_pretty(&layout).map_err(|e| e.to_string())
    }
    pub fn decode(&mut self, s: &str) -> Result<(), String> {
        if self.page == 6 {
            return self.panels.restore(s);
        }
        let l: GridLayout = serde_json::from_str(s).map_err(|e| e.to_string())?;
        match self.page {
            0 => self.services.restore(&l),
            1 => self.ledger.restore(&l),
            2 => self.stock.restore(&l),
            _ => Err("No layout".into()),
        }
    }
    fn layout_file(&self) -> Result<PathBuf, String> {
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("XDG_STATE_HOME"))
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".local/state")))
            .ok_or("No settings directory")?;
        Ok(base
            .join("rune-extras-showcase")
            .join(format!("{}.json", PAGES[self.page].0)))
    }
    pub fn settings(&mut self, save: bool) {
        let result = (|| -> Result<&str, String> {
            let file = self.layout_file()?;
            if save {
                let contents = self.encode()?;
                fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
                let tmp = file.with_extension("json.tmp");
                fs::write(&tmp, contents)
                    .and_then(|()| fs::rename(tmp, file))
                    .map_err(|e| e.to_string())?;
                Ok("Layout saved")
            } else {
                let json = fs::read_to_string(file).map_err(|_| "No readable layout saved")?;
                self.decode(&json)?;
                Ok("Layout restored")
            }
        })();
        self.notice = result.map(str::to_owned).unwrap_or_else(|s| s);
    }
}
