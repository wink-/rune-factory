#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(i64),
    Flag(bool),
}
#[derive(Clone, Debug)]
pub enum Kind {
    Text { required: bool },
    Number { min: i64, max: i64 },
    Flag,
}
#[derive(Clone, Debug)]
pub struct Field {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub initial: Value,
}
impl Field {
    pub fn text(id: &'static str, label: &'static str, value: &str, required: bool) -> Self {
        Self {
            id,
            label,
            kind: Kind::Text { required },
            initial: Value::Text(value.into()),
        }
    }
    pub fn number(id: &'static str, label: &'static str, value: i64, min: i64, max: i64) -> Self {
        Self {
            id,
            label,
            kind: Kind::Number { min, max },
            initial: Value::Number(value),
        }
    }
    pub fn flag(id: &'static str, label: &'static str, value: bool) -> Self {
        Self {
            id,
            label,
            kind: Kind::Flag,
            initial: Value::Flag(value),
        }
    }
    pub fn parse(&self, text: &str, flag: bool) -> Result<Value, String> {
        match self.kind {
            Kind::Text { required } if required && text.trim().is_empty() => {
                Err(format!("Enter {}", self.label.to_lowercase()))
            }
            Kind::Text { .. } => Ok(Value::Text(text.to_owned())),
            Kind::Flag => Ok(Value::Flag(flag)),
            Kind::Number { min, max } => text
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|n| (min..=max).contains(n))
                .map(Value::Number)
                .ok_or_else(|| format!("Use a whole number from {min} to {max}")),
        }
    }
}
