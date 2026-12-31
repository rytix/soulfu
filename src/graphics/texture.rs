// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Loads the pictures of the datafile (.RGB) as textures.
//!
//! What a picture is for depends on how its name starts:
//!
//! | Name               | Use                                                                        |
//! |--------------------|----------------------------------------------------------------------------|
//! | `+`, `HITE`        | Isn't a texture                                                            |
//! | `-`                | What has the color of the first texel is transparent                       |
//! | `=`                | The same, and the edges beside it are blurred                              |
//! | `SHAD`, `MPSHAD`   | A shadow: black, and the darker it is the less transparent                 |
//! | `LITE`, `MPLITE`   | A light: the brighter it is the less transparent                           |
//! | `MP`, `-MP`, `=MP` | Has mipmaps, which are smaller pictures for when it's far away             |
//! | `SKYBOX`           | A side of the sky                                                          |

use crate::prelude::*;

// The first two bytes of a .RGB file.  The number of its texture comes next.
const TEXTURE_NO_ALPHA: u16 = 0;
const TEXTURE_ALPHA: u16 = 1;
const TEXTURE_SUPER_ALPHA: u16 = 2;
/// Has been loaded onto the card
const TEXTURE_ON_CARD: u8 = 4;

/// Painted signs, localized at draw time. Originals keep their native SDF name,
/// material assignment, UVs and GPU texture identity for all other languages.
/// Map textures retain their MP prefix to preserve native mipmap policy.
pub(crate) const PORTUGUESE_SIGNAGE: [(&str, &str); 9] = [
    ("MPKCSIGN", "MPPTKSG"),
    ("KCPETS", "PTPETS"),
    ("MPFSIGN", "MPPTFSG"),
    ("MPZGSIG", "MPPTGSG"),
    ("MPZDSIG", "MPPTDSG"),
    ("MPZMSIG", "MPPTMSG"),
    ("MPZTSIG", "MPPTTSG"),
    ("MPZWSIG", "MPPTWSG"),
    ("TWSIGN", "PTTWALL"),
];

/// How different a transparent color may be from the one of the first texel
const ALPHA_TOLERANCE: u16 = 64;
/// How much a transparent texel fades those beside it
const ALPHA_BLUR: u8 = 75;

#[derive(Clone, Copy, PartialEq)]
enum Transparency {
    ColorKey,
    BlurredColorKey,
    Shadow,
    Light,
}

impl Transparency {
    fn of(name: &[u8]) -> Option<Self> {
        let name_without_mp = name.strip_prefix(b"MP").unwrap_or(name);
        if name.starts_with(b"-") {
            Some(Transparency::ColorKey)
        } else if name.starts_with(b"=") {
            Some(Transparency::BlurredColorKey)
        } else if name_without_mp.starts_with(b"SHAD") {
            Some(Transparency::Shadow)
        } else if name_without_mp.starts_with(b"LITE") {
            Some(Transparency::Light)
        } else {
            None
        }
    }
}

/// Red, green, blue and alpha.
type Texel = [u8; 4];

/// A picture on its way to the card.
struct Picture {
    width: usize,
    height: usize,
    /// 3 (RGB) or 4 (RGBA) bytes for each texel
    channels: usize,
    /// It keeps its size when the picture shrinks.
    bytes: Vec<u8>,
}

impl Picture {
    fn new(width: usize, height: usize, colors: &[u8], transparency: Option<Transparency>) -> Self {
        let Some(transparency) = transparency else {
            return Picture { width, height, channels: 3, bytes: colors.to_vec() };
        };
        let (colors, _) = colors.as_chunks::<3>();
        let mut texels: Vec<Texel> = colors.iter().map(|[red, green, blue]| [*red, *green, *blue, 255]).collect();
        match transparency {
            Transparency::ColorKey => cut_out(&mut texels, width, false),
            Transparency::BlurredColorKey => {
                cut_out(&mut texels, width, true);
                bleed_edges(&mut texels, width);
            }
            Transparency::Shadow => texels.iter_mut().for_each(|texel| *texel = shadow(*texel)),
            Transparency::Light => texels.iter_mut().for_each(|texel| *texel = light(*texel)),
        }
        Picture { width, height, channels: 4, bytes: texels.into_flattened() }
    }

    /// Gives it to the current texture.  Level 0 is the whole picture, and the other ones are mipmaps.
    fn upload(&self, level: i32) {
        let bytes = &self.bytes[..self.width * self.height * self.channels];
        gl::tex_image(level, self.channels as u32, self.width as i32, self.height as i32, bytes);
    }

    /// Makes it half as big.  Each texel becomes the average of 4.
    fn shrink(&mut self) {
        let (old_width, old_height) = (self.width, self.height);
        self.width = (old_width / 2).max(1);
        self.height = (old_height / 2).max(1);
        // One that's only 1 texel wide or high has 2 of these 4, and each of them counts twice
        let right = if old_width > 1 { 1 } else { 0 };
        let below = if old_height > 1 { old_width } else { 0 };
        for y in 0..self.height {
            for x in 0..self.width {
                let from = y * 2 * old_width + x * 2;
                let to = y * self.width + x;
                for channel in 0..self.channels {
                    let quarter = |texel: usize| self.bytes[texel * self.channels + channel] >> 2;
                    self.bytes[to * self.channels + channel] =
                        quarter(from) + quarter(from + right) + quarter(from + below) + quarter(from + below + right);
                }
            }
        }
    }
}

/// The texel beside another one, if there is one.
fn beside(texels: &[Texel], width: usize, texel: usize, [x, y]: [i32; 2]) -> Option<usize> {
    let x = (texel % width) as i32 + x;
    let y = (texel / width) as i32 + y;
    let height = texels.len() / width;
    ((0..width as i32).contains(&x) && (0..height as i32).contains(&y)).then(|| y as usize * width + x as usize)
}

/// Makes everything transparent that's like the first texel.
fn cut_out(texels: &mut [Texel], width: usize, has_blur: bool) {
    let key = texels[0];
    for i in 0..texels.len() {
        let difference: u16 = (0..3).map(|channel| texels[i][channel].abs_diff(key[channel]) as u16).sum();
        if difference < ALPHA_TOLERANCE {
            texels[i] = [0; 4];
            if has_blur {
                for [x, y] in [[-1, -1], [0, -1], [1, -1], [-1, 0], [1, 0], [-1, 1], [0, 1], [1, 1]] {
                    let blur = if x != 0 && y != 0 { ALPHA_BLUR / 2 } else { ALPHA_BLUR };
                    if let Some(neighbor) = beside(texels, width, i, [x, y]) {
                        let [.., alpha] = &mut texels[neighbor];
                        if *alpha > blur {
                            *alpha -= blur;
                        }
                    }
                }
            }
        }
    }
}

/// Gives the transparent texels the color of a brighter one beside them, so that there's no black line
/// around the picture when the card mixes them.
fn bleed_edges(texels: &mut [Texel], width: usize) {
    for i in 0..texels.len() {
        if texels[i][3] == 0 {
            for offset in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
                if let Some(neighbor) = beside(texels, width, i, offset) {
                    let [red, green, blue, _] = texels[neighbor];
                    if red > texels[i][0] && green > texels[i][1] && blue > texels[i][2] {
                        texels[i] = [red, green, blue, 0];
                    }
                }
            }
        }
    }
}

fn shadow([red, green, blue, _]: Texel) -> Texel {
    let brightness = (red as u16 + green as u16 + blue as u16) / 3;
    [0, 0, 0, 250_u16.saturating_sub(brightness) as u8]
}

/// The color is as bright as it can be, and alpha says how bright it was.
fn light([red, green, blue, _]: Texel) -> Texel {
    let alpha = red.max(green).max(blue);
    if alpha == 0 {
        return [0; 4];
    }
    let [red, green, blue] = [red, green, blue].map(|i| (i as u16 * 255 / alpha as u16) as u8);
    [red, green, blue, alpha]
}

impl Game {
    /// Decode and upload the startup atlas early. The Portuguese label also needs
    /// the existing ASCII font before normal texture preparation.
    pub fn prepare_startup_atlas(&mut self) {
        self.prepare_boot_texture("=KUBOOT");
        if self.engine.user_language == 6 {
            self.prepare_boot_texture("=ASCII");
        }
    }

    fn prepare_boot_texture(&mut self, name: &str) {
        let index = self.sdf_find_filetype(name, SDF_FILE_IS_PCX);
        if index == NULL {
            return;
        }
        let stack = self.mem.enter();
        let filename = self.mem.alloca(9);
        self.mem.set_str(filename, name);
        if self.sdf_find_filetype(name, SDF_FILE_IS_RGB) != NULL || self.decode_pcx(index, filename) {
            let rgb = self.sdf_find_filetype(name, SDF_FILE_IS_RGB);
            if rgb != NULL && self.mem[self.sdf_index_get_data(rgb) + 1] & TEXTURE_ON_CARD == 0 {
                self.display_load_texture(rgb);
            }
        }
        self.mem.leave(stack);
    }

    /// Only the initial upload may reuse the already uploaded bootstrap image.
    /// Hot reload and graphics reinitialization use display_load_all_textures unchanged.
    pub fn display_load_startup_textures(&mut self) {
        self.display.signage_textures_pt = [[0; 2]; 9];
        let bootstrap = self.sdf_find_filetype("=KUBOOT", SDF_FILE_IS_RGB);
        let already_uploaded =
            bootstrap != NULL && self.mem[self.sdf_index_get_data(bootstrap) + 1] & TEXTURE_ON_CARD != 0;
        let ascii = self.sdf_find_filetype("=ASCII", SDF_FILE_IS_RGB);
        let ascii_uploaded = self.engine.user_language == 6
            && ascii != NULL && self.mem[self.sdf_index_get_data(ascii) + 1] & TEXTURE_ON_CARD != 0;
        let mut last_draw = std::time::Instant::now();
        for i in 0..self.datafile.sdf_num_files as u32 {
            let index = self.datafile.sdf_index + i * 16;
            if !(index == bootstrap && already_uploaded || index == ascii && ascii_uploaded) {
                self.display_load_texture(index);
            }
            if playtest::active() {
                // Preserve the existing recorded startup callback cadence.
                if i & 63 == 63 && last_draw.elapsed().as_millis() >= 33 {
                    self.display_loadin(0.9);
                    last_draw = std::time::Instant::now();
                }
            } else {
                self.startup_refresh();
            }
        }
        self.setup_shadow();
    }

    /// This function loads all of the textures in the datafile onto the graphics card.
    pub fn display_load_all_textures(&mut self) {
        self.render.avatar_palettes.clear();
        self.display.signage_textures_pt = [[0; 2]; 9];
        log!("INFO:   Trying to load all textures into graphics memory...");
        for i in 0..self.datafile.sdf_num_files as u32 {
            self.display_load_texture(self.datafile.sdf_index + i * 16);
        }
        self.setup_shadow();
    }

    /// Loads a file of the datafile as a texture, if it's one.
    fn display_load_texture(&mut self, index: Ptr) {
        let name: Vec<u8> = self.mem.slice(index + 8, 8).iter().copied().take_while(|i| *i != 0).collect();
        if self.mem[index + 4] != SDF_FILE_IS_RGB || name.starts_with(b"+") || name.starts_with(b"HITE") {
            return;
        }
        let data = self.sdf_index_get_data(index);
        let size = [6, 8].map(|i| self.sdf_read_unsigned_short(data + i));
        let [width, height] = size.map(|i| i as usize);
        if !size.iter().all(|i| matches!(i, 8 | 16 | 32 | 64 | 128 | 256 | 512)) {
            log!("ERROR:  Texture size was bad (8, 16, 32, 64, 128, 256, 512)...  {}x{}", width, height);
            return;
        }
        let transparency = Transparency::of(&name);
        let colors = self.mem.slice(data + 10, (width * height * 3) as u32);
        let mut picture = Picture::new(width, height, colors, transparency);

        let texture = self.display_new_texture(data, transparency);
        let is_rough = self.display.fast_and_ugly_active != 0;
        let is_mipmap_name = [&b"MP"[..], b"-MP", b"=MP"].iter().any(|start| name.starts_with(start));
        let has_mipmaps = is_mipmap_name && self.display.mip_map_active != 0 && !is_rough;
        if !self.skybox_texture(&name, texture) {
            let (near, far) = match (is_rough, has_mipmaps) {
                (true, _) => (gl::NEAREST, gl::NEAREST),
                (false, true) => (gl::LINEAR, gl::LINEAR_MIPMAP_LINEAR),
                (false, false) => (gl::LINEAR, gl::LINEAR),
            };
            gl::tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, near as i32);
            gl::tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, far as i32);
        }

        picture.upload(0);
        if has_mipmaps {
            let mut level = 0;
            while picture.width > 1 || picture.height > 1 {
                level += 1;
                picture.shrink();
                picture.upload(level);
            }
        }
        self.display_remember_texture(&name, data, texture);
    }

    /// Makes an empty texture for a .RGB file, and writes its number there.
    fn display_new_texture(&mut self, data: Ptr, transparency: Option<Transparency>) -> u32 {
        self.display_unload_texture(data);
        let flags = match transparency {
            Some(Transparency::ColorKey) => TEXTURE_ALPHA,
            Some(Transparency::BlurredColorKey) => TEXTURE_SUPER_ALPHA,
            _ => TEXTURE_NO_ALPHA,
        };
        self.sdf_write_unsigned_short(data, flags);
        self.mem[data + 1] |= TEXTURE_ON_CARD;
        let texture = gl::gen_texture();
        self.mem.set_u32(data + 2, texture);
        gl::bind_texture(gl::TEXTURE_2D, texture);
        texture
    }

    fn display_unload_texture(&self, data: Ptr) {
        if self.mem[data + 1] & TEXTURE_ON_CARD != 0 {
            gl::delete_texture(self.mem.u32(data + 2));
        }
    }

    /// Only a translated, loaded pair can replace an original texture.
    /// Zero IDs and non-Portuguese languages always preserve the stored ID.
    pub(crate) fn localized_signage_texture(&self, texture: u32) -> u32 {
        if texture == 0 || self.engine.user_language != 6 {
            return texture;
        }
        self.display.signage_textures_pt.iter()
            .find(|pair| pair[0] == texture && pair[1] != 0)
            .map_or(texture, |pair| pair[1])
    }

    /// Remembers the textures that the game itself uses, for windows and stuff...
    fn display_remember_texture(&mut self, name: &[u8], data: Ptr, texture: u32) {
        if name == b"=ASCII" {
            let file = self.sdf_find_index_by_data(data);
            self.display.texture_ascii_ptr = if file != 65535 { file as u32 + 1 } else { 0 };
        }
        let display = &mut self.display;
        for (slot, (original, translated)) in PORTUGUESE_SIGNAGE.iter().enumerate() {
            if name == original.as_bytes() {
                display.signage_textures_pt[slot][0] = texture;
            } else if name == translated.as_bytes() {
                display.signage_textures_pt[slot][1] = texture;
            }
        }
        let remembered = match name {
            b"=ASCII" => &mut display.texture_ascii,
            b"=BOOKFNT" => &mut display.texture_bookfnt,
            b"=BKPTFNT" => &mut display.texture_bookfnt_pt,
            b"=PAPER0" => &mut display.texture_paper[0],
            b"=PAPER1" => &mut display.texture_paper[1],
            b"WINALT" => &mut display.texture_winalt,
            b"=WINSIDE" => &mut display.texture_winside,
            b"=WINCORN" => &mut display.texture_wincorn,
            b"=WINTRIM" => &mut display.texture_wintrim,
            b"WINMINI" => &mut display.texture_winmini,
            b"WINMINY" => &mut display.texture_winminy,
            b"=WINSLID" => &mut display.texture_winslid,
            b"WININPUT" => &mut display.texture_wininput,
            b"DWHITE" => &mut display.texture_petrify,
            b"=ARMOR" => &mut display.texture_armor,
            b"=ARMORST" => &mut display.texture_armorst,
            b"=AMSTAIR" => &mut display.texture_automap_stair,
            b"=AMTOWN" => &mut display.texture_automap_town,
            b"=AMBOSS" => &mut display.texture_automap_boss,
            b"=AMVIRTU" => &mut display.texture_automap_virtue,
            _ => return,
        };
        *remembered = texture;
    }

    /// This function removes all texture data from the video card
    pub fn display_unload_all_textures(&self) {
        log!("INFO:   Removing all textures from the graphics card...");
        for i in 0..self.datafile.sdf_num_files {
            let index = self.datafile.sdf_index + ((i as u32) << 4);

            let filetype = self.mem[index + 4];
            if filetype & 15 == SDF_FILE_IS_RGB {
                let data = self.sdf_index_get_data(index);
                self.display_unload_texture(data);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colors of a picture with one color at its start and another one at its end, at every size.
    fn sizes(width: usize, height: usize, channels: usize) -> Vec<(usize, usize, Vec<u8>)> {
        let is_start = |i: usize| if width > height { i % width < width / 2 } else { i / width < height / 2 };
        let bytes = (0..width * height).flat_map(|i| vec![if is_start(i) { 200 } else { 40 }; channels]).collect();
        let mut picture = Picture { width, height, channels, bytes };
        let mut sizes = vec![];
        while picture.width > 1 || picture.height > 1 {
            picture.shrink();
            let used = picture.width * picture.height * channels;
            sizes.push((picture.width, picture.height, picture.bytes[..used].to_vec()));
        }
        sizes
    }

    #[test]
    fn mipmaps_have_the_colors_of_the_picture() {
        for channels in [3, 4] {
            for (width, height) in [(16, 16), (8, 64), (64, 8), (8, 16), (512, 8)] {
                let sizes = sizes(width, height, channels);
                assert_eq!(sizes.len(), width.max(height).ilog2() as usize);
                for (w, h, bytes) in sizes {
                    let texels: Vec<u8> = bytes.chunks(channels).map(|texel| texel[0]).collect();
                    let expected: Vec<u8> = match (w, h) {
                        (1, 1) => vec![120],
                        _ if width > height => (0..w * h).map(|i| if i % w < w / 2 { 200 } else { 40 }).collect(),
                        _ => (0..w * h).map(|i| if i / w < h / 2 { 200 } else { 40 }).collect(),
                    };
                    assert_eq!(texels, expected, "{width}x{height} at {w}x{h}, {channels} channels");
                    assert!(bytes.chunks(channels).all(|texel| texel.iter().all(|i| *i == texel[0])));
                }
            }
        }
    }
}
