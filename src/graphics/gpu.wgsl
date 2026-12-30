// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

// What runs on the graphics card.  See gpu.rs.

// Steps per pixel for the corners.  It's the GRID of raster.rs.
const GRID: f32 = 256.0;

struct Settings {
    // From the room to the picture, like in OpenGL: what's visible goes from -w to w
    matrix: mat4x4<f32>,
    // Left, bottom, width, height, in pixels
    viewport: vec4<f32>,
    // One bit for each owner that isn't drawn
    hidden: array<vec4<u32>, 2>,
    // Width and height of the picture
    size: vec2<f32>,
    line_size: f32,
    alpha_above: f32,
    outline: u32,
    depth: vec2<f32>,
}

// How to look at the shapes of this frame.
struct View {
    matrix: mat4x4<f32>,
    viewport: vec4<f32>,
    // The nearest and the farthest depth, as a part of what the card has for all of them
    depth: vec2<f32>,
    alpha_above: f32,
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;
@group(1) @binding(0) var<uniform> settings: Settings;
@group(1) @binding(1) var<storage, read> views: array<View>;

struct Pixel {
    @builtin(position) place: vec4<f32>,
    @location(0) tex: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) alpha_above: f32,
}

// From steps of the grid, counted from the top left, to what the card wants.
fn on_card(place: vec2<f32>) -> vec2<f32> {
    let part = place / (settings.size * GRID);
    return vec2(part.x * 2.0 - 1.0, 1.0 - part.y * 2.0);
}

// From what's visible, between -w and w, to the part of the picture that shows it.
fn on_picture(place: vec4<f32>, viewport: vec4<f32>, depth: vec2<f32>) -> vec4<f32> {
    let w = place.w;
    // Pixels times w, because w can be zero or less.  Rows are counted from the top
    let x = viewport.x * w + (place.x + w) * 0.5 * viewport.z;
    let y = (settings.size.y - viewport.y) * w - (place.y + w) * 0.5 * viewport.w;
    var on_picture = vec2(x / settings.size.x * 2.0 - w, w - y / settings.size.y * 2.0);
    if w > 0.000001 && abs(place.z) <= w {
        // The same steps as in clip.rs
        on_picture = on_card(floor(vec2(x, y) / w * GRID + 0.5)) * w;
    }
    return vec4(on_picture, depth.x * w + (place.z + w) * 0.5 * (depth.y - depth.x), w);
}

// A corner of something that's only in this frame.
@vertex
fn shape(
    @location(0) xyz: vec3<f32>,
    @location(1) tex: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) number: u32,
) -> Pixel {
    let view = views[number];
    var pixel: Pixel;
    pixel.place = on_picture(view.matrix * vec4(xyz, 1.0), view.viewport, view.depth);
    pixel.tex = tex;
    pixel.color = color;
    pixel.alpha_above = view.alpha_above;
    return pixel;
}

// A corner of something that stays on the card, still in the coordinates of the room.
@vertex
fn mesh(
    @location(0) xyz: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tex: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) owner: u32,
) -> Pixel {
    var pixel: Pixel;
    pixel.tex = tex;
    pixel.color = select(color, vec4(0.0, 0.0, 0.0, 1.0), settings.outline != 0u);
    pixel.alpha_above = settings.alpha_above;
    if ((settings.hidden[owner / 128u][owner / 32u % 4u] >> (owner % 32u)) & 1u) != 0u {
        // Outside of the picture
        pixel.place = vec4(2.0, 2.0, 2.0, 1.0);
        return pixel;
    }
    let thicker = select(vec3(0.0), normal * settings.line_size, settings.outline != 0u);
    pixel.place = on_picture(settings.matrix * vec4(xyz + thicker, 1.0), settings.viewport, settings.depth);
    return pixel;
}

fn color_of(pixel: Pixel) -> vec4<f32> {
    return textureSample(image, image_sampler, pixel.tex) * clamp(pixel.color, vec4(0.0), vec4(1.0));
}

@fragment
fn solid(pixel: Pixel) -> @location(0) vec4<f32> {
    return color_of(pixel);
}

// Leaves out what's too transparent.  The card is faster when it doesn't have to ask.
@fragment
fn cut_out(pixel: Pixel) -> @location(0) vec4<f32> {
    let color = color_of(pixel);
    if color.a <= pixel.alpha_above {
        discard;
    }
    return color;
}
