//! Multi-lane Kanban board model with WIP limits, priority, filtering, and undo/redo.
use crate::SearchQuery;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
    Urgent,
}

impl Priority {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Normal => "Normal",
            Self::High => "High",
            Self::Urgent => "Urgent",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Low => Self::Normal,
            Self::Normal => Self::High,
            Self::High => Self::Urgent,
            Self::Urgent => Self::Low,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lane {
    pub id: String,
    pub title: String,
    pub wip_limit: Option<usize>,
}

impl Lane {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            wip_limit: None,
        }
    }

    pub fn wip_limit(mut self, limit: usize) -> Self {
        self.wip_limit = Some(limit);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub lane: String,
    pub assignee: String,
    pub priority: Priority,
    pub tags: Vec<String>,
}

impl Card {
    pub fn new(id: impl Into<String>, title: impl Into<String>, lane: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            lane: lane.into(),
            assignee: String::new(),
            priority: Priority::Normal,
            tags: Vec::new(),
        }
    }

    pub fn assignee(mut self, assignee: impl Into<String>) -> Self {
        self.assignee = assignee.into();
        self
    }

    pub fn priority(mut self, priority: Priority) -> Self {
        self.priority = priority;
        self
    }

    pub fn tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.tags = tags
            .into_iter()
            .map(Into::into)
            .filter(|t| !t.trim().is_empty())
            .collect();
        self
    }

    fn search_blob(&self) -> String {
        let mut out = format!(
            "{}\0{}\0{}\0{}",
            self.id,
            self.title,
            self.assignee,
            self.priority.label()
        );
        for tag in &self.tags {
            out.push('\0');
            out.push_str(tag);
        }
        out.to_lowercase()
    }
}

#[derive(Clone, Debug)]
struct Snapshot {
    cards: Vec<Card>,
    selected: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Board {
    lanes: Vec<Lane>,
    cards: Vec<Card>,
    selected: Option<String>,
    query: String,
    parsed: SearchQuery,
    active_tag: Option<String>,
    next_id: usize,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl Board {
    pub fn new(lanes: Vec<Lane>, cards: Vec<Card>) -> Result<Self, String> {
        if lanes.is_empty() {
            return Err("Provide at least one lane".into());
        }
        let mut lane_ids = HashSet::new();
        for lane in &lanes {
            if lane.id.trim().is_empty() || lane.title.trim().is_empty() {
                return Err("Lane ID and title cannot be blank".into());
            }
            if !lane_ids.insert(lane.id.as_str()) {
                return Err(format!("Duplicate lane ID {}", lane.id));
            }
            if lane.wip_limit == Some(0) {
                return Err(format!("WIP limit for {} must be at least 1", lane.title));
            }
        }
        let mut card_ids = HashSet::new();
        for card in &cards {
            if card.id.trim().is_empty() || card.title.trim().is_empty() {
                return Err("Card ID and title cannot be blank".into());
            }
            if !card_ids.insert(card.id.as_str()) {
                return Err(format!("Duplicate card ID {}", card.id));
            }
            if !lane_ids.contains(card.lane.as_str()) {
                return Err(format!("Unknown lane {} for card {}", card.lane, card.id));
            }
        }
        let selected = cards.first().map(|c| c.id.clone());
        let next_id = cards.len() + 1;
        Ok(Self {
            lanes,
            cards,
            selected,
            query: String::new(),
            parsed: SearchQuery::default(),
            active_tag: None,
            next_id,
            undo: Vec::new(),
            redo: Vec::new(),
        })
    }

    pub fn lanes(&self) -> &[Lane] {
        &self.lanes
    }

    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    pub fn card(&self, id: &str) -> Option<&Card> {
        self.cards.iter().find(|c| c.id == id)
    }

    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn select(&mut self, card_id: Option<&str>) {
        self.selected = card_id
            .filter(|id| self.cards.iter().any(|c| c.id == *id))
            .map(str::to_owned);
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn search(&mut self, query: &str) {
        self.query = query.to_owned();
        self.parsed = SearchQuery::all_terms(query);
    }

    pub fn active_tag(&self) -> Option<&str> {
        self.active_tag.as_deref()
    }

    pub fn set_tag(&mut self, tag: Option<String>) {
        self.active_tag = tag.filter(|t| !t.trim().is_empty());
    }

    pub fn clear_filters(&mut self) {
        self.query.clear();
        self.parsed = SearchQuery::default();
        self.active_tag = None;
    }

    pub fn all_tags(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut tags = Vec::new();
        for card in &self.cards {
            for tag in &card.tags {
                if seen.insert(tag.to_lowercase()) {
                    tags.push(tag.clone());
                }
            }
        }
        tags.sort_by_key(|t| t.to_lowercase());
        tags
    }

    pub fn lane_count(&self, lane_id: &str) -> usize {
        self.cards.iter().filter(|c| c.lane == lane_id).count()
    }

    pub fn is_over_wip(&self, lane_id: &str) -> bool {
        self.lanes
            .iter()
            .find(|l| l.id == lane_id)
            .and_then(|l| l.wip_limit)
            .is_some_and(|limit| self.lane_count(lane_id) > limit)
    }

    pub fn is_at_wip(&self, lane_id: &str) -> bool {
        self.lanes
            .iter()
            .find(|l| l.id == lane_id)
            .and_then(|l| l.wip_limit)
            .is_some_and(|limit| self.lane_count(lane_id) >= limit)
    }

    fn matches(&self, card: &Card) -> bool {
        if let Some(tag) = &self.active_tag
            && !card.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
        {
            return false;
        }
        self.parsed.is_empty() || self.parsed.matches(&card.search_blob())
    }

    pub fn visible_in_lane(&self, lane_id: &str) -> Vec<&Card> {
        self.cards
            .iter()
            .filter(|c| c.lane == lane_id && self.matches(c))
            .collect()
    }

    /// Whether the current search and tag filter show this card. Movement commands
    /// act on visible cards only.
    pub fn is_visible(&self, card_id: &str) -> bool {
        self.cards
            .iter()
            .any(|c| c.id == card_id && self.matches(c))
    }

    pub fn total_cards(&self) -> usize {
        self.cards.len()
    }

    pub fn visible_cards(&self) -> usize {
        self.cards.iter().filter(|c| self.matches(c)).count()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn record_undo(&mut self) {
        self.undo.push(Snapshot {
            cards: self.cards.clone(),
            selected: self.selected.clone(),
        });
        self.redo.clear();
    }

    fn check_wip(&self, lane_id: &str) -> Result<(), String> {
        let lane = self
            .lanes
            .iter()
            .find(|l| l.id == lane_id)
            .ok_or_else(|| format!("Unknown lane {lane_id}"))?;
        if let Some(limit) = lane.wip_limit
            && self.lane_count(lane_id) >= limit
        {
            return Err(format!("{} is at its WIP limit ({limit})", lane.title));
        }
        Ok(())
    }

    pub fn add(&mut self, card: Card) -> Result<(), String> {
        if card.id.trim().is_empty() {
            return Err("Card ID cannot be blank".into());
        }
        if card.title.trim().is_empty() {
            return Err("Enter a card title".into());
        }
        if self.cards.iter().any(|c| c.id == card.id) {
            return Err(format!("Card {} already exists", card.id));
        }
        self.check_wip(&card.lane)?;
        self.record_undo();
        self.selected = Some(card.id.clone());
        self.cards.push(card);
        Ok(())
    }

    pub fn add_card(
        &mut self,
        title: &str,
        lane_id: &str,
        priority: Priority,
        assignee: &str,
        tags: Vec<String>,
    ) -> Result<String, String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("Enter a card title".into());
        }
        let mut id = format!("card-{}", self.next_id);
        while self.cards.iter().any(|c| c.id == id) {
            self.next_id += 1;
            id = format!("card-{}", self.next_id);
        }
        let card = Card::new(id.clone(), title, lane_id)
            .priority(priority)
            .assignee(assignee.trim())
            .tags(tags);
        self.add(card)?;
        self.next_id += 1;
        Ok(id)
    }

    pub fn move_card(&mut self, card_id: &str, target_lane: &str) -> Result<(), String> {
        let idx = self
            .cards
            .iter()
            .position(|c| c.id == card_id)
            .ok_or_else(|| format!("Unknown card {card_id}"))?;
        if self.cards[idx].lane == target_lane {
            return Ok(());
        }
        self.check_wip(target_lane)?;
        self.record_undo();
        let mut card = self.cards.remove(idx);
        card.lane = target_lane.to_owned();
        self.selected = Some(card.id.clone());
        self.cards.push(card);
        Ok(())
    }

    pub fn step_lane(&mut self, card_id: &str, delta: isize) -> Result<(), String> {
        let card = self
            .card(card_id)
            .ok_or_else(|| format!("Unknown card {card_id}"))?;
        let lane_idx = self
            .lanes
            .iter()
            .position(|l| l.id == card.lane)
            .ok_or_else(|| "Card lane missing".to_owned())?;
        let target_idx = lane_idx as isize + delta;
        if target_idx < 0 || target_idx as usize >= self.lanes.len() {
            return Err("Already at the edge lane".into());
        }
        let target_lane = self.lanes[target_idx as usize].id.clone();
        self.move_card(card_id, &target_lane)
    }

    /// Move a card up or down among the cards shown in its lane. A card hidden by the
    /// filter cannot be moved, and the moved card passes its nearest visible neighbor
    /// rather than a hidden one. Returns false at the visible edge or for a hidden card.
    pub fn reorder_in_lane(&mut self, card_id: &str, delta: isize) -> bool {
        if delta == 0 {
            return false;
        }
        let Some(pos) = self.cards.iter().position(|c| c.id == card_id) else {
            return false;
        };
        let lane = self.cards[pos].lane.clone();
        let shown: Vec<usize> = self
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| c.lane == lane && self.matches(c))
            .map(|(i, _)| i)
            .collect();
        let Some(local) = shown.iter().position(|&i| i == pos) else {
            return false;
        };
        let target_local = local as isize + delta;
        if target_local < 0 || target_local as usize >= shown.len() {
            return false;
        }
        self.record_undo();
        crate::move_past(&mut self.cards, pos, shown[target_local as usize]);
        self.selected = Some(card_id.to_owned());
        true
    }

    pub fn cycle_priority(&mut self, card_id: &str) -> bool {
        let Some(pos) = self.cards.iter().position(|c| c.id == card_id) else {
            return false;
        };
        self.record_undo();
        self.cards[pos].priority = self.cards[pos].priority.next();
        self.selected = Some(card_id.to_owned());
        true
    }

    pub fn remove_card(&mut self, card_id: &str) -> Result<Card, String> {
        let idx = self
            .cards
            .iter()
            .position(|c| c.id == card_id)
            .ok_or_else(|| format!("Unknown card {card_id}"))?;
        self.record_undo();
        let removed = self.cards.remove(idx);
        if self.selected.as_deref() == Some(card_id) {
            let next = self
                .cards
                .iter()
                .find(|c| c.lane == removed.lane && self.matches(c))
                .or_else(|| self.cards.iter().find(|c| self.matches(c)))
                .map(|c| c.id.clone());
            self.selected = next;
        }
        Ok(removed)
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        self.redo.push(Snapshot {
            cards: std::mem::replace(&mut self.cards, prev.cards),
            selected: std::mem::replace(&mut self.selected, prev.selected),
        });
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(Snapshot {
            cards: std::mem::replace(&mut self.cards, next.cards),
            selected: std::mem::replace(&mut self.selected, next.selected),
        });
        true
    }
}
