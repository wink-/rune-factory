#![forbid(unsafe_code)]

//! Offline sample data shared by the CLI replay and the desktop view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Healthy,
    Slow,
    Offline,
}

impl Health {
    pub fn label(self) -> &'static str {
        match self {
            Self::Healthy => "Healthy",
            Self::Slow => "Degraded",
            Self::Offline => "Offline",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Service {
    pub id: &'static str,
    pub name: &'static str,
    pub port: u16,
    pub samples: [Option<u16>; 24],
}

impl Service {
    pub fn latest(&self) -> Option<u16> {
        self.samples[23]
    }

    pub fn health(&self) -> Health {
        match self.latest() {
            None => Health::Offline,
            Some(ms) if ms >= 250 => Health::Slow,
            Some(_) => Health::Healthy,
        }
    }
}

pub fn services(recovered: bool) -> [Service; 5] {
    [
        ("gateway", "API gateway", 8080, 42),
        ("queue", "Job queue", 5672, 31),
        ("database", "PostgreSQL", 5432, 12),
        ("cache", "Redis cache", 6379, 5),
        ("search", "Search index", 9200, 68),
    ]
    .map(|(id, name, port, base)| {
        let samples = std::array::from_fn(|i| {
            let tick = i + usize::from(recovered);
            match (id, tick) {
                ("queue", 20..=23) => Some([271, 388, 302, 426][tick - 20]),
                ("search", 22..=23) => None,
                _ => Some(base + ((tick * 37 + base as usize) % 19) as u16),
            }
        });
        Service {
            id,
            name,
            port,
            samples,
        }
    })
}

pub fn issue_count(services: &[Service]) -> usize {
    services
        .iter()
        .filter(|service| service.health() != Health::Healthy)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_appends_one_sample_and_preserves_history() {
        let before = services(false);
        let after = services(true);
        assert_eq!(issue_count(&before), 2);
        assert_eq!(issue_count(&after), 0);
        assert_eq!(before[1].health(), Health::Slow);
        assert_eq!(before[4].health(), Health::Offline);
        for (old, new) in before.iter().zip(after) {
            assert_eq!(old.id, new.id);
            assert_eq!(old.samples[1..], new.samples[..23]);
        }
    }

    #[test]
    fn threshold_is_inclusive() {
        let mut service = services(false)[0];
        service.samples[23] = Some(249);
        assert_eq!(service.health(), Health::Healthy);
        service.samples[23] = Some(250);
        assert_eq!(service.health(), Health::Slow);
    }
}
