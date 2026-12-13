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
    if names.is_empty() {
        return Err(format!("no PNG scenes in {}", dir.display()).into());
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

pub fn compare(baseline: &Path, current: &Path) -> Result<()> {
    let expected = scenes(baseline)?;
    let actual = scenes(current)?;
    if expected != actual {
        return Err(format!(
            "scene sets differ, missing {:?}, extra {:?}",
            expected.difference(&actual),
            actual.difference(&expected)
        )
        .into());
    }
    let mut differences = 0;
    for name in expected {
        let a = read(&baseline.join(&name))?;
        let b = read(&current.join(&name))?;
        if a.size != b.size {
            println!("{name:?} size {:?} -> {:?}", a.size, b.size);
            differences += 1;
            continue;
        }
        let changed = a
            .pixels
            .iter()
            .zip(&b.pixels)
            .filter(|(a, b)| a != b)
            .count();
        println!("{name:?} {changed} of {} pixels changed", a.pixels.len());
        differences += usize::from(changed > 0);
    }
    if differences != 0 {
        return Err(format!("{differences} scene(s) changed").into());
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
