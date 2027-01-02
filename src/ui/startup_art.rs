// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The approved R1 B loading portal, independent of the unchanged A menu.
//! Animation uses actual elapsed time; the bar and percent use actual load progress.

use crate::prelude::*;

const LOGO: [u16; 4] = [4, 3, 504, 174];
const DUSK: [u16; 4] = [4, 353, 504, 86];
const PORTAL: [u16; 4] = [335, 182, 168, 166];
const PORTAL_SIZE: [f32; 2] = [78.0, 77.0];
const PERIOD: f32 = 8.0;
const BAR_WIDTH: f32 = 222.0;
const BAR_Y: f32 = 200.0;

pub(super) fn quad(rect: [f32; 4], uv: [f32; 4]) {
    let [x, y, w, h] = rect;
    let [l, t, r, b] = uv;
    display_start_fan();
    for ([px, py], [u, v]) in [([x, y], [l, t]), ([x + w, y], [r, t]), ([x + w, y + h], [r, b]), ([x, y + h], [l, b])] {
        display_texpos_xy(u, v);
        display_vertex_xy(px, py);
    }
    display_end();
}

pub(super) fn atlas_uv([x, y, w, h]: [u16; 4]) -> [f32; 4] {
    [
        (x as f32 + 0.5) / 512.0,
        (y as f32 + 0.5) / 512.0,
        (x as f32 + w as f32 - 0.5) / 512.0,
        (y as f32 + h as f32 - 0.5) / 512.0,
    ]
}

fn solid(rect: [f32; 4], color: [u8; 3]) {
    display_texture_off();
    gl::color3ub(color[0], color[1], color[2]);
    quad(rect, [0.0; 4]);
}

fn polygon(points: &[[f32; 2]], color: [u8; 4]) {
    display_texture_off();
    gl::color4ub(color[0], color[1], color[2], color[3]);
    display_start_fan();
    for &[x, y] in points {
        display_vertex_xy(x, y);
    }
    display_end();
}

fn diamond([x, y]: [f32; 2], radius: f32, color: [u8; 4]) {
    polygon(&[[x, y - radius], [x + radius, y], [x, y + radius], [x - radius, y]], color);
}

fn disk([x, y]: [f32; 2], radius: f32, color: [u8; 3]) {
    display_texture_off();
    gl::color3ub(color[0], color[1], color[2]);
    display_start_fan();
    display_vertex_xy(x, y);
    for step in 0..=32 {
        let angle = step as f32 * std::f32::consts::TAU / 32.0;
        display_vertex_xy(x + radius * angle.cos(), y + radius * angle.sin());
    }
    display_end();
}

/// Blue night gradient of concept B. Interpolate colors using native vertex shade,
/// not a shader or another decoded texture. Restore the flat drawing state afterwards.
fn sky(screen: f32) {
    let stops = [
        (0.0, [15, 13, 34]),
        (55.0, [24, 22, 53]),
        (115.0, [40, 61, 98]),
        (163.0, [62, 103, 143]),
        (211.0, [24, 23, 49]),
        (300.0, [15, 12, 27]),
    ];
    display_texture_off();
    display_shade_on();
    for pair in stops.windows(2) {
        let [(top, upper), (bottom, lower)] = [pair[0], pair[1]];
        display_start_fan();
        gl::color3ub(upper[0], upper[1], upper[2]);
        display_vertex_xy(0.0, top);
        display_vertex_xy(screen, top);
        gl::color3ub(lower[0], lower[1], lower[2]);
        display_vertex_xy(screen, bottom);
        display_vertex_xy(0.0, bottom);
        display_end();
    }
    display_shade_off();
}

fn fraction(progress: f32) -> f32 {
    if !progress.is_finite() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    }
}

fn percent(progress: f32) -> u8 {
    let p = fraction(progress);
    if p == 1.0 {
        100
    } else {
        ((p * 100.0).floor() as u8).min(99)
    }
}

fn bar_span(screen: f32, progress: f32) -> [f32; 3] {
    let width = BAR_WIDTH.min((screen - 36.0).max(0.0));
    let left = (screen - width) * 0.5;
    [left, left + width * fraction(progress), left + width]
}

fn bar(screen: f32, progress: f32) {
    let [left, end, right] = bar_span(screen, progress);
    let y = BAR_Y;
    // Gold frame and dark center with pointed, runic ends.
    polygon(
        &[
            [left - 12.0, y],
            [left - 4.0, y - 7.7],
            [right + 4.0, y - 7.7],
            [right + 12.0, y],
            [right + 4.0, y + 7.7],
            [left - 4.0, y + 7.7],
        ],
        [235, 194, 106, 255],
    );
    polygon(
        &[
            [left - 9.5, y],
            [left - 3.3, y - 6.2],
            [right + 3.3, y - 6.2],
            [right + 9.5, y],
            [right + 3.3, y + 6.2],
            [left - 3.3, y + 6.2],
        ],
        [20, 16, 36, 255],
    );
    for center in [left - 5.0, right + 5.0] {
        diamond([center, y], 4.4, [218, 181, 103, 255]);
        diamond([center, y], 3.2, [155, 249, 245, 255]);
    }
    // Do not draw a zero-width gleam or put anything beyond the true fill.
    if end > left {
        solid([left, y - 4.1, end - left, 8.2], [39, 177, 205]);
        solid([left, y - 4.1, end - left, 1.65], [163, 248, 245]);
        solid([left, y + 2.8, end - left, 1.3], [24, 113, 159]);
        let shine = 2.2_f32.min((end - left) * 0.5);
        diamond([end - shine, y], shine, [230, 255, 250, 255]);
    }
}

fn portal_angle(seconds: f32) -> f32 {
    let t = if seconds.is_finite() { seconds.rem_euclid(PERIOD) } else { 0.0 };
    t * std::f32::consts::TAU / PERIOD
}

fn portal_corners([x, y]: [f32; 2], angle: f32) -> [[f32; 2]; 4] {
    let [w, h] = PORTAL_SIZE.map(|v| v * 0.5);
    let (s, c) = angle.sin_cos();
    [[-w, -h], [w, -h], [w, h], [-w, h]].map(|[dx, dy]| [x + dx * c - dy * s, y + dx * s + dy * c])
}

/// The original R1 portal artwork rotates intact about its own center, once
/// every eight seconds. The elapsed phase never affects loading progress.
fn portal(center: [f32; 2], seconds: f32) {
    let [l, t, r, b] = atlas_uv(PORTAL);
    display_start_fan();
    for ([x, y], [u, v]) in
        portal_corners(center, portal_angle(seconds)).into_iter().zip([[l, t], [r, t], [r, b], [l, b]])
    {
        display_texpos_xy(u, v);
        display_vertex_xy(x, y);
    }
    display_end();
}

const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];
const PERCENT_SIGN: [u8; 5] = [0b11001, 0b11010, 0b00100, 0b01011, 0b10011];
const CELL: f32 = 2.3;

fn glyph(x: f32, y: f32, rows: &[u8; 5], columns: usize) {
    for (row, bits) in rows.iter().enumerate() {
        for column in 0..columns {
            if bits & (1 << (columns - 1 - column)) != 0 {
                solid([x + column as f32 * CELL, y + row as f32 * CELL, CELL, CELL], [164, 255, 244]);
            }
        }
    }
}

/// Numeric geometry is available before the ASCII font. Its percentage is
/// calculated from the real callback, never a time-based or baked image.
fn loading_label(g: &Game, screen: f32, progress: f32) {
    let number = percent(progress);
    if g.display.texture_ascii != 0 {
        // Both words and percentage use the native menu font, tint, size
        // and baseline. Reserve four glyphs for 100% to avoid shifting.
        let label = g.startup_language_label();
        let scale = 11.0;
        let start = (screen - (label.len() as f32 + 5.0) * scale) * 0.5;
        let value = format!("{number:>3}%");
        display_blend_trans();
        display_texture_on();
        display_pick_texture(g.display.texture_ascii);
        g.display_color(WHITE);
        for (i, glyph) in label.iter().copied().enumerate() {
            display_font(glyph, start + i as f32 * scale, 226.0, scale);
        }
        for (i, glyph) in value.as_bytes().iter().copied().enumerate() {
            if glyph != b' ' {
                display_font(glyph, start + (label.len() + 1 + i) as f32 * scale, 226.0, scale);
            }
        }
        display_blend_off();
        return;
    }
    let label_width = 90.0;
    let slot_width = 17.0 * CELL;
    let start = (screen - label_width - 10.0 - slot_width) * 0.5;
    if g.display.kanji_data != NULL {
        for i in 0..7 {
            g.display_color(WHITE);
            g.display_kanji(i, start + i as f32 * 12.0, 226.0, 18.0, 18.0);
        }
    }
    // Reserve the 100% width so the native Loading label stays still.
    let digits = if number >= 100 {
        3
    } else if number >= 10 {
        2
    } else {
        1
    };
    let mut x = start + label_width + 10.0 + (3 - digits) as f32 * CELL * 4.0;
    if digits == 3 {
        glyph(x, 230.0, &DIGITS[(number / 100) as usize], 3);
        x += CELL * 4.0;
    }
    if digits >= 2 {
        glyph(x, 230.0, &DIGITS[((number / 10) % 10) as usize], 3);
        x += CELL * 4.0;
    }
    glyph(x, 230.0, &DIGITS[(number % 10) as usize], 3);
    glyph(x + CELL * 4.0, 230.0, &PERCENT_SIGN, 5);
}

impl Game {
    pub(crate) fn startup_language_label(&self) -> &'static [u8] {
        match self.engine.user_language {
            1 => b"CHARGEMENT", 2 => b"LADEN", 3 => b"CARICAMENTO", 4 => b"WCZYTYWANIE", 5 => b"CARGANDO", 6 => b"CARREGANDO", _ => b"LOADING",
        }
    }
    pub fn draw_animated_startup(&self, progress: f32, seconds: f32) -> bool {
        let index = self.sdf_find_filetype("=KUBOOT", SDF_FILE_IS_RGB);
        if index == NULL {
            return false;
        }
        let tex = self.mem.u32(self.sdf_index_get_data(index) + 2);
        if tex == 0 {
            return false;
        }
        let screen = self.display.virtual_x;
        let phase = portal_angle(seconds);
        display_blend_off();
        sky(screen);

        // Deterministic moon and ambient stars: no gameplay RNG or fake progress.
        let moon = [screen * 0.2, 117.0];
        disk(moon, 21.0, [176, 241, 246]);
        for (offset, radius) in [([5.5, -9.0], 3.8), ([-1.0, -2.0], 2.4), ([7.5, 3.0], 5.7), ([-4.0, 5.0], 2.6)] {
            disk([moon[0] + offset[0], moon[1] + offset[1]], radius, [147, 216, 228]);
        }
        for n in 0..64 {
            let x = ((n * 79 + 13) % 397) as f32 / 397.0 * screen;
            let y = ((n * 47 + 7) % 176) as f32;
            let glow = (0.5 + 0.5 * (phase + n as f32).sin()) * 95.0;
            let value = 115 + glow as u8;
            let radius = if n % 9 == 0 { 1.65 } else { 0.55 };
            diamond([x, y], radius, [value, value, value, 255]);
        }

        // Faint atmospheric streaks are decorative; the supplied mirrored
        // dusk art then masks them naturally near the horizon.
        display_blend_trans();
        for n in 0..5 {
            let x = screen * (n as f32 * 0.24 - 0.12) + phase.sin() * 5.0;
            let y = 98.0 + (n % 3) as f32 * 15.0;
            polygon(&[[x, y], [x + 72.0, y - 3.0], [x + 128.0, y], [x + 50.0, y + 2.4]], [175, 202, 235, 30]);
        }
        display_texture_on();
        self.display_color(WHITE);
        display_pick_texture(tex);
        quad([(screen - 180.0) * 0.5, 20.0, 180.0, 62.14], atlas_uv(LOGO));
        let skyline_width = (screen + 16.0).max(480.0);
        let drift = phase.sin() * 3.0;
        let [l, t, r, b] = atlas_uv(DUSK);
        // Concept B specifically mirrors the original skyline, castle to the left.
        quad([(screen - skyline_width) * 0.5 + drift, 122.0, skyline_width, 88.0], [r, t, l, b]);
        portal([screen * 0.5, 138.0], seconds);

        bar(screen, progress);
        loading_label(self, screen, progress);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_bar_fill_is_only_real_progress() {
        for screen in [300.0, 400.0, 533.0, 700.0] {
            let [left, empty, right] = bar_span(screen, 0.0);
            let [_, middle, _] = bar_span(screen, 0.5);
            let [_, full, _] = bar_span(screen, 1.0);
            assert!(left >= 18.0 && empty == left && full == right && right <= screen - 18.0);
            assert!((middle - (left + right) * 0.5).abs() < 0.001);
            assert_eq!(bar_span(screen, -1.0)[1], empty);
            assert_eq!(bar_span(screen, 2.0)[1], full);
            assert_eq!(bar_span(screen, f32::NAN)[1], empty);
        }
    }

    #[test]
    fn portal_percent_cannot_finish_early() {
        assert_eq!(percent(0.0), 0);
        assert_eq!(percent(0.20648), 20);
        assert_eq!(percent(0.5), 50);
        assert_eq!(percent(0.99999994), 99);
        assert_eq!(percent(1.0), 100);
        assert_eq!(percent(f32::NAN), 0);
        assert_eq!(percent(f32::INFINITY), 0);
    }

    #[test]
    fn portal_is_an_eight_second_rotation_with_fixed_center() {
        let center = [266.5, 138.0];
        let first = portal_corners(center, portal_angle(0.0));
        let last = portal_corners(center, portal_angle(8.0));
        assert_eq!(first, last);
        let quarter = portal_corners(center, portal_angle(2.0));
        assert_ne!(first, quarter);
        for corners in [first, quarter, portal_corners(center, portal_angle(3.7))] {
            let x = corners.iter().map(|p| p[0]).sum::<f32>() * 0.25;
            let y = corners.iter().map(|p| p[1]).sum::<f32>() * 0.25;
            assert!((x - center[0]).abs() < 0.001 && (y - center[1]).abs() < 0.001);
            let edge = [corners[1][0] - corners[0][0], corners[1][1] - corners[0][1]];
            assert!((edge[0].hypot(edge[1]) - PORTAL_SIZE[0]).abs() < 0.001);
            // Clockwise vertices stay clockwise after rotation, so native culling remains correct.
            let next = [corners[2][0] - corners[1][0], corners[2][1] - corners[1][1]];
            assert!(edge[0] * next[1] - edge[1] * next[0] > 0.0);
        }
    }

    #[test]
    fn atlas_sampling_stays_inside_regions() {
        for r in [LOGO, DUSK, PORTAL] {
            let [l, t, r, b] = atlas_uv(r);
            assert!(0.0 < l && l < r && r < 1.0 && 0.0 < t && t < b && b < 1.0);
        }
    }
}
