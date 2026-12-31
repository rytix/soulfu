// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The game's window, and what the player does in it with the keyboard and the mouse.  The library
//! `winit` talks to Windows, and `gpu.rs` draws in the window.

use crate::graphics::{gl, gpu::Screen};
use crate::platform::{scancode, scancode::*, Event, WindowOptions};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::platform::windows::{EventLoopBuilderExtWindows, WindowAttributesExtWindows};
use winit::window::{Fullscreen, Window as SystemWindow, WindowId};
use winsafe::co;

const TITLE: &str = "SoulFu";
const MIN_SIZE: PhysicalSize<u32> = PhysicalSize::new(160, 120);
/// About one frame, for when there's no monitor to wait for.
const PAUSE: Duration = Duration::from_millis(16);

/// The windows of the game.  There's one of these for the whole time, because Windows and `winit`
/// only allow that.
pub struct Windows {
    system: EventLoop<()>,
    window: Option<Window>,
}

struct Window {
    // The first one needs the second one until the end
    screen: Option<Screen>,
    system: Arc<SystemWindow>,
}

impl Windows {
    pub fn new() -> Result<Windows, String> {
        // Tests don't run on the main thread
        let system = EventLoop::builder().with_any_thread(cfg!(test)).build().map_err(|e| e.to_string())?;
        Ok(Windows { system, window: None })
    }

    /// Opens a window, instead of the one from before.  Gives its size.
    pub fn open(&mut self, options: &WindowOptions, queue: &mut Queue) -> Result<(u32, u32), String> {
        self.window = None;
        let mut handler = Handler { wanted: Some(options), opened: None, queue };
        self.system.pump_app_events(Some(Duration::ZERO), &mut handler);
        let system = Arc::new(handler.opened.ok_or("Windows didn't answer")??);
        let screen = Some(Screen::new(system.clone())?);
        let size = system.inner_size();
        self.window = Some(Window { screen, system });
        Ok((size.width.max(1), size.height.max(1)))
    }

    /// Finds out what happened since the last time.
    pub fn pump(&mut self, queue: &mut Queue) {
        let mut handler = Handler { wanted: None, opened: None, queue };
        self.system.pump_app_events(Some(Duration::ZERO), &mut handler);

        // Windows forgets to mention one of the shift keys when both were held
        for (scancode, key) in [(SCANCODE_LSHIFT, co::VK::LSHIFT), (SCANCODE_RSHIFT, co::VK::RSHIFT)] {
            if !winsafe::GetKeyState(key).0 {
                queue.key(Some(scancode), false, "", false);
            }
        }
    }

    /// Draws everything that `gl.rs` has for this frame, and shows it.
    pub fn show_picture(&mut self) -> bool {
        let Some(window) = &mut self.window else { return false };
        if window.screen.as_ref().is_some_and(Screen::is_lost) {
            // A window can only have one at a time
            window.screen = None;
        }
        let screen = window.screen.get_or_insert_with(|| {
            Screen::new(window.system.clone()).unwrap_or_else(|e| panic!("the graphics card is gone: {e}"))
        });
        let presented = gl::frame(|frame| screen.show(frame)) == Some(true);
        if !presented {
            std::thread::sleep(PAUSE);
        }
        gl::skip(false);
        presented
    }

    /// Moves the pointer to a pixel of the window.
    pub fn warp_mouse(&mut self, x: i32, y: i32, queue: &mut Queue) {
        let Some(window) = &self.window else { return };
        if window.system.set_cursor_position(PhysicalPosition::new(x, y)).is_ok() {
            queue.warped_to = Some((x, y));
        }
    }
}

/// What `winit` calls while it looks for news.
struct Handler<'a> {
    /// A window that should be opened
    wanted: Option<&'a WindowOptions>,
    opened: Option<Result<SystemWindow, String>>,
    queue: &'a mut Queue,
}

impl ApplicationHandler for Handler<'_> {
    fn new_events(&mut self, system: &ActiveEventLoop, _cause: StartCause) {
        if let Some(options) = self.wanted.take() {
            self.opened = Some(open_window(system, options).map_err(|e| e.to_string()));
        }
    }

    fn resumed(&mut self, _system: &ActiveEventLoop) {}

    fn window_event(&mut self, _system: &ActiveEventLoop, _window: WindowId, event: WindowEvent) {
        self.queue.add(event, winsafe::GetKeyState(co::VK::CAPITAL).1);
    }
}

fn open_window(system: &ActiveEventLoop, options: &WindowOptions) -> Result<SystemWindow, winit::error::OsError> {
    let attributes =
        SystemWindow::default_attributes().with_title(TITLE).with_min_inner_size(MIN_SIZE).with_drag_and_drop(false);
    let window = if options.full_screen {
        system.create_window(attributes.with_fullscreen(Some(Fullscreen::Borderless(system.primary_monitor()))))?
    } else {
        // Nobody has to see how it moves to its place
        let size = PhysicalSize::new(options.width, options.height);
        let window = system.create_window(attributes.with_inner_size(size).with_visible(false))?;
        if let Some(monitor) = system.primary_monitor() {
            window.set_outer_position(middle(monitor.position(), monitor.size(), window.outer_size()));
        }
        window.set_visible(true);
        window
    };
    // The game draws its own pointer.  Outside of the picture the usual one is still there
    window.set_cursor_visible(false);
    Ok(window)
}

/// Where a window has to be to be in the middle of a monitor.  Its upper left corner stays visible.
fn middle(
    corner: PhysicalPosition<i32>,
    monitor: PhysicalSize<u32>,
    window: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    let half = |monitor: u32, window: u32| (monitor.saturating_sub(window) / 2) as i32;
    PhysicalPosition::new(corner.x + half(monitor.width, window.width), corner.y + half(monitor.height, window.height))
}

// ---- keyboard and mouse

/// What the player did, until the game asks for it.
#[derive(Default)]
pub struct Queue {
    pub events: Vec<Event>,
    pub buttons_down: [bool; 3],
    keys_down: BTreeSet<usize>,
    modifiers: ModifiersState,
    /// Where we just put the pointer: arriving there isn't a movement.
    warped_to: Option<(i32, i32)>,
}

impl Queue {
    /// Translates something that happened in the window.
    fn add(&mut self, event: WindowEvent, caps_lock: bool) {
        match event {
            WindowEvent::CloseRequested => self.events.push(Event::Quit),
            // A minimized window has no size
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.events.push(Event::Resized { w: size.width as i32, h: size.height as i32 });
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                let down = event.state.is_pressed();
                // Keys that were already held when the window got the focus are for somebody else
                if !(is_synthetic && down) {
                    self.key(scancode_of(event.physical_key), down, event.text.as_deref().unwrap_or(""), caps_lock);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.warped_to.take() != Some((position.x as i32, position.y as i32)) {
                    self.events.push(Event::MouseMoved { x: position.x as f32, y: position.y as f32 });
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => 0,
                    MouseButton::Middle => 1,
                    MouseButton::Right => 2,
                    _ => return,
                };
                self.button(button, state.is_pressed());
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    self.release_everything();
                }
                self.events.push(Event::Focused(focused));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 80.0) as f32,
                };
                if lines.is_finite() {
                    self.events.push(Event::MouseWheel(lines.clamp(-8.0, 8.0)));
                }
            }
            _ => {}
        }
    }

    /// A key went down, is still held, or went up.  Those that the game doesn't know can only type.
    fn key(&mut self, scancode: Option<usize>, down: bool, text: &str, caps_lock: bool) {
        if !down {
            // Nobody cares about a key that was pressed somewhere else
            if let Some(scancode) = scancode.filter(|scancode| self.keys_down.remove(scancode)) {
                self.events.push(Event::Key { scancode, down, character: None });
            } else if scancode == Some(SCANCODE_PRINTSCREEN) {
                // Windows keeps the first half of this one for itself
                self.events.extend([true, false].map(|down| Event::Key {
                    scancode: SCANCODE_PRINTSCREEN,
                    down,
                    character: None,
                }));
            }
            return;
        }
        let mut typed = self.typed(text, caps_lock).into_iter();
        if let Some(scancode) = scancode {
            self.keys_down.insert(scancode);
            let character = match scancode {
                SCANCODE_RETURN => Some(13),
                SCANCODE_BACKSPACE => Some(8),
                SCANCODE_DELETE => Some(127),
                // The number keypad doesn't type into the game
                SCANCODE_KP_FIRST..=SCANCODE_KP_LAST => {
                    typed = vec![].into_iter();
                    None
                }
                _ => typed.next(),
            };
            self.events.push(Event::Key { scancode, down, character });
        }
        self.events.extend(typed.map(Event::Typed));
    }

    /// The characters of a key that the game can use.
    fn typed(&self, text: &str, caps_lock: bool) -> Vec<u8> {
        // Control and alt are for shortcuts, but both of them together are the Alt Gr key
        if self.modifiers.control_key() != self.modifiers.alt_key() || self.modifiers.super_key() {
            return vec![];
        }
        let characters = text.chars().filter(|character| (' '..='~').contains(character)).map(|c| c as u8);
        // Caps lock never did anything
        characters.map(|c| if caps_lock && c.is_ascii_alphabetic() { c ^ 32 } else { c }).collect()
    }

    fn button(&mut self, button: usize, down: bool) {
        if std::mem::replace(&mut self.buttons_down[button], down) != down {
            self.events.push(Event::MouseButton { button, down });
        }
    }

    /// Another window has the focus now, and we won't see when they go up.
    fn release_everything(&mut self) {
        for scancode in std::mem::take(&mut self.keys_down) {
            self.events.push(Event::Key { scancode, down: false, character: None });
        }
        (0..self.buttons_down.len()).for_each(|button| self.button(button, false));
    }
}

/// The game's number of a key, which depends on its place and not on what's written on it.
fn scancode_of(key: PhysicalKey) -> Option<usize> {
    use KeyCode::*;
    let PhysicalKey::Code(key) = key else { return None };
    /// Keys whose numbers follow each other
    const ROWS: [(usize, &[KeyCode]); 5] = [
        (scancode::SCANCODE_A, &[KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM]),
        (scancode::SCANCODE_N, &[KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ]),
        (scancode::SCANCODE_1, &[Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0]),
        (scancode::SCANCODE_F1, &[F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12]),
        (scancode::SCANCODE_F13, &[F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24]),
    ];
    let in_row = ROWS.iter().find_map(|(first, keys)| Some(first + keys.iter().position(|other| *other == key)?));
    if in_row.is_some() {
        return in_row;
    }
    Some(match key {
        Enter => SCANCODE_RETURN,
        Escape => SCANCODE_ESCAPE,
        Backspace => SCANCODE_BACKSPACE,
        Tab => SCANCODE_TAB,
        Space => SCANCODE_SPACE,
        Minus => SCANCODE_MINUS,
        Equal => SCANCODE_EQUALS,
        BracketLeft => SCANCODE_LEFTBRACKET,
        BracketRight => SCANCODE_RIGHTBRACKET,
        Backslash => SCANCODE_BACKSLASH,
        Semicolon => SCANCODE_SEMICOLON,
        Quote => SCANCODE_APOSTROPHE,
        Backquote => SCANCODE_GRAVE,
        Comma => SCANCODE_COMMA,
        Period => SCANCODE_PERIOD,
        Slash => SCANCODE_SLASH,
        CapsLock => SCANCODE_CAPSLOCK,
        PrintScreen => SCANCODE_PRINTSCREEN,
        ScrollLock => SCANCODE_SCROLLLOCK,
        Pause => SCANCODE_PAUSE,
        Insert => SCANCODE_INSERT,
        Home => SCANCODE_HOME,
        PageUp => SCANCODE_PAGEUP,
        Delete => SCANCODE_DELETE,
        End => SCANCODE_END,
        PageDown => SCANCODE_PAGEDOWN,
        ArrowRight => SCANCODE_RIGHT,
        ArrowLeft => SCANCODE_LEFT,
        ArrowDown => SCANCODE_DOWN,
        ArrowUp => SCANCODE_UP,
        NumLock => SCANCODE_NUMLOCK,
        NumpadDivide => SCANCODE_KP_DIVIDE,
        NumpadMultiply => SCANCODE_KP_MULTIPLY,
        NumpadSubtract => SCANCODE_KP_MINUS,
        NumpadAdd => SCANCODE_KP_PLUS,
        NumpadEnter => SCANCODE_KP_ENTER,
        Numpad1 => SCANCODE_KP_1,
        Numpad2 => SCANCODE_KP_2,
        Numpad3 => SCANCODE_KP_3,
        Numpad4 => SCANCODE_KP_4,
        Numpad5 => SCANCODE_KP_5,
        Numpad6 => SCANCODE_KP_6,
        Numpad7 => SCANCODE_KP_7,
        Numpad8 => SCANCODE_KP_8,
        Numpad9 => SCANCODE_KP_9,
        Numpad0 => SCANCODE_KP_0,
        NumpadDecimal => SCANCODE_KP_PERIOD,
        NumpadEqual => SCANCODE_KP_EQUALS,
        IntlBackslash => SCANCODE_NONUSBACKSLASH,
        ContextMenu => SCANCODE_APPLICATION,
        ControlLeft => SCANCODE_LCTRL,
        ShiftLeft => SCANCODE_LSHIFT,
        AltLeft => SCANCODE_LALT,
        SuperLeft => SCANCODE_LGUI,
        ControlRight => SCANCODE_RCTRL,
        ShiftRight => SCANCODE_RSHIFT,
        AltRight => SCANCODE_RALT,
        SuperRight => SCANCODE_RGUI,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::event::{DeviceId, ElementState};

    fn key(scancode: usize, down: bool, character: Option<u8>) -> Event {
        Event::Key { scancode, down, character }
    }

    fn moved(x: f64, y: f64) -> WindowEvent {
        WindowEvent::CursorMoved { device_id: DeviceId::dummy(), position: PhysicalPosition::new(x, y) }
    }

    fn click(button: MouseButton, down: bool) -> WindowEvent {
        let state = if down { ElementState::Pressed } else { ElementState::Released };
        WindowEvent::MouseInput { device_id: DeviceId::dummy(), state, button }
    }

    #[test]
    fn events_are_translated() {
        let mut queue = Queue::default();
        let happened = [
            moved(12.0, 34.0),
            click(MouseButton::Right, true),
            click(MouseButton::Forward, true),
            WindowEvent::Resized(PhysicalSize::new(640, 480)),
            WindowEvent::Resized(PhysicalSize::new(0, 0)),
        ];
        happened.into_iter().for_each(|event| queue.add(event, false));
        assert_eq!(queue.buttons_down, [false, false, true]);
        queue.add(click(MouseButton::Right, false), false);
        queue.add(WindowEvent::CloseRequested, false);
        assert_eq!(
            queue.events,
            [
                Event::MouseMoved { x: 12.0, y: 34.0 },
                Event::MouseButton { button: 2, down: true },
                Event::Resized { w: 640, h: 480 },
                Event::MouseButton { button: 2, down: false },
                Event::Quit,
            ]
        );
    }

    #[test]
    fn keys_bring_what_they_type() {
        let mut queue = Queue::default();
        for (scancode, text) in [
            (Some(SCANCODE_W), "w"),
            (Some(SCANCODE_UP), ""),
            (Some(SCANCODE_RETURN), "\r"),
            (Some(SCANCODE_KP_4), "4"),
            // A slash on a Brazilian keyboard, and a letter that the game doesn't have
            (None, "/"),
            (Some(SCANCODE_SEMICOLON), "ç"),
            // An accent that doesn't go with the letter after it
            (Some(SCANCODE_S), "~s"),
        ] {
            queue.key(scancode, true, text, false);
            queue.key(scancode, false, "", false);
        }
        assert_eq!(
            queue.events,
            [
                key(SCANCODE_W, true, Some(b'w')),
                key(SCANCODE_W, false, None),
                key(SCANCODE_UP, true, None),
                key(SCANCODE_UP, false, None),
                key(SCANCODE_RETURN, true, Some(13)),
                key(SCANCODE_RETURN, false, None),
                key(SCANCODE_KP_4, true, None),
                key(SCANCODE_KP_4, false, None),
                Event::Typed(b'/'),
                key(SCANCODE_SEMICOLON, true, None),
                key(SCANCODE_SEMICOLON, false, None),
                key(SCANCODE_S, true, Some(b'~')),
                Event::Typed(b's'),
                key(SCANCODE_S, false, None),
            ]
        );
    }

    #[test]
    fn shortcuts_type_nothing() {
        let (control, alt) = (ModifiersState::CONTROL, ModifiersState::ALT);
        for (modifiers, character) in [
            (control, None),
            (alt, None),
            (ModifiersState::SUPER, None),
            (ModifiersState::SHIFT, Some(b'q')),
            (control | alt, Some(b'q')),
        ] {
            let mut queue = Queue { modifiers, ..Queue::default() };
            queue.key(Some(SCANCODE_Q), true, "q", false);
            assert_eq!(queue.events, [key(SCANCODE_Q, true, character)], "{modifiers:?}");
        }
    }

    #[test]
    fn caps_lock_and_keys_from_somewhere_else_are_ignored() {
        let mut queue = Queue::default();
        queue.key(Some(SCANCODE_RSHIFT), true, "", true);
        // With both of them, Windows types a small letter
        queue.key(Some(SCANCODE_A), true, "a", true);
        for scancode in [SCANCODE_LSHIFT, SCANCODE_RSHIFT, SCANCODE_RSHIFT] {
            queue.key(Some(scancode), false, "", false);
        }
        assert_eq!(
            queue.events,
            [key(SCANCODE_RSHIFT, true, None), key(SCANCODE_A, true, Some(b'A')), key(SCANCODE_RSHIFT, false, None)]
        );
    }

    #[test]
    fn nothing_stays_pressed_without_the_focus() {
        let mut queue = Queue::default();
        queue.key(Some(SCANCODE_W), true, "w", false);
        queue.add(click(MouseButton::Left, true), false);
        queue.events.clear();
        queue.add(WindowEvent::Focused(false), false);
        let released = [key(SCANCODE_W, false, None), Event::MouseButton { button: 0, down: false }, Event::Focused(false)];
        assert_eq!(queue.events, released);
        // They went up in the other window
        queue.key(Some(SCANCODE_W), false, "", false);
        queue.add(click(MouseButton::Left, false), false);
        assert_eq!(queue.events, released);
    }

    #[test]
    fn print_screen_only_goes_up() {
        let mut queue = Queue::default();
        queue.key(Some(SCANCODE_PRINTSCREEN), false, "", false);
        assert_eq!(queue.events, [true, false].map(|down| key(SCANCODE_PRINTSCREEN, down, None)));
    }

    #[test]
    fn arriving_where_the_pointer_was_put_is_not_a_movement() {
        let mut queue = Queue { warped_to: Some((5, 6)), ..Queue::default() };
        queue.add(moved(5.0, 6.0), false);
        assert_eq!(queue.events, []);
        queue.add(moved(5.0, 7.0), false);
        assert_eq!(queue.events, [Event::MouseMoved { x: 5.0, y: 7.0 }]);
    }

    #[test]
    fn keys_have_the_numbers_of_usb_keyboards() {
        for (key, scancode) in [
            (KeyCode::KeyA, 4),
            (KeyCode::KeyM, 16),
            (KeyCode::KeyN, 17),
            (KeyCode::KeyZ, 29),
            (KeyCode::Digit0, 39),
            (KeyCode::F12, 69),
            (KeyCode::F24, 115),
            (KeyCode::ArrowUp, 82),
            (KeyCode::SuperRight, 231),
        ] {
            assert_eq!(scancode_of(PhysicalKey::Code(key)), Some(scancode), "{key:?}");
        }
        assert_eq!(scancode_of(PhysicalKey::Code(KeyCode::MediaStop)), None);
    }

    #[test]
    fn windows_are_in_the_middle() {
        let place =
            |w, h| middle(PhysicalPosition::new(100, 0), PhysicalSize::new(1920, 1080), PhysicalSize::new(w, h));
        assert_eq!(place(920, 80), PhysicalPosition::new(600, 500));
        assert_eq!(place(4000, 1080), PhysicalPosition::new(100, 0));
    }
}
