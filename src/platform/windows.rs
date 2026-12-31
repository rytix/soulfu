// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Everything that talks to the operating system: the window, input devices and sound output.
//!
//! Calling Windows directly would need code that the compiler can't check, and there's none of that
//! in this game.  Libraries do it: see `window.rs` and `gamepad.rs`.  `nadir-platform` is for the
//! sound, and `winsafe` for a few small questions.

use crate::platform::gamepad::{Gamepad, Gamepads, MAX_GAMEPAD};
use crate::platform::window::{Queue, Windows};
use crate::playtest;
use crate::sound::Mixer;
use nadir_platform::{AudioOutputConfig, AudioRender, AudioStream};
use std::sync::{Arc, Mutex};
use winsafe::co;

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
    /// Focus transitions aren't ordinary button releases: aiming must be cancelled.
    Focused(bool),
    /// Vertical wheel delta in lines (pixel deltas are converted by the window).
    MouseWheel(f32),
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
    windows: Option<Windows>,
    queue: Queue,
    gamepads: Option<Gamepads>,
    audio: Option<AudioStream>,
    #[cfg(test)]
    test_gpu_renderer: bool,
}

impl Platform {
    /// TRUE if the graphics card draws the next frame, and FALSE if it's only a picture in memory.
    pub(crate) fn uses_gpu_renderer(&self) -> bool {
        #[cfg(test)]
        if self.test_gpu_renderer {
            return true;
        }
        self.windows.is_some()
    }

    /// Tests can draw with the graphics card without a window.
    #[cfg(test)]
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
        if self.windows.is_none() {
            self.windows = Some(Windows::new()?);
            match Gamepads::new() {
                Ok(gamepads) => self.gamepads = Some(gamepads),
                Err(e) => crate::log!("WARNING:  Game controllers don't work...  {e}"),
            }
        }
        let windows = self.windows.as_mut().expect("it was just made");
        windows.open(options, &mut self.queue)
    }

    /// Shows the finished frame.
    pub fn swap_buffers(&mut self) -> bool {
        if let Some(windows) = &mut self.windows {
            let presented = windows.show_picture();
            // Keeps the window alive while the game is loading
            windows.pump(&mut self.queue);
            presented
        } else {
            false
        }
    }

    /// Moves the pointer to a pixel of the window.
    pub fn warp_mouse(&mut self, x: i32, y: i32) {
        if let Some(windows) = &mut self.windows {
            windows.warp_mouse(x, y, &mut self.queue);
        }
    }

    /// Takes the events since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        if playtest::active() {
            return playtest::take_events();
        }
        if let Some(windows) = &mut self.windows {
            windows.pump(&mut self.queue);
        }
        std::mem::take(&mut self.queue.events)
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
        self.gamepads.as_mut().map(Gamepads::read).unwrap_or_default()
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
    use crate::graphics::gl;
    use std::time::Duration;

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
        let mut platform = Platform::default();
        for (w, h) in [(320, 240), (400, 300)] {
            let size = platform.open_window(&WindowOptions { width: w, height: h, full_screen: false }).unwrap();
            assert_eq!(size, (w, h));
            gl::resize(size.0, size.1);
            gl::clear_color(1.0, 0.0, 0.0, 1.0);
            gl::clear(gl::COLOR_BUFFER_BIT);
            platform.swap_buffers();
            platform.warp_mouse(10, 10);
            platform.take_events();
            platform.read_gamepads();
        }
    }
}
