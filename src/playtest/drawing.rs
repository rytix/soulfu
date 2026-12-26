// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Writes down which drawing functions were called.

use super::{hash, with, HASH};
use crate::graphics::gl;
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

#[cfg(feature = "gpu-renderer")]
fn gpu_comparison() -> std::io::Result<Option<Vec<u8>>> {
    if std::env::var_os("SOULFU_GPU_COMPARE").is_none() {
        return Ok(None);
    }
    use crate::graphics::raster::gpu_glium::GpuWorker;
    use std::cell::RefCell;
    thread_local! { static WORKER: RefCell<Option<GpuWorker>> = const { RefCell::new(None) }; }
    WORKER.with_borrow_mut(|worker| {
        if worker.is_none() {
            *worker = Some(GpuWorker::new().map_err(std::io::Error::other)?);
        }
        let worker = worker.as_mut().expect("GPU comparison initialized");
        let frame = gl::gpu_frame().ok_or_else(|| std::io::Error::other("GPU comparison without canvas"))?;
        worker.submit(frame).map_err(std::io::Error::other)?;
        worker.receive().map(|image| Some(image.pixels)).map_err(std::io::Error::other)
    })
}

/// Saves the picture as a .bmp file, and gives its hash.
pub fn save_picture(path: &str) -> std::io::Result<u64> {
    let (w, h) = gl::size();
    let mut file = BufWriter::new(File::create(path)?);
    let size = (w * h * 4) as u32;
    file.write_all(b"BM")?;
    // A negative height means that the first row is at the top
    for number in [54 + size, 0, 54, 40, w as u32, (h as i32).wrapping_neg() as u32, 32 << 16 | 1, 0, size, 0, 0, 0, 0]
    {
        file.write_all(&number.to_le_bytes())?;
    }
    let mut picture = HASH;
    #[cfg(feature = "gpu-renderer")]
    let gpu = gpu_comparison()?;
    #[cfg(feature = "gpu-renderer")]
    let mut difference = (0u64, 0usize, 0usize);
    gl::show(|_, colors| {
        colors.iter().try_for_each(|color| {
            let [r, g, b, a] = color.to_le_bytes();
            picture = hash(picture, &[r, g, b]);
            #[cfg(feature = "gpu-renderer")]
            if let Some(gpu) = &gpu {
                let offset = difference.2 * 4;
                let errors = [r.abs_diff(gpu[offset]), g.abs_diff(gpu[offset + 1]), b.abs_diff(gpu[offset + 2])];
                difference.0 += errors.iter().map(|&x| u64::from(x)).sum::<u64>();
                difference.1 += usize::from(errors.iter().any(|&x| x > 16));
                difference.2 += 1;
            }
            file.write_all(&[b, g, r, a])
        })
    })?;
    file.flush()?;
    #[cfg(feature = "gpu-renderer")]
    if gpu.is_some() {
        let mae = difference.0 as f64 / (difference.2 * 3) as f64;
        let percent = difference.1 as f64 * 100.0 / difference.2 as f64;
        crate::log!("GPU_COMPARE {path}: MAE {mae:.4}/255, >16 difference {percent:.3}%");
    }
    Ok(picture)
}
