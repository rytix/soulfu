// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Writes down which drawing functions were called.

use super::{hash, with, HASH};
use crate::graphics::{gl, gpu::Gpu};
use std::fs::File;
use std::io::{BufWriter, Write};

/// A number that was given to a drawing function, the way it goes into the summary.
#[derive(Clone, Copy)]
pub struct Arg(u32);

macro_rules! args {
    ($($ty:ty: $value:ident => $bits:expr;)*) => {
        $(impl From<$ty> for Arg {
            fn from($value: $ty) -> Arg {
                Arg($bits)
            }
        })*
    };
}

args! {
    i32: value => value as u32;
    u32: value => value;
    u8: value => value as u32;
    bool: value => value as u32;
    // Adding 0 turns -0 into 0
    f32: value => (value + 0.0).to_bits();
    f64: value => (value as f32 + 0.0).to_bits();
}

/// Writes down a call.
pub fn call(name: &str, args: &[Arg]) {
    with(|playtest| {
        playtest.calls += 1;
        playtest.drawing = hash(playtest.drawing, name.as_bytes());
        for arg in args {
            playtest.drawing = hash(playtest.drawing, &arg.0.to_le_bytes());
        }
    });
}

pub fn tex_image(level: i32, channels: u32, w: i32, h: i32, pixels: &[u8]) {
    let used = w.max(0) as usize * h.max(0) as usize * channels as usize;
    let picture = hash(with(|playtest| playtest.drawing), &pixels[..used]);
    let picture = (picture ^ (picture >> 32)) as u32;
    call("glTexImage2D", &[level.into(), w.into(), h.into(), channels.into(), picture.into()]);
}

/// Draws the same picture with the graphics card, if `SOULFU_GPU_COMPARE` is set.
fn gpu_picture() -> std::io::Result<Option<Vec<u32>>> {
    if std::env::var_os("SOULFU_GPU_COMPARE").is_none() {
        return Ok(None);
    }
    // Not the same one each time, because nobody would close it before the end of the program
    let mut card = Gpu::without_window().map_err(std::io::Error::other)?;
    Ok(gl::frame(|frame| card.picture(frame)))
}

/// Saves the picture as a .bmp file, and gives its hash.
pub fn save_picture(path: &str) -> std::io::Result<u64> {
    let card = gpu_picture()?;
    let (w, _) = gl::size();
    let mut picture = vec![];
    gl::show(|_, colors| {
        picture.extend_from_slice(colors);
        std::io::Result::Ok(())
    })?;
    write_bmp(path, w, &picture)?;
    if let Some(card) = card {
        write_bmp(&path.replace(".bmp", ".gpu.bmp"), w, &card)?;
        let [average, percent] = difference(&picture, &card);
        crate::log!("INFO:   {path}: the card is off by {average:.4} of 255, and {percent:.3}% of the pixels by a lot");
    }
    Ok(picture.iter().fold(HASH, |sum, color| hash(sum, &color.to_le_bytes()[..3])))
}

/// Writes a picture with red in the lowest byte of each color.
pub fn write_bmp(path: &str, w: usize, picture: &[u32]) -> std::io::Result<()> {
    let h = picture.len() / w.max(1);
    let mut file = BufWriter::new(File::create(path)?);
    let size = (w * h * 4) as u32;
    file.write_all(b"BM")?;
    // A negative height means that the first row is at the top
    for number in [54 + size, 0, 54, 40, w as u32, (h as i32).wrapping_neg() as u32, 32 << 16 | 1, 0, size, 0, 0, 0, 0]
    {
        file.write_all(&number.to_le_bytes())?;
    }
    for color in picture {
        let [r, g, b, a] = color.to_le_bytes();
        file.write_all(&[b, g, r, a])?;
    }
    file.flush()
}

/// How different two pictures are: the average for red, green and blue, from 0 to 255, and how many
/// percent of the pixels anybody would notice.
pub fn difference(a: &[u32], b: &[u32]) -> [f64; 2] {
    let (mut sum, mut different) = (0, 0);
    for (a, b) in a.iter().zip(b) {
        let (a, b) = (a.to_le_bytes(), b.to_le_bytes());
        let parts: [u8; 3] = std::array::from_fn(|i| a[i].abs_diff(b[i]));
        sum += parts.iter().map(|part| *part as u64).sum::<u64>();
        different += parts.iter().any(|part| *part > 16) as usize;
    }
    let pixels = a.len().max(1) as f64;
    [sum as f64 / (pixels * 3.0), different as f64 * 100.0 / pixels]
}
