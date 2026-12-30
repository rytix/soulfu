// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Decompresses the archive's JPEG pictures and Ogg Vorbis sounds into the game's own formats.

use crate::prelude::*;
use lewton::inside_ogg::OggStreamReader;
use std::io::Cursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

/// All sounds are played at this rate.
const SAMPLE_RATE: f32 = 22050.0;

impl Game {
    /// Bytes of a file in the archive, given its index entry.
    fn sdf_contents(&self, index: Ptr) -> &[u8] {
        let size = self.sdf_read_unsigned_int(index + 4) & 0x00FFFFFF;
        self.mem.slice(self.sdf_index_get_data(index), size)
    }

    /// This function decompresses a .JPG file into a new .RGB file: 2 byte flags, 4 byte texture
    /// number, 2 byte width, 2 byte height, then 3 bytes per pixel...  HITE*.JPG files are
    /// heightmaps, which only have 1 byte per pixel...
    pub fn decode_jpg(&mut self, index: Ptr, filename: Ptr) -> bool {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut decoder = JpegDecoder::new_with_options(Cursor::new(self.sdf_contents(index)), options);
        let (pixels, info) = match (decoder.decode(), decoder.info()) {
            (Ok(pixels), Some(info)) => (pixels, info),
            _ => {
                log!("ERROR:  Had a problem decompressing JPEG file {}", self.mem.str(filename));
                return false;
            }
        };
        let mut contents = vec![0; 6];
        contents.extend(info.width.to_be_bytes());
        contents.extend(info.height.to_be_bytes());
        if self.mem.cstr(filename).starts_with(b"HITE") {
            contents.extend(pixels.as_chunks::<3>().0.iter().map(|rgb| rgb[0]));
        } else {
            contents.extend(pixels);
        }
        self.sdf_add_decoded(filename, SDF_FILE_IS_RGB, &contents)
    }

    /// This function decompresses an .OGG file into a new .RAW file: 4 byte number of samples,
    /// then 16 bit samples at 22 KHz...
    pub fn decode_ogg(&mut self, index: Ptr, filename: Ptr) -> bool {
        // The optional startup redraw borrows Game, so own the compressed
        // bytes only during real startup. Hot reload and replays are unchanged.
        // These two supplied original scores are 44.1kHz stereo Vorbis.
        // Native RAW is 22.05kHz mono, so scope the stereo downmix to them.
        let final_samples = match self.mem.cstr(filename) {
            b"HKBATTLE" => Some(2_646_000usize),
            b"HKVICTRY" => Some(1_323_000usize),
            _ => None,
        };
        let decoded = if let Some(length) = final_samples {
            if self.startup_animation_live() {
                let file = self.sdf_contents(index).to_vec();
                decode_final_music(&file, length, || self.startup_refresh())
            } else {
                decode_final_music(self.sdf_contents(index), length, || {})
            }
        } else if self.startup_animation_live() {
            let file = self.sdf_contents(index).to_vec();
            decode_samples(&file, || self.startup_refresh()).map_err(|e| e.to_string())
        } else {
            decode_samples(self.sdf_contents(index), || {}).map_err(|e| e.to_string())
        };
        let mut samples = match decoded {
            Ok(samples) => samples,
            Err(e) => {
                log!("ERROR:  Had a problem decompressing OGG file {}...  {e}", self.mem.str(filename));
                return false;
            }
        };
        // The five authored Tower MUS loops repeat at the exact Ogg granule.
        // Lewton can yield a few padding samples after it. Match the effective
        // RAW duration to the approved loop only for these five music files;
        // every legacy sound and every other OGG is decoded exactly as before.
        let loop_samples = match self.mem.cstr(filename) {
            b"WTMAPP" => Some(1_323_000usize),
            b"WTMEXP" | b"WTMCITY" | b"WTMSENT" | b"WTMARCA" => Some(1_984_500usize),
            _ => None,
        };
        if let Some(length) = loop_samples {
            if samples.len().abs_diff(length) > 512 {
                log!("ERROR:  Tower music {} has an unexpected decoded duration", self.mem.str(filename));
                return false;
            }
            // In particular, remove the final encoder/decoder padding before
            // the next note begins; a short final packet is silence-padded.
            samples.resize(length, 0);
        }
        let mut contents = (samples.len() as u32).to_le_bytes().to_vec();
        contents.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
        self.sdf_add_decoded(filename, SDF_FILE_IS_RAW, &contents)
    }
}

fn decode_samples(file: &[u8], mut checkpoint: impl FnMut()) -> Result<Vec<i16>, lewton::VorbisError> {
    let mut reader = OggStreamReader::new(Cursor::new(file))?;
    let channels = reader.ident_hdr.audio_channels as usize;
    let rate = SAMPLE_RATE / reader.ident_hdr.audio_sample_rate as f32;
    let mut samples = vec![];
    while let Some(block) = reader.read_dec_packet_generic::<Vec<Vec<f32>>>()? {
        checkpoint();
        // Resampling works on blocks of at most 4096 values, by repeating or skipping some...
        let length = block[0].len();
        for start in (0..length).step_by(4096 / channels) {
            let count = (length - start).min(4096 / channels) * channels;
            samples.extend((0..(count as f32 * rate) as usize).map(|i| {
                let from = ((i as f32 / rate) as usize).min(count - 1);
                // Float to integer casts saturate, so loud samples are clipped...
                (block[from % channels][start + from / channels] * 32767.0) as i16
            }));
        }
    }
    Ok(samples)
}

/// Downmix and downsample by 2:1 with a two-sample low-pass before
/// decimation. Carry the pending sample across Vorbis packets.
fn decode_final_music(file: &[u8], length: usize, mut checkpoint: impl FnMut()) -> Result<Vec<i16>, String> {
    let mut reader = OggStreamReader::new(Cursor::new(file)).map_err(|e| e.to_string())?;
    if reader.ident_hdr.audio_channels != 2 || reader.ident_hdr.audio_sample_rate != 44100 {
        return Err("Hollow OST format differs from verified 44.1kHz stereo".into());
    }
    let mut samples = Vec::with_capacity(length);
    let mut previous: Option<f32> = None;
    while let Some(block) = reader.read_dec_packet_generic::<Vec<Vec<f32>>>().map_err(|e| e.to_string())? {
        checkpoint();
        for (&left,&right) in block[0].iter().zip(&block[1]) {
            let mono = (left + right) * 0.5;
            if let Some(prior) = previous.take() {
                samples.push(((prior + mono) * 0.5 * 32767.0) as i16);
            } else {
                previous = Some(mono);
            }
        }
    }
    if samples.len().abs_diff(length) > 512 {
        return Err("Hollow OST decoded duration differs from verified granule".into());
    }
    samples.resize(length,0);
    Ok(samples)
}
