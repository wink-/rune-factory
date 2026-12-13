use crate::Result;
use png::{BitDepth, ColorType, Decoder, Transformations};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

fn scenes(dir: &Path) -> Result<BTreeSet<OsString>> {
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        {
            names.insert(entry.file_name());
        }
    }
    Ok(names)
}

struct Frame {
    size: (u32, u32),
    pixels: Vec<[u8; 4]>,
}

fn read(path: &Path) -> Result<Frame> {
    let mut decoder = Decoder::new(BufReader::new(File::open(path)?));
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder.read_info()?;
    let size = reader
        .output_buffer_size()
        .filter(|n| *n <= 128 * 1024 * 1024)
        .ok_or("PNG too large")?;
    let mut bytes = vec![0; size];
    let frame = reader.next_frame(&mut bytes)?;
    let rgba = match (frame.color_type, frame.bit_depth) {
        (ColorType::Rgba, BitDepth::Eight) => true,
        (ColorType::Rgb, BitDepth::Eight) => false,
        _ => return Err("expected 8-bit RGB or RGBA snapshots".into()),
    };
    let pixels = bytes[..frame.buffer_size()]
        .chunks_exact(if rgba { 4 } else { 3 })
        .map(|px| [px[0], px[1], px[2], if rgba { px[3] } else { 255 }])
        .collect();
    Ok(Frame {
        size: (frame.width, frame.height),
        pixels,
    })
}

pub fn run(args: &[&str], machine: bool) -> Result<()> {
    let mut args = args.to_vec();
    let intersection = crate::options::flag(&mut args, "--intersection");
    let (a, b) = crate::options::pair(&args)?;
    report(a, b, intersection, machine)
}

pub fn compare(baseline: &Path, current: &Path) -> Result<()> {
    report(baseline, current, false, false)
}

fn report(baseline: &Path, current: &Path, intersection: bool, machine: bool) -> Result<()> {
    use serde_json::json;
    let expected = scenes(baseline)?;
    let actual = scenes(current)?;
    let missing: Vec<_> = expected
        .difference(&actual)
        .map(|s| s.to_string_lossy())
        .collect();
    let extra: Vec<_> = actual
        .difference(&expected)
        .map(|s| s.to_string_lossy())
        .collect();
    let mut files = vec![];
    let mut changed = 0;
    if !machine {
        for name in &missing {
            println!("missing: {name}")
        }
        for name in &extra {
            println!("extra: {name}")
        }
    }
    for file in expected.intersection(&actual) {
        let a = read(&baseline.join(file))?;
        let b = read(&current.join(file))?;
        let name = file.to_string_lossy();
        let pixels = (a.size == b.size).then(|| {
            a.pixels
                .iter()
                .zip(&b.pixels)
                .filter(|(x, y)| x != y)
                .count()
        });
        let status = match pixels {
            None => "resized",
            Some(0) => "unchanged",
            _ => "changed",
        };
        changed += usize::from(status != "unchanged");
        if !machine {
            if let Some(n) = pixels {
                println!("{name} {n} of {} pixels changed", a.pixels.len())
            } else {
                println!("{name} size {:?} -> {:?}", a.size, b.size)
            }
        }
        files.push(json!({"name":name,"status":status,"before":a.size,"after":b.size,"changed_pixels":pixels,"total_pixels":a.pixels.len()}));
    }
    let passed = !files.is_empty()
        && changed == 0
        && (intersection || (missing.is_empty() && extra.is_empty()));
    if machine {
        println!(
            "{}",
            json!({"ok":passed,"intersection":intersection,"changed":changed,"unchanged":files.len()-changed,
        "only_in_before":missing,"only_in_after":extra,"files":files})
        )
    }
    if files.is_empty() {
        return Err("no common PNG scenes".into());
    }
    if !passed {
        return Err(format!(
            "{changed} scene(s) changed, {} missing, {} extra",
            missing.len(),
            extra.len()
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(path: &Path, width: u32, value: u8) {
        let mut enc = png::Encoder::new(File::create(path).unwrap(), width, 1);
        enc.set_color(ColorType::Rgb);
        enc.write_header()
            .unwrap()
            .write_image_data(&vec![value; width as usize * 3])
            .unwrap();
    }

    #[test]
    fn requires_exact_scene_set_dimensions_and_pixels() {
        let baseline = tempfile::tempdir().unwrap();
        let current = tempfile::tempdir().unwrap();
        let (a, b) = (baseline.path(), current.path());
        assert!(compare(a, b).is_err());
        render(&a.join("main.png"), 1, 20);
        let image = b.join("main.png");
        render(&image, 1, 20);
        compare(a, b).unwrap();
        render(&image, 1, 21);
        assert!(compare(a, b).is_err());
        render(&image, 2, 20);
        assert!(compare(a, b).is_err());
        render(&image, 1, 20);
        render(&b.join("extra.png"), 1, 1);
        assert!(compare(a, b).is_err());
        assert!(compare(b, a).is_err());
    }
}
