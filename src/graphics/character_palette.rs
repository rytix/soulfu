// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Render-only appearance palette. The original atlas and the two saved appearance bytes never change.
use super::character_appearance_data::{BASE, BROOCH, CLOTH, DEFAULTS, EYES, HAIR, MASKS, PRESETS, RULES};
use crate::base::mem::{Mem, Ptr, NULL};
use crate::graphics::gl;

const MARKER: u32 = 0x5200_0000;
const SIZE: usize = 256;
const TILE: usize = 64;
const BYTES: usize = SIZE * SIZE * 3;
// Four local players can display their distinct palettes without evicting each other's pieces.
const MAX_CACHED: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Appearance {
    class: usize,
    preset: usize,
    part: usize,
    colors: [usize; 3],
}

fn decode(key: u32) -> Option<Appearance> {
    if key & 0xff00_8000 != MARKER {
        return None;
    }
    let a = Appearance {
        class: ((key >> 20) & 15) as usize,
        preset: ((key >> 16) & 15) as usize,
        part: ((key >> 12) & 7) as usize,
        colors: [((key >> 8) & 15) as usize, ((key >> 4) & 15) as usize, (key & 15) as usize],
    };
    (a.class < DEFAULTS.len()).then_some(a)
}

impl Appearance {
    fn normal(mut self) -> Self {
        let (skin, _, canonical) = PRESETS[self.class][self.preset];
        self.preset = canonical as usize;
        self.colors[0] = RULES[skin as usize][self.colors[0]];
        let mask = MASKS[self.class][self.part];
        // Do not create a second texture when an unrelated slider changes.
        if !mask.iter().any(|c| matches!(c, 2 | 3)) {
            self.colors[0] = DEFAULTS[self.class][0];
        }
        if !mask.contains(&4) {
            self.colors[1] = DEFAULTS[self.class][1];
        }
        if !mask.contains(&5) {
            self.colors[2] = DEFAULTS[self.class][2];
        }
        self
    }

    fn needs_brooch(self) -> bool {
        self.part == 4 && BROOCH[self.class] && self.colors[1] != DEFAULTS[self.class][1]
    }

    fn changed(self) -> bool {
        let mask = MASKS[self.class][self.part];
        self.needs_brooch()
            || mask.iter().any(|c| match c {
                1 => self.preset >= 8,
                2 | 3 => self.preset != 0 || self.colors[0] != DEFAULTS[self.class][0],
                4 => self.colors[1] != DEFAULTS[self.class][1],
                5 => self.colors[2] != DEFAULTS[self.class][2],
                _ => false,
            })
    }
}

fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
fn luminance([r, g, b]: [u8; 3]) -> f32 {
    0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)
}
fn byte(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

fn at(tile: usize, x: usize, y: usize) -> usize {
    ((tile / 4 * TILE + y) * SIZE + tile % 4 * TILE + x) * 3
}
fn get(pixels: &[u8], index: usize) -> [u8; 3] {
    [pixels[index], pixels[index + 1], pixels[index + 2]]
}

/// Each module has its own verified integer mask. The LK bank is used only for its sample cells,
/// including skin shades, three original hair textures, and beard texture. Fixed cells are untouched.
fn recolor(source: &[u8], bank: &[u8], a: Appearance) -> Vec<u8> {
    let mut output = source.to_vec();
    let a = a.normal();
    let (_, hair_type, _) = PRESETS[a.class][a.preset];
    let mask = MASKS[a.class][a.part];
    let defaults = DEFAULTS[a.class];
    for tile in 0..16 {
        if mask[tile] == 0 {
            continue;
        }
        for y in 0..TILE {
            for x in 0..TILE {
                let dst = at(tile, x, y);
                let mut pixel = get(source, dst);
                match mask[tile] {
                    1 => {
                        if a.preset >= 8 {
                            let n = [0, 1, 8].iter().position(|&k| k == tile).expect("verified skin cell");
                            pixel = get(bank, at(9 + n, x, y));
                        }
                    }
                    category @ (2 | 3 | 4 | 5) => {
                        let hair = matches!(category, 2 | 3);
                        let field = if hair {
                            0
                        } else if category == 4 {
                            1
                        } else {
                            2
                        };
                        if hair && a.preset != 0 {
                            let n = [2, 4, 5].iter().position(|&k| k == tile).expect("verified hair cell");
                            pixel = get(bank, at(usize::from(hair_type) * 3 + n, x, y));
                            if category == 3 {
                                let beard = get(bank, at(12 + n, x, y));
                                pixel = std::array::from_fn(|i| {
                                    byte(f32::from(pixel[i]) * 0.65 + f32::from(beard[i]) * 0.35)
                                });
                            }
                        }
                        if a.colors[field] != defaults[field] {
                            let target = rgb(if hair { HAIR[a.colors[field]] } else { CLOTH[a.colors[field]] });
                            let base = luminance(rgb(BASE[a.class][if hair { 2 } else { tile }])).max(1.0);
                            let shade = (luminance(pixel) / base).min(1.36);
                            pixel = std::array::from_fn(|i| {
                                byte(f32::from(target[i]) * shade * 0.893 + f32::from(pixel[i]) * 0.107)
                            });
                        }
                    }
                    _ => unreachable!("verified mask channel"),
                }
                output[dst..dst + 3].copy_from_slice(&pixel);
            }
        }
    }
    if a.needs_brooch() {
        // The UV-only chest derivative points only the 20 gemstone faces to this cell.
        for y in 0..TILE {
            for x in 0..TILE {
                let src = at(6, x, y);
                let dst = at(11, x, y);
                output[dst..dst + 3].copy_from_slice(&source[src..src + 3]);
            }
        }
    }
    output
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CacheKey {
    source: Ptr,
    original: u32,
    bank: Ptr,
    bank_texture: u32,
    appearance: Appearance,
}

#[derive(Default)]
pub struct AvatarPaletteCache {
    entries: Vec<(CacheKey, u32)>,
}

fn atlas_is_valid(mem: &Mem, source: Ptr) -> bool {
    source != NULL && mem.u16(source + 6).swap_bytes() == SIZE as u16 && mem.u16(source + 8).swap_bytes() == SIZE as u16
}

impl AvatarPaletteCache {
    pub fn texture(&mut self, mem: &Mem, source: Ptr, bank: Ptr, key: u32) -> Option<u32> {
        let appearance = decode(key)?.normal();
        if !atlas_is_valid(mem, source) {
            return None;
        }
        let original = mem.u32(source + 2);
        if !appearance.changed() || !atlas_is_valid(mem, bank) {
            return Some(original);
        }
        let lookup = CacheKey { source, original, bank, bank_texture: mem.u32(bank + 2), appearance };
        if let Some(i) = self.entries.iter().position(|(k, _)| *k == lookup) {
            let entry = self.entries.remove(i);
            self.entries.push(entry);
            return Some(entry.1);
        }
        let pixels = recolor(mem.slice(source + 10, BYTES as u32), mem.slice(bank + 10, BYTES as u32), appearance);
        if self.entries.len() == MAX_CACHED {
            gl::delete_texture(self.entries.remove(0).1);
        }
        let texture = gl::gen_texture();
        gl::bind_texture(gl::TEXTURE_2D, texture);
        gl::tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as i32);
        gl::tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as i32);
        gl::tex_image(0, 3, SIZE as i32, SIZE as i32, &pixels);
        self.entries.push((lookup, texture));
        Some(texture)
    }

    pub fn clear(&mut self) {
        for (_, texture) in self.entries.drain(..) {
            gl::delete_texture(texture);
        }
    }
}

impl crate::game::Game {
    /// Keep the native blink timer while selecting the three closed versions of this exact eye shape.
    pub(crate) fn avatar_eye_model(&self, original: Ptr, appearance: u32, eye_frame: u16) -> Option<Ptr> {
        let a = decode(appearance)?;
        if a.part != 1 {
            return None;
        }
        let phase = self.render.eye_frame_quad[(eye_frame & 31) as usize];
        if phase == 0 {
            return Some(original);
        }
        let name = format!("{}{}", EYES[a.class][a.preset], phase.min(3));
        let index = self.sdf_find_filetype(name.as_str(), crate::prelude::SDF_FILE_IS_RDY);
        Some(if index == NULL { original } else { self.sdf_index_get_data(index) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn a(class: usize, preset: usize, part: usize, colors: [usize; 3]) -> Appearance {
        Appearance { class, preset, part, colors }
    }
    fn cell_image() -> Vec<u8> {
        (0..SIZE * SIZE)
            .flat_map(|i| {
                let k = (i % SIZE / TILE + 4 * (i / SIZE / TILE)) as u8;
                [k * 10 + 5, k * 8 + 30, k * 3 + 50]
            })
            .collect()
    }

    #[test]
    fn preset_zero_defaults_leave_all_approved_pixels_exact() {
        let source = cell_image();
        for class in 0..9 {
            for part in 0..8 {
                let look = a(class, 0, part, DEFAULTS[class]).normal();
                assert!(!look.changed());
                assert_eq!(recolor(&source, &source, look), source);
            }
        }
    }

    #[test]
    fn masks_preserve_every_fixed_cell_and_eyes_for_all_original_presets() {
        let source = cell_image();
        let bank: Vec<_> = source.iter().map(|v| 255 - v).collect();
        for class in 0..9 {
            for preset in 0..16 {
                for part in 0..8 {
                    let look = a(class, preset, part, [13, 7, 12]).normal();
                    let result = recolor(&source, &bank, look);
                    for tile in 0..16 {
                        if MASKS[class][part][tile] == 0 && !(look.needs_brooch() && tile == 11) {
                            for y in 0..TILE {
                                let start = at(tile, 0, y);
                                assert_eq!(result[start..start + TILE * 3], source[start..start + TILE * 3]);
                            }
                        }
                    }
                    if part == 1 {
                        assert_eq!(result, source);
                    }
                }
            }
        }
    }

    #[test]
    fn skin_bank_beard_and_tunic_are_independent_and_brooch_is_original() {
        let source = cell_image();
        let bank: Vec<_> = source.iter().map(|v| 255 - v).collect();
        let wizard = 1;
        let choices = DEFAULTS[wizard];
        let head = recolor(&source, &bank, a(wizard, 8, 0, choices));
        assert_eq!(get(&head, at(0, 3, 2)), get(&bank, at(9, 3, 2)));
        assert_eq!(get(&head, at(3, 3, 2)), get(&source, at(3, 3, 2)));
        let chest = recolor(&source, &bank, a(wizard, 8, 4, [15, 7, 1]));
        assert_eq!(get(&chest, at(11, 3, 2)), get(&source, at(6, 3, 2)));
        assert_ne!(get(&chest, at(6, 3, 2)), get(&source, at(6, 3, 2)));
        let hair = recolor(&source, &bank, a(wizard, 1, 0, choices));
        let beard = recolor(&source, &bank, a(wizard, 1, 2, choices));
        assert_ne!(get(&hair, at(2, 3, 2)), get(&beard, at(2, 3, 2)));
        assert_eq!(decode(0xffffff), None);
    }
}
