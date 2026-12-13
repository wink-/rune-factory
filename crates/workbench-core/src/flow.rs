//! The editor describes an ordered chain of text transformations. No external actions.
use std::collections::{HashMap, HashSet};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Input,
    Trim,
    Upper,
    Lower,
    Slug,
    Output,
}
impl Op {
    pub fn label(self) -> &'static str {
        match self {
            Self::Input => "Source",
            Self::Trim => "Trim",
            Self::Upper => "Uppercase",
            Self::Lower => "Lowercase",
            Self::Slug => "Slug",
            Self::Output => "Result",
        }
    }
    pub fn parse(label: &str) -> Result<Self, String> {
        [
            Self::Input,
            Self::Trim,
            Self::Upper,
            Self::Lower,
            Self::Slug,
            Self::Output,
        ]
        .into_iter()
        .find(|op| op.label() == label)
        .ok_or_else(|| "Choose a valid step".into())
    }
}
pub fn execute(
    input: &str,
    nodes: &[(&str, Op)],
    edges: &[(&str, &str)],
) -> Result<Vec<(Op, String)>, String> {
    let tasks: HashMap<_, _> = nodes.iter().copied().collect();
    if tasks.len() != nodes.len()
        || nodes.iter().filter(|n| n.1 == Op::Input).count() != 1
        || nodes.iter().filter(|n| n.1 == Op::Output).count() != 1
    {
        return Err("Use exactly one source and one result".into());
    }
    let mut next = HashMap::new();
    let mut incoming = HashSet::new();
    for &(a, b) in edges {
        if !tasks.contains_key(a)
            || !tasks.contains_key(b)
            || tasks[a] == Op::Output
            || tasks[b] == Op::Input
        {
            return Err("Check the source and result connections".into());
        }
        if next.insert(a, b).is_some() || !incoming.insert(b) {
            return Err("Use one connection per port".into());
        }
    }
    let mut id = nodes.iter().find(|n| n.1 == Op::Input).unwrap().0;
    let mut value = input.to_owned();
    let mut trace = Vec::new();
    let mut visited = HashSet::new();
    loop {
        if !visited.insert(id) {
            return Err("Remove the cycle".into());
        }
        let op = tasks[id];
        value = match op {
            Op::Trim => value.trim().to_owned(),
            Op::Upper => value.to_uppercase(),
            Op::Lower => value.to_lowercase(),
            Op::Slug => value
                .split(|c: char| !c.is_alphanumeric())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("-"),
            _ => value,
        };
        trace.push((op, value.clone()));
        if op == Op::Output {
            break;
        }
        id = next
            .get(id)
            .ok_or_else(|| format!("Connect the output of {}", op.label()))?;
    }
    if visited.len() != nodes.len() {
        return Err("Connect or remove unused steps".into());
    }
    Ok(trace)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_connections_and_rejects_invalid_routes() {
        use Op::*;
        let nodes = [("d", Output), ("b", Lower), ("a", Input), ("c", Slug)];
        let trace = execute(
            "  Étude No. 4 ",
            &nodes,
            &[("b", "c"), ("a", "b"), ("c", "d")],
        )
        .unwrap();
        assert_eq!(trace.last().unwrap().1, "étude-no-4");
        for invalid in [
            vec![("a", "d")],
            vec![("a", "b"), ("a", "d")],
            vec![("b", "c"), ("c", "b")],
            vec![("a", "z")],
        ] {
            assert!(execute("x", &nodes, &invalid).is_err());
        }
    }
}
