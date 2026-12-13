/// A predicate over named fields. Blank draft rules are ignored in both AND and OR groups.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Contains,
    Equals,
    Greater,
    Less,
}
impl Op {
    pub fn label(self) -> &'static str {
        match self {
            Self::Contains => "contains",
            Self::Equals => "equals",
            Self::Greater => "above",
            Self::Less => "below",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Contains => Self::Equals,
            Self::Equals => Self::Greater,
            Self::Greater => Self::Less,
            Self::Less => Self::Contains,
        }
    }
}
#[derive(Debug, Clone)]
pub enum Query {
    Rule {
        field: String,
        op: Op,
        value: String,
    },
    Group {
        all: bool,
        children: Vec<Query>,
    },
}
impl Query {
    pub fn rule(field: &str, op: Op, value: &str) -> Self {
        Self::Rule {
            field: field.into(),
            op,
            value: value.into(),
        }
    }
    pub fn group(all: bool, children: Vec<Query>) -> Self {
        Self::Group { all, children }
    }
    pub fn at_mut(&mut self, path: &[usize]) -> Option<&mut Self> {
        let mut node = self;
        for &i in path {
            let Self::Group { children, .. } = node else {
                return None;
            };
            node = children.get_mut(i)?;
        }
        Some(node)
    }
    pub fn matches<'a>(&self, get: impl Fn(&str) -> Option<&'a str>) -> bool {
        self.test(&get).unwrap_or(true)
    }
    fn test<'a>(&self, get: &impl Fn(&str) -> Option<&'a str>) -> Option<bool> {
        match self {
            Self::Group { all, children } => {
                let mut result = None;
                for child in children {
                    if let Some(hit) = child.test(get) {
                        if hit != *all {
                            return Some(hit);
                        }
                        result = Some(hit);
                    }
                }
                result
            }
            Self::Rule { field, op, value } => {
                let value = value.trim();
                if value.is_empty() {
                    return None;
                }
                let Some(input) = get(field) else {
                    return Some(false);
                };
                Some(match op {
                    Op::Contains => input.to_lowercase().contains(&value.to_lowercase()),
                    Op::Equals => input.to_lowercase() == value.to_lowercase(),
                    Op::Greater | Op::Less => {
                        match (input.trim().parse::<f64>(), value.parse::<f64>()) {
                            (Ok(a), Ok(b)) if a.is_finite() && b.is_finite() => {
                                if *op == Op::Greater { a > b } else { a < b }
                            }
                            _ => false,
                        }
                    }
                })
            }
        }
    }
}

/// Subsequence matching, preferring contiguous matches, then shorter gaps and earlier starts.
pub fn fuzzy_rank(label: &str, query: &str) -> Option<usize> {
    let label = label.to_lowercase();
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    if let Some(at) = label.find(&query) {
        return Some(at);
    }
    let mut iter = label.chars();
    let mut cost = label.len() + 1;
    for ch in query.chars().filter(|ch| !ch.is_whitespace()) {
        cost += iter.position(|c| c == ch)?;
    }
    Some(cost)
}
