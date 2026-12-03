//! The accepted pictures and the new ones, pixel by pixel. A pixel differs when a channel moved more than `NOISE`;
//! a picture differs when more than `SPECKS` of its pixels did. Each difference gets a picture of its own: the new
//! one dimmed, what moved in red.

use anyhow::Result;
use image::{Rgba, RgbaImage};
use std::path::Path;

const NOISE: u8 = 24;
const SPECKS: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Same,
    /// Never accepted.
    New,
    /// How many pixels moved; its diff picture written.
    Changed(usize),
    /// Its size is not the accepted one's.
    Resized,
}

/// `new` against `accepted`, the diff written to `diff` when they differ.
pub fn compare(new: &Path, accepted: &Path, diff: &Path) -> Result<Verdict> {
    if !accepted.exists() {
        return Ok(Verdict::New);
    }
    let (a, b) = (
        image::open(accepted)?.to_rgba8(),
        image::open(new)?.to_rgba8(),
    );
    if a.dimensions() != b.dimensions() {
        return Ok(Verdict::Resized);
    }
    let mut out = RgbaImage::new(b.width(), b.height());
    let mut moved = 0;
    for (x, y, p) in b.enumerate_pixels() {
        let q = a.get_pixel(x, y);
        let far = (0..3).any(|c| p[c].abs_diff(q[c]) > NOISE);
        if far {
            moved += 1;
            out.put_pixel(x, y, Rgba([255, 40, 40, 255]));
        } else {
            let dim = |v: u8| (v as u16 * 2 / 5) as u8;
            out.put_pixel(x, y, Rgba([dim(p[0]), dim(p[1]), dim(p[2]), 255]));
        }
    }
    if moved <= SPECKS {
        return Ok(Verdict::Same);
    }
    if let Some(dir) = diff.parent() {
        std::fs::create_dir_all(dir)?;
    }
    out.save(diff)?;
    Ok(Verdict::Changed(moved))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(path: &Path, f: impl Fn(u32, u32) -> [u8; 4]) {
        RgbaImage::from_fn(40, 30, |x, y| Rgba(f(x, y)))
            .save(path)
            .unwrap();
    }

    #[test]
    fn a_picture_is_the_same_new_changed_or_resized() {
        let dir =
            std::env::temp_dir().join(format!("artoo-gallery-compare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b, d) = (dir.join("a.png"), dir.join("b.png"), dir.join("d.png"));
        save(&a, |_, _| [10, 20, 30, 255]);
        assert_eq!(
            compare(&a, &dir.join("none.png"), &d).unwrap(),
            Verdict::New
        );
        // Within the noise: the same.
        save(&b, |_, _| [20, 30, 40, 255]);
        assert_eq!(compare(&b, &a, &d).unwrap(), Verdict::Same);
        // A block of 10 × 10 moved.
        save(&b, |x, y| {
            if x < 10 && y < 10 {
                [200, 20, 30, 255]
            } else {
                [10, 20, 30, 255]
            }
        });
        assert_eq!(compare(&b, &a, &d).unwrap(), Verdict::Changed(100));
        assert!(d.exists());
        RgbaImage::new(5, 5).save(&b).unwrap();
        assert_eq!(compare(&b, &a, &d).unwrap(), Verdict::Resized);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
