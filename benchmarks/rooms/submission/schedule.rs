//! A single day. Room and start hour uniquely identify a reservation.
pub const OPEN: u32 = 9;
pub const CLOSE: u32 = 17;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Room {
    #[default]
    Oak,
    Elm,
}

impl Room {
    pub fn name(self) -> &'static str {
        match self {
            Self::Oak => "Oak",
            Self::Elm => "Elm",
        }
    }
}

#[derive(Clone)]
pub struct Booking {
    pub title: String,
    pub start: u32,
    pub end: u32,
}

impl Booking {
    fn new(title: &str, start: u32, end: u32) -> Self {
        Self {
            title: title.to_owned(),
            start,
            end,
        }
    }

    pub fn overlaps(&self, start: u32, end: u32) -> bool {
        start < self.end && self.start < end
    }

    pub fn range(&self) -> String {
        format!("{:02}:00 – {:02}:00", self.start, self.end)
    }
}

pub struct Day {
    pub room: Room,
    rooms: [Vec<Booking>; 2],
    // There can be at most eight events in a room. Retain just that room.
    previous: Option<(Room, Vec<Booking>)>,
}

impl Default for Day {
    fn default() -> Self {
        Self {
            room: Room::Oak,
            rooms: [
                vec![
                    Booking::new("Pottery", 10, 12),
                    Booking::new("Choir", 14, 15),
                ],
                vec![Booking::new("Chess", 11, 13)],
            ],
            previous: None,
        }
    }
}

fn hour(input: &str) -> Result<u32, String> {
    let digits = input.trim();
    if digits.bytes().all(|b| b.is_ascii_digit())
        && let Ok(value) = digits.parse::<u32>()
    {
        return Ok(value);
    }
    Err("Use whole hours, such as 09 or 15.".into())
}

impl Day {
    pub fn list(&self) -> &[Booking] {
        &self.rooms[self.room as usize]
    }

    pub fn remaining(&self) -> u32 {
        CLOSE - OPEN - self.list().iter().map(|b| b.end - b.start).sum::<u32>()
    }

    fn begin_change(&mut self) -> &mut Vec<Booking> {
        let list = &mut self.rooms[self.room as usize];
        self.previous = Some((self.room, list.clone()));
        list
    }

    pub fn reserve(&mut self, title: &str, start: &str, end: &str) -> Result<u32, String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("Enter an event title.".into());
        }
        let (start, end) = (hour(start)?, hour(end)?);
        if start < OPEN || end > CLOSE || start >= CLOSE || end <= OPEN {
            return Err("Use hours from 09 to 17.".into());
        }
        if start >= end {
            return Err("End must be later than start.".into());
        }
        if let Some(event) = self.list().iter().find(|event| event.overlaps(start, end)) {
            return Err(format!("Time conflict with {}.", event.range()));
        }
        let index = self.list().partition_point(|event| event.start < start);
        self.begin_change()
            .insert(index, Booking::new(title, start, end));
        Ok(start)
    }

    pub fn cancel(&mut self, start: u32) {
        if let Some(i) = self.list().iter().position(|event| event.start == start) {
            self.begin_change().remove(i);
        }
    }

    pub fn undo_room(&self) -> Option<Room> {
        self.previous.as_ref().map(|(room, _)| *room)
    }

    pub fn undo(&mut self) {
        if let Some((room, list)) = self.previous.take() {
            self.rooms[room as usize] = list;
            self.room = room;
        }
    }
}
