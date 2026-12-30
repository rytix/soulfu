// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Shared menu finish, derived from the approved blue/bronze main menu.
//! The native ASCII glyphs, widget positions and input are deliberately unchanged.

use crate::prelude::*;

const SHADOW: [u8; 4] = [13, 17, 25, 246];
const PANEL: [u8; 4] = [30, 40, 56, 246];
const INSET: [u8; 4] = [43, 55, 72, 242];
const BRONZE: [u8; 4] = [153, 113, 71, 255];
const LIGHT: [u8; 4] = [226, 203, 156, 255];
const FOCUS: [u8; 4] = [240, 230, 203, 255];

fn solid([l, t, r, b]: [f32; 4], [red, green, blue, alpha]: [u8; 4]) {
    if r <= l || b <= t {
        return;
    }
    gl::color4ub(red, green, blue, alpha);
    display_start_fan();
    for [x, y] in [[l, t], [r, t], [r, b], [l, b]] {
        display_vertex_xy(x, y);
    }
    display_end();
}

fn frame([l, t, r, b]: [f32; 4], thickness: f32, color: [u8; 4]) {
    solid([l, t, r, t + thickness], color);
    solid([l, b - thickness, r, b], color);
    solid([l, t + thickness, l + thickness, b - thickness], color);
    solid([r - thickness, t + thickness, r, b - thickness], color);
}

pub(super) fn finish() {
    display_texture_on();
    gl::color4ub(255, 255, 255, 255);
}

/// The old masks select sides, corners, decorative trim, and background independently.
pub(super) fn panel(x: f32, y: f32, w: f32, h: f32, scale: f32, mask: u16) {
    if mask == 0 || w <= 0.0 || h <= 0.0 || scale <= 0.0 {
        return;
    }
    let r = x + w * scale;
    let b = y + h * scale;
    let pad = scale * 0.5;
    let edge = (scale * 0.10).max(0.35);
    display_texture_off();
    if mask & 240 != 0 {
        solid([x - pad, y - pad, r + pad, b + pad], PANEL);
        solid([x - pad, y - pad, r + pad, y - pad + edge], INSET);
    }
    for (bit, area, inner) in [
        (
            32768,
            [x - pad, y - pad, r + pad, y - pad + 2.0 * edge],
            [x - pad, y - pad + edge, r + pad, y - pad + 2.0 * edge],
        ),
        (
            16384,
            [r + pad - 2.0 * edge, y - pad, r + pad, b + pad],
            [r + pad - 2.0 * edge, y - pad, r + pad - edge, b + pad],
        ),
        (
            8192,
            [x - pad, b + pad - 2.0 * edge, r + pad, b + pad],
            [x - pad, b + pad - 2.0 * edge, r + pad, b + pad - edge],
        ),
        (
            4096,
            [x - pad, y - pad, x - pad + 2.0 * edge, b + pad],
            [x - pad + edge, y - pad, x - pad + 2.0 * edge, b + pad],
        ),
    ] {
        if mask & bit != 0 {
            solid(area, SHADOW);
            solid(inner, BRONZE);
        }
    }
    for (bit, trim, cx, cy) in [
        (2048, 8, x - pad + edge, y - pad + edge),
        (1024, 4, r + pad - edge, y - pad + edge),
        (512, 2, r + pad - edge, b + pad - edge),
        (256, 1, x - pad + edge, b + pad - edge),
    ] {
        if mask & bit != 0 {
            solid([cx - edge, cy - edge, cx + edge, cy + edge], BRONZE);
        }
        if mask & trim != 0 {
            let size = edge * 1.6;
            gl::color4ub(LIGHT[0], LIGHT[1], LIGHT[2], LIGHT[3]);
            display_start_fan();
            for [px, py] in [[cx, cy - size], [cx + size, cy], [cx, cy + size], [cx - size, cy]] {
                display_vertex_xy(px, py);
            }
            display_end();
        }
    }
    finish();
}

pub(super) fn field(area: [f32; 4], selected: bool) {
    let [l, t, r, b] = area;
    let edge = ((b - t).min(r - l) * 0.08).clamp(0.35, 1.0);
    display_texture_off();
    solid(area, if selected { INSET } else { SHADOW });
    frame(area, edge, if selected { LIGHT } else { BRONZE });
    finish();
}

/// A steady outline made of corner brackets, not a blinking yellow rectangle.
fn brackets([l, t, r, b]: [f32; 4]) -> [[f32; 4]; 8] {
    let span = ((r - l).min(b - t) * 0.32).clamp(0.6, 5.0);
    let edge = (span * 0.22).clamp(0.35, 0.9);
    [
        [l, t, l + span, t + edge],
        [l, t, l + edge, t + span],
        [r - span, t, r, t + edge],
        [r - edge, t, r, t + span],
        [l, b - edge, l + span, b],
        [l, b - span, l + edge, b],
        [r - span, b - edge, r, b],
        [r - edge, b - span, r, b],
    ]
}

pub(super) fn focus([l, t, r, b]: [f32; 4]) {
    if r <= l || b <= t {
        return;
    }
    let area = [l - 0.6, t - 0.6, r + 0.6, b + 0.6];
    display_texture_off();
    for rect in brackets(area) {
        solid(rect, FOCUS);
    }
    finish();
}

pub(super) fn list_highlight([l, t, r, b]: [f32; 4]) {
    display_texture_off();
    solid([l, t, r, b], [119, 159, 181, 52]);
    let edge = ((b - t) * 0.1).clamp(0.35, 0.8);
    solid([l, t, l + edge, b], FOCUS);
    solid([l, b - edge, r, b], BRONZE);
    finish();
}

pub(super) fn slider(x: f32, y: f32, w: u8, h: u8, scale: f32, position: f32) {
    if w == 0 || h == 0 || scale <= 0.0 {
        return;
    }
    let horizontal = w >= h;
    let width = w as f32 * scale;
    let height = h as f32 * scale;
    let half = scale * 0.5;
    let groove = scale * 0.18;
    let knob = scale * 0.27;
    let p = position.clamp(0.0, 1.0);
    display_texture_off();
    if horizontal {
        let cy = y + half;
        let cx = x + half + p * (width - scale);
        let track = [x + half, cy - groove, x + width - half, cy + groove];
        solid(track, SHADOW);
        solid([x + half, cy - groove * 0.45, cx, cy + groove * 0.45], BRONZE);
        solid([cx - knob, cy - knob, cx + knob, cy + knob], INSET);
        frame([cx - knob, cy - knob, cx + knob, cy + knob], scale * 0.07, LIGHT);
    } else {
        let cx = x + half;
        let cy = y + half + p * (height - scale);
        let track = [cx - groove, y + half, cx + groove, y + height - half];
        solid(track, SHADOW);
        solid([cx - groove * 0.45, y + half, cx + groove * 0.45, cy], BRONZE);
        solid([cx - knob, cy - knob, cx + knob, cy + knob], INSET);
        frame([cx - knob, cy - knob, cx + knob, cy + knob], scale * 0.07, LIGHT);
    }
    finish();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_theme_brackets_are_steady_and_do_not_cover_text() {
        for area in [[10., 20., 130., 33.], [0., 0., 3., 3.], [1., 5., 12., 200.]] {
            let [l, t, r, b] = area;
            let corners = brackets(area);
            assert_eq!(corners, brackets(area));
            for [x, y, xr, yb] in corners {
                assert!(x >= l && y >= t && xr <= r && yb <= b);
                assert!(xr > x && yb > y);
                assert!(xr - x < r - l || yb - y < b - t);
                assert!(!(x < (l + r) * 0.5 && xr > (l + r) * 0.5 && y < (t + b) * 0.5 && yb > (t + b) * 0.5));
            }
        }
    }
}
