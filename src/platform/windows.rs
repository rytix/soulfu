// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Everything that talks to the operating system: the window, input devices and sound output.
//!
//! Calling Windows directly would need code that the compiler can't check, and there's none of that
//! in this game.  The libraries `nadir-platform` (window, input and sound), `nadir-gfx` (puts the
//! picture in the window) and `winsafe` (the pointer) do it.

use crate::graphics::gl;
use crate::platform::scancode;
use crate::playtest;
use crate::sound::Mixer;
use nadir_core::{GamepadAxis, GamepadButton, IRect, IVec2, MouseButton, UVec2};
use nadir_gfx::{
    bytes_of, BlendMode, Device, GfxError, PassTarget, PipelineDesc, PipelineId, Sampler, ShaderSource, TextureDesc,
    TextureFormat, TextureId, Topology,
};
use nadir_platform::{AudioOutputConfig, AudioRender, AudioStream, GamepadId, WindowConfig};
use std::sync::{Arc, Mutex};
use winsafe::{co, HwndPlace, HWND, POINT, SIZE};

/// What the player did, in the order it happened.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// A key went down or up.  `character` is what it types, if anything.
    Key {
        scancode: usize,
        down: bool,
        character: Option<u8>,
    },
    /// Something was typed with more than one key, or with one that isn't on most keyboards.
    Typed(u8),
    /// Pointer position in pixels.
    MouseMoved {
        x: f32,
        y: f32,
    },
    /// Buttons are 0 for left, 1 for middle and 2 for right.
    MouseButton {
        button: usize,
        down: bool,
    },
    Resized {
        w: i32,
        h: i32,
    },
    Quit,
}

pub struct WindowOptions {
    pub width: u32,
    pub height: u32,
    pub full_screen: bool,
}

#[derive(Default)]
pub struct Platform {
    window: Option<Window>,
    queue: Queue,
    gamepads: Gamepads,
    audio: Option<AudioStream>,
    #[cfg(feature = "gpu-renderer")]
    gpu_worker: Option<crate::graphics::raster::gpu_glium::GpuWorker>,
    #[cfg(feature = "gpu-renderer")]
    gpu_disabled: bool,
    #[cfg(all(test, feature = "gpu-renderer"))]
    test_gpu_renderer: bool,
}

impl Platform {
    /// Whether a working GPU renderer will present the next frame.
    pub(crate) fn uses_gpu_renderer(&self) -> bool {
        #[cfg(feature = "gpu-renderer")]
        {
            #[cfg(test)]
            if self.test_gpu_renderer {
                return true;
            }
            self.gpu_worker.is_some()
        }
        #[cfg(not(feature = "gpu-renderer"))]
        {
            false
        }
    }

    /// Headless GPU tests own a renderer separately instead of opening a game window.
    #[cfg(all(test, feature = "gpu-renderer"))]
    pub(crate) fn set_test_gpu_renderer(&mut self, active: bool) {
        self.test_gpu_renderer = active;
    }

    /// Size of the main monitor in pixels.
    pub fn desktop_size(&self) -> (u32, u32) {
        if playtest::active() {
            return (1920, 1080);
        }
        // Real pixels, even if everything is enlarged.  Fails harmlessly if it was already set
        let _ = winsafe::SetProcessDPIAware();
        (winsafe::GetSystemMetrics(co::SM::CXSCREEN) as u32, winsafe::GetSystemMetrics(co::SM::CYSCREEN) as u32)
    }

    /// Opens the game window.  Returns the window's size.
    pub fn open_window(&mut self, options: &WindowOptions) -> Result<(u32, u32), String> {
        if playtest::active() {
            return Ok((options.width, options.height));
        }
        self.window = None;
        let window = Window::open(options)?;
        let size = window.system.window_size();
        self.window = Some(window);
        #[cfg(feature = "gpu-renderer")]
        if !self.gpu_disabled && self.gpu_worker.is_none() && std::env::var_os("SOULFU_CPU").is_none() {
            match crate::graphics::raster::gpu_glium::GpuWorker::new() {
                Ok(worker) => self.gpu_worker = Some(worker),
                Err(error) => {
                    crate::log!("GPU renderer unavailable: {error}; using software");
                    self.gpu_disabled = true;
                }
            }
        }
        Ok((size.x.max(1), size.y.max(1)))
    }

    /// Shows the finished frame.
    pub fn swap_buffers(&mut self) {
        if let Some(window) = &mut self.window {
            #[cfg(feature = "gpu-renderer")]
            let gpu_shown = if let Some(worker) = &mut self.gpu_worker {
                match window.show_worker_picture(worker) {
                    Ok(()) => true,
                    Err(error) => {
                        crate::log!("GPU renderer stopped: {error}; using software");
                        self.gpu_worker = None;
                        self.gpu_disabled = true;
                        false
                    }
                }
            } else {
                false
            };
            #[cfg(not(feature = "gpu-renderer"))]
            let gpu_shown = false;
            if !gpu_shown {
                if let Err(e) = window.show_picture() {
                    panic!("the picture can't be shown: {e}");
                }
            }
        }
        // Keeps the window alive while the game is loading
        self.pump();
    }

    /// Moves the pointer to a pixel of the window.
    pub fn warp_mouse(&mut self, x: i32, y: i32) {
        if playtest::active() {
            return;
        }
        let Some(handle) = self.window.as_ref().and_then(|window| window.handle.as_ref()) else { return };
        let place = handle.ClientToScreen(POINT::with(x, y));
        if place.and_then(|place| winsafe::SetCursorPos(place.x, place.y)).is_ok() {
            self.queue.warped_to = Some((x, y));
        }
    }

    /// Takes the events since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        if playtest::active() {
            return playtest::take_events();
        }
        self.pump();
        std::mem::take(&mut self.queue.events)
    }

    /// Finds out what happened in the window.
    fn pump(&mut self) {
        let Some(window) = &mut self.window else { return };
        window.hide_pointer();
        let mut events = vec![];
        window.system.pump_events(&mut events);
        let caps_lock = winsafe::GetKeyState(co::VK::CAPITAL).1;
        events.into_iter().for_each(|event| self.queue.add(event, caps_lock));

        // Windows forgets to mention one of the shift keys when both were held
        for (scancode, key) in
            [(scancode::SCANCODE_LSHIFT, co::VK::LSHIFT), (scancode::SCANCODE_RSHIFT, co::VK::RSHIFT)]
        {
            if !winsafe::GetKeyState(key).0 {
                self.queue.release_shift(scancode);
            }
        }
    }

    /// TRUE while a mouse button is held.
    pub fn mouse_button_down(&self, button: usize) -> bool {
        if playtest::active() {
            return playtest::mouse_button_down(button);
        }
        self.queue.buttons_down.get(button) == Some(&true)
    }

    /// Current state of the game controllers.
    pub fn read_gamepads(&mut self) -> [Option<Gamepad>; MAX_GAMEPAD] {
        if playtest::active() {
            return playtest::gamepads();
        }
        match &mut self.window {
            Some(window) => self.gamepads.read(&mut window.system),
            None => Default::default(),
        }
    }

    /// Starts playing the mixer's output.
    pub fn open_audio(&mut self, mixer: Arc<Mutex<Mixer>>) -> Result<(), String> {
        if playtest::active() {
            playtest::open_audio(mixer);
            return Ok(());
        }
        let config = AudioOutputConfig { sample_rate: 22050, channels: 2, latency_ms: 60 };
        self.audio = Some(nadir_platform::open_audio(&config, Box::new(Speaker(mixer))).map_err(|e| e.to_string())?);
        Ok(())
    }
}

/// Shows an error in a window of its own, because the game doesn't have a console.
pub fn show_error(text: &str) {
    if playtest::active() {
        // Nobody is there to close it
        return;
    }
    nadir_platform::show_error_dialog("SoulFu", text);
}

// ---- window

const TITLE: &str = "SoulFu";

struct Window {
    // The first ones need the last one until the end
    device: Device,
    pipeline: PipelineId,
    /// The picture that's shown, and its size
    picture: Option<(TextureId, UVec2)>,
    /// To find out where it is
    handle: Option<HWND>,
    full_screen: bool,
    system: nadir_platform::Platform,
}

/// Covers the whole window with one large triangle.
const VERTEX_SHADER: &str = "#version 330 core
out vec2 place;
void main() {
    vec2 corner = vec2(gl_VertexID == 1 ? 2.0 : 0.0, gl_VertexID == 2 ? 2.0 : 0.0);
    place = vec2(corner.x, 1.0 - corner.y);
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
";

const PICTURE_SHADER: &str = "#version 330 core
uniform sampler2D picture;
in vec2 place;
out vec4 color;
void main() {
    color = vec4(texture(picture, place).rgb, 1.0);
}
";

impl Window {
    fn open(options: &WindowOptions) -> Result<Window, String> {
        let config = WindowConfig {
            title: TITLE.into(),
            size: UVec2::new(options.width, options.height),
            min_size: UVec2::new(160, 120),
            resizable: true,
            fullscreen: options.full_screen,
            // Wait for the monitor between frames
            vsync: true,
        };
        let system = nadir_platform::Platform::new(&config).map_err(|e| e.to_string())?;
        let mut device = Device::new(system.gpu_surface()).map_err(|e| e.to_string())?;
        let pipeline = PipelineDesc {
            label: "picture",
            shader: ShaderSource { glsl_vs: VERTEX_SHADER, glsl_fs: PICTURE_SHADER, msl: "" },
            vertex_layouts: &[],
            uniform_blocks: &[],
            textures: &["picture"],
            blend: BlendMode::Opaque,
            topology: Topology::Triangles,
            target_format: TextureFormat::Rgba8Srgb,
        };
        let pipeline = device.create_pipeline(&pipeline).map_err(|e| e.to_string())?;
        let handle = find_window();
        if let Some(handle) = handle.as_ref().filter(|_| !options.full_screen) {
            // It looks fine without this too
            let _ = place_window(handle, options.width as i32, options.height as i32);
        }
        Ok(Window { device, pipeline, picture: None, handle, full_screen: options.full_screen, system })
    }

    /// Shows what was drawn.
    fn show_picture(&mut self) -> Result<(), GfxError> {
        let (w, h) = gl::size();
        let size = UVec2::new(w as u32, h as u32);
        if w == 0 || h == 0 {
            return Ok(());
        }
        let texture = match self.picture {
            Some((texture, old_size)) if old_size == size => texture,
            _ => {
                if let Some((old, _)) = self.picture.take() {
                    self.device.destroy(old);
                }
                let desc = TextureDesc { label: "picture", size, format: TextureFormat::Rgba8Srgb };
                let texture = self.device.create_texture(&desc, None)?;
                self.picture = Some((texture, size));
                texture
            }
        };
        self.device.begin_frame(self.system.gpu_surface())?;
        gl::show(|top, colors| {
            let rows = (colors.len() / w) as i32;
            let area = IRect::from_min_size(IVec2::new(0, top as i32), IVec2::new(w as i32, rows));
            self.device.update_texture(texture, area, bytes_of(colors))
        })?;
        let sampler = if size == self.system.window_size() { Sampler::NearestClamp } else { Sampler::LinearClamp };
        {
            let mut pass = self.device.begin_pass(PassTarget::Surface, None)?;
            pass.set_pipeline(self.pipeline)?;
            pass.set_texture(0, texture, sampler)?;
            pass.draw(0..3, 0..1)?;
        }
        self.device.end_frame(self.system.gpu_surface())
    }

    /// Uses the previous completed hardware picture while the next one is drawn.
    /// A failed worker leaves the current software commands available for fallback.
    #[cfg(feature = "gpu-renderer")]
    fn show_worker_picture(
        &mut self,
        worker: &mut crate::graphics::raster::gpu_glium::GpuWorker,
    ) -> Result<(), String> {
        let Some(frame) = gl::gpu_frame() else { return Ok(()) };
        let (w, h) = frame.size();
        if w == 0 || h == 0 {
            return Ok(());
        }
        let size = UVec2::new(w as u32, h as u32);
        let previous = if worker.pending() { Some(worker.receive()?) } else { None };
        let previous = previous.filter(|image| image.size == (w, h));
        let already_shown = self.picture.is_some_and(|(_, old_size)| old_size == size);
        let texture = match self.picture {
            Some((texture, old_size)) if old_size == size => texture,
            _ => {
                if let Some((old, _)) = self.picture.take() {
                    self.device.destroy(old);
                }
                let desc = TextureDesc { label: "GPU picture", size, format: TextureFormat::Rgba8Srgb };
                let texture = self.device.create_texture(&desc, None).map_err(|e| e.to_string())?;
                self.picture = Some((texture, size));
                texture
            }
        };
        worker.submit(frame)?;
        // On startup and resize, don't display an uninitialized texture.
        let image = if previous.is_none() && !already_shown { Some(worker.receive()?) } else { previous };
        self.device.begin_frame(self.system.gpu_surface()).map_err(|e| e.to_string())?;
        let result = (|| {
            if let Some(image) = image {
                let area = IRect::from_min_size(IVec2::new(0, 0), IVec2::new(w as i32, h as i32));
                self.device.update_texture(texture, area, &image.pixels)?;
            }
            let sampler = if size == self.system.window_size() { Sampler::NearestClamp } else { Sampler::LinearClamp };
            let mut pass = self.device.begin_pass(PassTarget::Surface, None)?;
            pass.set_pipeline(self.pipeline)?;
            pass.set_texture(0, texture, sampler)?;
            pass.draw(0..3, 0..1)
        })();
        let ended = self.device.end_frame(self.system.gpu_surface());
        result.and(ended).map_err(|e| e.to_string())?;
        gl::skip(false);
        Ok(())
    }

    /// The game draws its own pointer, but only inside of the window.
    fn hide_pointer(&mut self) {
        let inside = || {
            let handle = self.handle.as_ref()?;
            let place = handle.ScreenToClient(winsafe::GetCursorPos().ok()?).ok()?;
            let area = handle.GetClientRect().ok()?;
            Some((area.left..area.right).contains(&place.x) && (area.top..area.bottom).contains(&place.y))
        };
        let visible = !self.full_screen && inside() == Some(false);
        self.system.set_cursor_visible(visible);
    }
}

/// The window that this thread just opened.
fn find_window() -> Option<HWND> {
    let mut found = None;
    let _ = winsafe::EnumThreadWindows(winsafe::GetCurrentThreadId(), |window| {
        if window.IsWindowVisible() && window.GetWindowText().is_ok_and(|title| title == TITLE) {
            found = Some(window);
        }
        found.is_none()
    });
    found
}

/// Puts a window in the middle of the main monitor, with this many pixels inside of its frame.
fn place_window(window: &HWND, w: i32, h: i32) -> winsafe::SysResult<()> {
    let (outside, inside) = (window.GetWindowRect()?, window.GetClientRect()?);
    let w = w + (outside.right - outside.left) - (inside.right - inside.left);
    let h = h + (outside.bottom - outside.top) - (inside.bottom - inside.top);
    let middle = |metric: co::SM, size: i32| ((winsafe::GetSystemMetrics(metric) - size) / 2).max(0);
    let place = POINT::with(middle(co::SM::CXSCREEN, w), middle(co::SM::CYSCREEN, h));
    window.SetWindowPos(HwndPlace::None, place, SIZE::with(w, h), co::SWP::NOZORDER | co::SWP::NOACTIVATE)
}

// ---- keyboard and mouse

#[derive(Default)]
struct Queue {
    events: Vec<Event>,
    /// Left and right
    shift_down: [bool; 2],
    buttons_down: [bool; 3],
    /// Where we just put the pointer: arriving there isn't a movement.
    warped_to: Option<(i32, i32)>,
}

impl Queue {
    /// Translates something that happened in the window.
    fn add(&mut self, event: nadir_platform::Event, caps_lock: bool) {
        use nadir_platform::Event as System;
        match event {
            System::CloseRequested => self.events.push(Event::Quit),
            System::Resized(size) => self.events.push(Event::Resized { w: size.x as i32, h: size.y as i32 }),
            System::Key { key, pressed, .. } => {
                // Both use the numbers of USB keyboards
                let scancode = key.usage() as usize;
                if let Some(shift) = shift(scancode) {
                    self.shift_down[shift] = pressed;
                }
                let character = match scancode {
                    scancode::SCANCODE_RETURN => Some(13),
                    scancode::SCANCODE_BACKSPACE => Some(8),
                    scancode::SCANCODE_DELETE => Some(127),
                    _ => None,
                };
                let character = character.filter(|_| pressed);
                self.events.push(Event::Key { scancode, down: pressed, character });
            }
            System::Text(character) => self.text(character, caps_lock),
            System::MouseMoved(place) => {
                if self.warped_to.take() != Some((place.x as i32, place.y as i32)) {
                    self.events.push(Event::MouseMoved { x: place.x, y: place.y });
                }
            }
            System::MouseButton { button, pressed } => {
                let button = match button {
                    MouseButton::Left => 0,
                    MouseButton::Middle => 1,
                    MouseButton::Right => 2,
                    _ => return,
                };
                self.buttons_down[button] = pressed;
                self.events.push(Event::MouseButton { button, down: pressed });
            }
            _ => {}
        }
    }

    /// Something was typed.  It comes right after its key.
    fn text(&mut self, text: char, caps_lock: bool) {
        let Some(mut text) = u8::try_from(text).ok().filter(|text| (32..=126).contains(text)) else { return };
        // Caps lock never did anything
        if caps_lock && text.is_ascii_alphabetic() {
            text ^= 32;
        }
        match self.events.last_mut() {
            // The number keypad doesn't type into the game
            Some(Event::Key {
                scancode: scancode::SCANCODE_KP_FIRST..=scancode::SCANCODE_KP_LAST, down: true, ..
            }) => {}
            Some(Event::Key { character: character @ None, down: true, .. }) => *character = Some(text),
            _ => self.events.push(Event::Typed(text)),
        }
    }

    fn release_shift(&mut self, scancode: usize) {
        if shift(scancode).is_some_and(|shift| std::mem::take(&mut self.shift_down[shift])) {
            self.events.push(Event::Key { scancode, down: false, character: None });
        }
    }
}

fn shift(scancode: usize) -> Option<usize> {
    [scancode::SCANCODE_LSHIFT, scancode::SCANCODE_RSHIFT].iter().position(|shift| *shift == scancode)
}

// ---- game controllers

/// Button numbers start at 1, in the order of an Xbox controller: A, B, X, Y, LB, RB, Back,
/// Start, left stick, right stick.  These act like buttons too:
pub const PAD_BUTTON_UP: u32 = 20;
pub const PAD_BUTTON_DOWN: u32 = 21;
pub const PAD_BUTTON_LEFT: u32 = 22;
pub const PAD_BUTTON_RIGHT: u32 = 23;
pub const PAD_BUTTON_LEFT_TRIGGER: u32 = 26;
pub const PAD_BUTTON_RIGHT_TRIGGER: u32 = 29;

pub const MAX_GAMEPAD: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gamepad {
    /// Bit 1 is button 1.
    pub buttons: u32,
    /// Stick positions from -1.0 to 1.0, where positive y is down.
    pub left: [f32; 2],
    pub right: [f32; 2],
}

/// The game's button numbers.
const GAMEPAD_BUTTONS: [(GamepadButton, u32); 14] = [
    (GamepadButton::A, 1),
    (GamepadButton::B, 2),
    (GamepadButton::X, 3),
    (GamepadButton::Y, 4),
    (GamepadButton::LeftBumper, 5),
    (GamepadButton::RightBumper, 6),
    (GamepadButton::Back, 7),
    (GamepadButton::Start, 8),
    (GamepadButton::LeftStick, 9),
    (GamepadButton::RightStick, 10),
    (GamepadButton::DPadUp, PAD_BUTTON_UP),
    (GamepadButton::DPadDown, PAD_BUTTON_DOWN),
    (GamepadButton::DPadLeft, PAD_BUTTON_LEFT),
    (GamepadButton::DPadRight, PAD_BUTTON_RIGHT),
];

/// Who has which controller.  Players keep theirs if somebody else's is unplugged.
#[derive(Default)]
struct Gamepads {
    pads: [Option<GamepadId>; MAX_GAMEPAD],
}

impl Gamepads {
    fn read(&mut self, system: &mut nadir_platform::Platform) -> [Option<Gamepad>; MAX_GAMEPAD] {
        let mut events = vec![];
        system.poll_gamepads(&mut events);
        events.iter().for_each(|event| self.plug(event));
        self.pads.map(|pad| {
            let state = system.gamepad_state(pad?)?;
            Some(gamepad(|button| state.pressed(button), |axis| state.axis(axis)))
        })
    }

    fn plug(&mut self, event: &nadir_platform::Event) {
        match event {
            nadir_platform::Event::GamepadConnected(id) => {
                if let Some(free) = self.pads.iter_mut().find(|pad| pad.is_none()) {
                    *free = Some(*id);
                }
            }
            nadir_platform::Event::GamepadDisconnected(id) => {
                self.pads.iter_mut().filter(|pad| **pad == Some(*id)).for_each(|pad| *pad = None);
            }
            _ => {}
        }
    }
}

fn gamepad(pressed: impl Fn(GamepadButton) -> bool, axis: impl Fn(GamepadAxis) -> f32) -> Gamepad {
    let mut buttons = 0;
    for (button, number) in GAMEPAD_BUTTONS {
        buttons |= (pressed(button) as u32) << number;
    }
    buttons |= ((axis(GamepadAxis::LeftTrigger) > 0.52) as u32) << PAD_BUTTON_LEFT_TRIGGER;
    buttons |= ((axis(GamepadAxis::RightTrigger) > 0.52) as u32) << PAD_BUTTON_RIGHT_TRIGGER;
    Gamepad {
        buttons,
        left: [axis(GamepadAxis::LeftX), axis(GamepadAxis::LeftY)],
        right: [axis(GamepadAxis::RightX), axis(GamepadAxis::RightY)],
    }
}

// ---- sound

/// Gives the mixer's output to the sound card, whenever it wants more.
struct Speaker(Arc<Mutex<Mixer>>);

impl AudioRender for Speaker {
    fn render(&mut self, output: &mut [f32], _channels: u16, _sample_rate: u32) {
        let Ok(mut mixer) = self.0.lock() else { return output.fill(0.0) };
        let mut samples = [0; 512];
        for output in output.chunks_mut(samples.len()) {
            let samples = &mut samples[..output.len()];
            mixer.read(samples);
            for (output, sample) in output.iter_mut().zip(samples) {
                *output = *sample as f32 / 32768.0;
            }
        }
    }

    fn underrun(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use nadir_core::{Key, Vec2};
    use nadir_platform::Event as System;
    use std::time::Duration;

    #[test]
    fn events_are_translated() {
        let mut queue = Queue::default();
        let key = |key, pressed| System::Key { key, pressed, repeat: false };
        let button = |button, pressed| System::MouseButton { button, pressed };
        let happened = [
            key(Key::W, true),
            System::Text('w'),
            key(Key::W, false),
            key(Key::Up, true),
            key(Key::Up, false),
            key(Key::Enter, true),
            key(Key::Enter, false),
            key(Key::Numpad4, true),
            System::Text('4'),
            key(Key::Numpad4, false),
            // A slash on a Brazilian keyboard, and a letter that the game doesn't have
            System::Text('/'),
            System::Text('ç'),
            System::MouseMoved(Vec2::new(12.0, 34.0)),
            button(MouseButton::Right, true),
            button(MouseButton::Forward, true),
            System::Resized(UVec2::new(640, 480)),
        ];
        happened.into_iter().for_each(|event| queue.add(event, false));
        assert_eq!(queue.buttons_down, [false, false, true]);
        queue.add(button(MouseButton::Right, false), false);
        queue.add(System::CloseRequested, false);

        let key = |scancode, down, character| Event::Key { scancode, down, character };
        assert_eq!(
            queue.events,
            [
                key(scancode::SCANCODE_W, true, Some(b'w')),
                key(scancode::SCANCODE_W, false, None),
                key(scancode::SCANCODE_UP, true, None),
                key(scancode::SCANCODE_UP, false, None),
                key(scancode::SCANCODE_RETURN, true, Some(13)),
                key(scancode::SCANCODE_RETURN, false, None),
                key(scancode::SCANCODE_KP_4, true, None),
                key(scancode::SCANCODE_KP_4, false, None),
                Event::Typed(b'/'),
                Event::MouseMoved { x: 12.0, y: 34.0 },
                Event::MouseButton { button: 2, down: true },
                Event::Resized { w: 640, h: 480 },
                Event::MouseButton { button: 2, down: false },
                Event::Quit,
            ]
        );
    }

    #[test]
    fn caps_lock_and_stuck_shift_keys_are_ignored() {
        let mut queue = Queue::default();
        for key in [Key::RightShift, Key::A] {
            queue.add(System::Key { key, pressed: true, repeat: false }, true);
        }
        // With both of them, Windows types a small letter
        queue.add(System::Text('a'), true);
        for _ in 0..2 {
            queue.release_shift(scancode::SCANCODE_LSHIFT);
            queue.release_shift(scancode::SCANCODE_RSHIFT);
        }
        let key = |scancode, down, character| Event::Key { scancode, down, character };
        assert_eq!(
            queue.events,
            [
                key(scancode::SCANCODE_RSHIFT, true, None),
                key(scancode::SCANCODE_A, true, Some(b'A')),
                key(scancode::SCANCODE_RSHIFT, false, None),
            ]
        );
    }

    #[test]
    fn arriving_where_the_pointer_was_put_is_not_a_movement() {
        let mut queue = Queue { warped_to: Some((5, 6)), ..Queue::default() };
        queue.add(System::MouseMoved(Vec2::new(5.0, 6.0)), false);
        assert_eq!(queue.events, []);
        queue.add(System::MouseMoved(Vec2::new(5.0, 7.0)), false);
        assert_eq!(queue.events, [Event::MouseMoved { x: 5.0, y: 7.0 }]);
    }

    #[test]
    fn gamepads_are_translated() {
        let pressed = |button| matches!(button, GamepadButton::A | GamepadButton::Start | GamepadButton::DPadLeft);
        let axis = |axis| match axis {
            GamepadAxis::LeftY => -1.0,
            GamepadAxis::RightX => 0.5,
            GamepadAxis::RightTrigger => 1.0,
            _ => 0.0,
        };
        let buttons = 1 << 1 | 1 << 8 | 1 << PAD_BUTTON_LEFT | 1 << PAD_BUTTON_RIGHT_TRIGGER;
        assert_eq!(gamepad(pressed, axis), Gamepad { buttons, left: [0.0, -1.0], right: [0.5, 0.0] });
    }

    #[test]
    fn players_keep_their_gamepads() {
        let mut gamepads = Gamepads::default();
        let [a, b, c] = [1, 2, 3].map(GamepadId::from_raw);
        gamepads.plug(&System::GamepadConnected(a));
        gamepads.plug(&System::GamepadConnected(b));
        gamepads.plug(&System::GamepadDisconnected(a));
        assert_eq!(gamepads.pads, [None, Some(b), None, None]);
        gamepads.plug(&System::GamepadConnected(c));
        assert_eq!(gamepads.pads, [Some(c), Some(b), None, None]);
    }

    #[test]
    #[ignore = "plays silence for a moment"]
    fn audio_asks_for_sound() {
        let mut platform = Platform::default();
        let mixer: Arc<Mutex<Mixer>> = Arc::default();
        platform.open_audio(mixer.clone()).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        platform.audio = None;
        // Half a second, more or less
        let samples = mixer.lock().unwrap().take_time();
        assert!((5000..30000).contains(&samples), "{samples} samples");
    }

    #[test]
    #[ignore = "opens a window for a moment"]
    fn windows_can_be_reopened_and_drawn_on() {
        for (w, h) in [(320, 240), (400, 300)] {
            let mut platform = Platform::default();
            let size = platform.open_window(&WindowOptions { width: w, height: h, full_screen: false }).unwrap();
            assert!(platform.window.as_ref().unwrap().handle.is_some());
            gl::resize(size.0, size.1);
            gl::clear_color(1.0, 0.0, 0.0, 1.0);
            gl::clear(gl::COLOR_BUFFER_BIT);
            platform.swap_buffers();
            platform.warp_mouse(10, 10);
            platform.take_events();
        }
    }
}
