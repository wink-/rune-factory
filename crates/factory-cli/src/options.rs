use crate::Result;
use std::path::Path;

pub fn flag(args: &mut Vec<&str>, name: &str) -> bool {
    if let Some(i) = args.iter().position(|v| *v == name) {
        args.remove(i);
        true
    } else {
        false
    }
}

pub fn value<'a>(args: &mut Vec<&'a str>, name: &str) -> Result<Option<&'a str>> {
    let Some(i) = args.iter().position(|s| *s == name) else {
        return Ok(None);
    };
    args.remove(i);
    if args
        .get(i)
        .is_none_or(|v| v.starts_with('-') || v.is_empty())
    {
        return Err(format!("{name} requires a value").into());
    }
    Ok(Some(args.remove(i)))
}

pub fn limit(args: &mut Vec<&str>) -> Result<Option<usize>> {
    value(args, "--limit")?
        .map(|s| match s.parse::<usize>() {
            Ok(n) if n > 0 => Ok(n),
            _ => Err("expected a positive --limit".into()),
        })
        .transpose()
}

pub fn finish(args: &[&str]) -> Result<()> {
    if let Some(v) = args.first() {
        return Err(format!("unexpected argument {v}").into());
    }
    Ok(())
}

pub fn pair<'a>(args: &[&'a str]) -> Result<(&'a Path, &'a Path)> {
    match args {
        [a, b] if !a.starts_with('-') && !b.starts_with('-') => Ok((Path::new(*a), Path::new(*b))),
        _ => Err("expected two directories".into()),
    }
}
