/// Rectangular plain-text cells with inclusive selection and transactional TSV paste.
#[derive(Clone, Debug)]
pub struct Sheet {
    cells: Vec<Vec<String>>,
    anchor: [usize; 2],
    active: [usize; 2],
    undo: Vec<Edit>,
}
#[derive(Clone, Debug)]
struct Edit {
    before: Vec<(usize, usize, String)>,
    active: [usize; 2],
    anchor: [usize; 2],
}
impl Sheet {
    pub fn new(cells: Vec<Vec<String>>) -> Result<Self, String> {
        if cells.is_empty()
            || cells[0].is_empty()
            || cells.iter().any(|r| r.len() != cells[0].len())
        {
            return Err("Expected a nonempty rectangle".into());
        }
        Ok(Self {
            cells,
            active: [0, 0],
            anchor: [0, 0],
            undo: Vec::new(),
        })
    }
    pub fn rows(&self) -> &[Vec<String>] {
        &self.cells
    }
    pub fn active(&self) -> [usize; 2] {
        self.active
    }
    pub fn select(&mut self, r: usize, c: usize, extend: bool) {
        self.active = [r.min(self.cells.len() - 1), c.min(self.cells[0].len() - 1)];
        if !extend {
            self.anchor = self.active
        }
    }
    pub fn bounds(&self) -> [usize; 4] {
        let [a, b] = self.anchor;
        let [r, c] = self.active;
        [a.min(r), b.min(c), a.max(r), b.max(c)]
    }
    pub fn copy(&self) -> String {
        let [r, c, y, x] = self.bounds();
        self.cells[r..=y]
            .iter()
            .map(|row| row[c..=x].join("\t"))
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn paste(&mut self, text: &str) -> Result<(), String> {
        let text = text.strip_suffix('\n').unwrap_or(text);
        let block: Vec<Vec<&str>> = text
            .split('\n')
            .map(|s| s.trim_end_matches('\r').split('\t').collect())
            .collect();
        let [r, c, _, _] = self.bounds();
        let w = block[0].len();
        if block.iter().any(|row| row.len() != w)
            || r + block.len() > self.cells.len()
            || c + w > self.cells[0].len()
        {
            return Err("Paste a rectangular range that fits the sheet".into());
        }
        let mut old = Vec::new();
        for (i, row) in block.iter().enumerate() {
            for (j, s) in row.iter().enumerate() {
                old.push((
                    r + i,
                    c + j,
                    std::mem::replace(&mut self.cells[r + i][c + j], s.to_string()),
                ));
            }
        }
        self.undo.push(Edit {
            before: old,
            active: self.active,
            anchor: self.anchor,
        });
        self.anchor = [r, c];
        self.active = [r + block.len() - 1, c + w - 1];
        Ok(())
    }
    pub fn undo(&mut self) -> bool {
        let Some(changes) = self.undo.pop() else {
            return false;
        };
        self.active = changes.active;
        self.anchor = changes.anchor;
        for (r, c, old) in changes.before {
            self.cells[r][c] = old;
        }
        true
    }
}
