//! Multi-select token/tag set with fuzzy suggestions, custom creation, limits, and undo.
use crate::fuzzy_rank;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TagTone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagOption {
    pub id: String,
    pub label: String,
    pub detail: String,
    pub tone: TagTone,
}

impl TagOption {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: String::new(),
            tone: TagTone::Neutral,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn tone(mut self, tone: TagTone) -> Self {
        self.tone = tone;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagPolicy {
    pub max_tags: Option<usize>,
    pub allow_custom: bool,
    pub max_len: usize,
}

impl Default for TagPolicy {
    fn default() -> Self {
        Self {
            max_tags: None,
            allow_custom: true,
            max_len: 32,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TokenSet {
    options: Vec<TagOption>,
    selected: Vec<TagOption>,
    policy: TagPolicy,
    undo: Vec<Vec<TagOption>>,
}

fn slug(label: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in label.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        label.trim().to_lowercase()
    } else {
        trimmed.to_owned()
    }
}

impl TokenSet {
    pub fn new(
        options: Vec<TagOption>,
        initial: Vec<String>,
        policy: TagPolicy,
    ) -> Result<Self, String> {
        if policy.max_len == 0 {
            return Err("Tag max_len must be at least 1".into());
        }
        let mut ids = HashSet::new();
        for opt in &options {
            if opt.id.trim().is_empty() || opt.label.trim().is_empty() {
                return Err("Tag option ID and label cannot be blank".into());
            }
            if !ids.insert(opt.id.to_lowercase()) {
                return Err(format!("Duplicate tag option {}", opt.id));
            }
        }
        let mut set = Self {
            options,
            selected: Vec::new(),
            policy,
            undo: Vec::new(),
        };
        for item in initial {
            set.add_text(&item)?;
        }
        set.undo.clear();
        Ok(set)
    }

    pub fn options(&self) -> &[TagOption] {
        &self.options
    }

    pub fn selected(&self) -> &[TagOption] {
        &self.selected
    }

    pub fn policy(&self) -> TagPolicy {
        self.policy
    }

    pub fn remaining(&self) -> Option<usize> {
        self.policy
            .max_tags
            .map(|max| max.saturating_sub(self.selected.len()))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn contains(&self, id_or_label: &str) -> bool {
        let needle = id_or_label.trim();
        self.selected
            .iter()
            .any(|t| t.id.eq_ignore_ascii_case(needle) || t.label.eq_ignore_ascii_case(needle))
    }

    pub fn suggestions(&self, query: &str) -> Vec<&TagOption> {
        let q = query.trim();
        let mut hits: Vec<(usize, usize, &TagOption)> = self
            .options
            .iter()
            .enumerate()
            .filter(|(_, opt)| !self.contains(&opt.id))
            .filter_map(|(idx, opt)| {
                if q.is_empty() {
                    return Some((0, idx, opt));
                }
                let rank = fuzzy_rank(&opt.label, q)
                    .into_iter()
                    .chain(fuzzy_rank(&opt.id, q).map(|r| r + 8))
                    .chain(fuzzy_rank(&opt.detail, q).map(|r| r + 20))
                    .min()?;
                Some((rank, idx, opt))
            })
            .collect();
        hits.sort_by_key(|(rank, idx, _)| (*rank, *idx));
        hits.into_iter().map(|(_, _, opt)| opt).collect()
    }

    fn check_capacity(&self) -> Result<(), String> {
        if let Some(max) = self.policy.max_tags
            && self.selected.len() >= max
        {
            return Err(format!("Maximum of {max} tags reached"));
        }
        Ok(())
    }

    pub fn add_option(&mut self, id: &str) -> Result<(), String> {
        let opt = self
            .options
            .iter()
            .find(|o| o.id.eq_ignore_ascii_case(id))
            .cloned()
            .ok_or_else(|| format!("Unknown tag {id}"))?;
        if self.contains(&opt.id) || self.contains(&opt.label) {
            return Err(format!("{} is already selected", opt.label));
        }
        self.check_capacity()?;
        self.undo.push(self.selected.clone());
        self.selected.push(opt);
        Ok(())
    }

    pub fn add_text(&mut self, raw: &str) -> Result<String, String> {
        let clean = raw.trim();
        if clean.is_empty() {
            return Err("Enter a tag name".into());
        }
        if clean.chars().count() > self.policy.max_len {
            return Err(format!(
                "Keep tags under {} characters",
                self.policy.max_len
            ));
        }
        if let Some(existing) = self
            .options
            .iter()
            .find(|o| o.id.eq_ignore_ascii_case(clean) || o.label.eq_ignore_ascii_case(clean))
            .cloned()
        {
            self.add_option(&existing.id)?;
            return Ok(existing.id);
        }
        if !self.policy.allow_custom {
            return Err(format!("Choose a listed option instead of \"{clean}\""));
        }
        if self.contains(clean) {
            return Err(format!("{clean} is already selected"));
        }
        self.check_capacity()?;
        let base = slug(clean);
        let mut id = format!("custom-{base}");
        let mut n = 2usize;
        while self.selected.iter().any(|t| t.id.eq_ignore_ascii_case(&id))
            || self.options.iter().any(|t| t.id.eq_ignore_ascii_case(&id))
        {
            id = format!("custom-{base}-{n}");
            n += 1;
        }
        self.undo.push(self.selected.clone());
        self.selected.push(TagOption {
            id: id.clone(),
            label: clean.to_owned(),
            detail: "Custom".into(),
            tone: TagTone::Accent,
        });
        Ok(id)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let Some(pos) = self
            .selected
            .iter()
            .position(|t| t.id.eq_ignore_ascii_case(id))
        else {
            return false;
        };
        self.undo.push(self.selected.clone());
        self.selected.remove(pos);
        true
    }

    pub fn pop_last(&mut self) -> Option<TagOption> {
        if self.selected.is_empty() {
            return None;
        }
        self.undo.push(self.selected.clone());
        self.selected.pop()
    }

    pub fn clear(&mut self) -> bool {
        if self.selected.is_empty() {
            return false;
        }
        self.undo.push(self.selected.clone());
        self.selected.clear();
        true
    }

    /// Undo the last tag change. This model keeps undo history only; there is no redo.
    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        self.selected = prev;
        true
    }
}
