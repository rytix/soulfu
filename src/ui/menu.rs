// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Keyboards and gamepads in menus.
//!
//! Each window tells who can use what it draws: everybody, or one of the local players.  Each of them has a
//! [`Focus`], which goes over the buttons and lists of all their windows.  Who is in a menu doesn't move their
//! character with the same buttons.  The mouse still works everywhere.
//!
//! On gamepads A confirms, B goes back, LB and RB go to other windows, and Start opens the menu.

use super::focus::{slide, stick, Action, Actions, First, Focus, Held, Kind, Look, Widget};
use super::hints::Needs;
use super::letters::{Letters, ENTER};
use crate::prelude::*;

const PLAYERS: usize = MAX_LOCAL_PLAYER as usize;
/// The focus for the menus that aren't for one player only.
const EVERYBODY: usize = PLAYERS;

/// The buttons of gamepads that always mean the same in menus.
const PAD_A: usize = 1;
const PAD_B: usize = 2;
const PAD_X: usize = 3;
const PAD_Y: usize = 4;
const PAD_LB: usize = 5;
const PAD_RB: usize = 6;
const PAD_BACK: usize = 7;
const PAD_START: usize = 8;

/// Where actions come from.
#[derive(Clone, Copy, PartialEq)]
enum Source {
    Pad(usize),
    /// Arrows, enter, escape and so on, for whoever has a keyboard
    Keyboard,
    /// The keys that a player with a keyboard has for playing
    Keys(usize),
}

const SOURCES: usize = PLAYERS * 2 + 1;

impl Source {
    fn nth(number: usize) -> Source {
        match number {
            0 => Source::Keyboard,
            i if i <= PLAYERS => Source::Pad(i - 1),
            i => Source::Keys(i - 1 - PLAYERS),
        }
    }
}

/// What somebody used the last time.
#[derive(Clone, Copy, Default, PartialEq)]
enum Device {
    #[default]
    Mouse,
    Keyboard,
    Pad,
}

#[derive(Default)]
struct User {
    focus: Focus,
    device: Device,
    held: Actions,
    /// What scripts have asked for in this frame
    asked: Actions,
    /// A list that is open, and the option that the focus is on
    list: Option<(Widget, i32)>,
}

impl User {
    /// The first press of somebody who used the mouse only shows where the focus is.
    fn wake(&mut self, actions: Actions, device: Device) -> Actions {
        let was_asleep = std::mem::replace(&mut self.device, device) == Device::Mouse;
        if was_asleep {
            actions.only([Action::Back, Action::Menu])
        } else {
            actions
        }
    }
}

/// What happens to the widget that a script is drawing.
#[derive(Clone, Copy, Default)]
pub struct Touch {
    /// There's a question in front of it
    pub is_covered: bool,
    /// The focus is on it, and everybody can see that
    pub is_focused: bool,
}

#[derive(Default)]
pub struct MenuState {
    held: [Held; SOURCES],
    /// Who had each source in the last frame
    owners: [Option<usize>; SOURCES],
    // Remember which physical pad confirmed a pre-game global menu.
    // A sole joystick player follows that pad when starting a new game.
    start_pad: Option<usize>,
    users: [User; PLAYERS + 1],
    /// A script waits for any button
    is_ignored: bool,

    // What the script of the current window said about its widgets
    user: Option<usize>,
    layer: u8,
    first: First,
    /// What happens to the last thing that it drew
    touch: Touch,

    /// Who writes with the letters on the screen
    writer: Option<usize>,
    /// The player whose part of the screen the letters are in, if there is one
    writer_view: Option<usize>,
    letters: Letters,

    /// There's a picture behind the menus, while there's no game
    pub has_backdrop: bool,
}

impl MenuState {
    /// Whether the character of a player has to wait, because the player is in a menu.
    pub fn is_busy(&self, player: usize) -> bool {
        self.is_open() || self.users[player].focus.is_used()
    }

    /// Whether there's a menu for everybody.
    pub fn is_open(&self) -> bool {
        self.users[EVERYBODY].focus.is_used()
    }

    /// A script waits for any button, so none of them means something else.
    pub fn is_ignored(&self) -> bool {
        self.is_ignored
    }

    /// What the menus of a player, or those for everybody, wait for.
    pub fn needs(&self, player: Option<usize>, is_somebody_writing: bool) -> Needs {
        let number = player.unwrap_or(EVERYBODY);
        let user = &self.users[number];
        Needs {
            has_widgets: user.focus.is_used(),
            asked: user.asked,
            has_more_windows: user.focus.has_more_windows(),
            has_pad: user.device == Device::Pad,
            is_writing: is_somebody_writing && (player.is_none() || self.writer == Some(number)),
            has_letters: self.writer == Some(number),
        }
    }

    /// Before the script of a window draws it.
    fn begin_window(&mut self, is_playing: bool) {
        // While playing, windows have to tell that they're for more than the mouse
        self.user = (!is_playing).then_some(EVERYBODY);
        (self.layer, self.first, self.touch) = (0, First::No, Touch::default());
    }

    fn current(&mut self) -> Option<&mut User> {
        self.user.map(|user| &mut self.users[user])
    }

    /// Uses an action, if it happens to the current widget.
    fn take(&mut self, touch: Touch, action: Action) -> bool {
        touch.is_focused && self.current().is_some_and(|user| user.focus.actions.take(action))
    }
}

impl Game {
    /// Runs the scripts of all windows, which draw them and see what was clicked.
    pub fn windows_update(&mut self) {
        self.menu_begin_frame();
        self.object.promotion_count = 0;
        let mut i: i32 = 0;
        while i < self.object.main_used_window_count as i32 {
            let window = Window::nth(self.object.main_window_order[i as usize] as u32);
            self.object.main_window_poof_count = 0;
            self.script.window3d_order = MAX_WINDOW as u8 - i as u8;
            self.menu.begin_window(self.engine.play_game_active);
            let script = self.object.main_window_script_start[window.number() as usize];
            self.fast_run_script(script, FAST_FUNCTION_REFRESH, window.ptr());
            self.end_window_view();
            if DEVTOOL && self.script.current_object_data != window.ptr() {
                self.mem.set_str(DEBUG_STRING, "Window current object corrupted...");
                log!("ERROR:  Window current object corrupted...");
            }
            i += 1 - self.object.main_window_poof_count as i32;
        }
        for i in 0..self.object.promotion_count as usize {
            self.promote_window(self.object.promotion_buffer[i] as i32);
        }
        if let Some(window) = self.object.demoted_window.take() {
            self.demote_window(window);
        }
        self.menu_end_frame();
    }

    /// The first event poll after loading can contain keys or pad buttons
    /// already held down. Use the existing held-until-release menu guard.
    pub(crate) fn ignore_startup_menu_input(&mut self) {
        self.menu.is_ignored = true;
    }
    // ---- who does what

    fn menu_begin_frame(&mut self) {
        let mut actions = [Actions::NONE; PLAYERS + 1];
        let mut devices = [None; PLAYERS + 1];
        let is_ignored = std::mem::take(&mut self.menu.is_ignored);
        for user in &mut self.menu.users {
            (user.held, user.asked) = (Actions::NONE, Actions::NONE);
        }
        for number in 0..SOURCES {
            let source = Source::nth(number);
            let (held, pressed) = self.source_actions(source);
            let owner = self.source_owner(source);
            if std::mem::replace(&mut self.menu.owners[number], owner) != owner {
                // This was meant for the menu that isn't there anymore, or for the character
                self.menu.held[number].ignore();
            }
            let happens = self.menu.held[number].update(held, pressed, ticks());
            let is_writing = !matches!(source, Source::Pad(_)) && self.input.input_active > 0;
            if is_writing || is_ignored {
                self.menu.held[number].ignore();
                continue;
            }
            let Some(owner) = owner else { continue };
            if !self.engine.play_game_active && owner == EVERYBODY && happens.has(Action::Confirm) {
                self.menu.start_pad = match source {
                    Source::Pad(pad) => Some(pad),
                    _ => None,
                };
            }
            actions[owner] = actions[owner].and(happens);
            self.menu.users[owner].held = self.menu.users[owner].held.and(self.menu.held[number].held());
            if !happens.is_empty() {
                devices[owner] = Some(if matches!(source, Source::Pad(_)) { Device::Pad } else { Device::Keyboard });
            }
        }

        for number in 0..=PLAYERS {
            let user = &mut self.menu.users[number];
            let is_player_with_pad = number < PLAYERS && self.input.player_device_type[number] > PLAYER_DEVICE_KEYBOARD;
            if is_player_with_pad {
                user.device = Device::Pad;
            }
            let mut happens = actions[number];
            let opens_menu = number == EVERYBODY && happens.has(Action::Menu);
            if let Some(device) = devices[number] {
                happens = user.wake(happens, device);
                if user.focus.is_used() || opens_menu {
                    self.input.mouse_alpha = 0;
                    self.input.mouse_idle_timer = u16::MAX;
                }
                // Something for everybody may open next, such as a book from a bag
                self.menu.users[EVERYBODY].device = device;
            }
            if self.menu.writer == Some(number) && happens.take(Action::Back) {
                // That's for the letters, and the window stays open
                self.input_write_key_buffer(ENTER);
            }
            let user = &mut self.menu.users[number];
            let window = user.focus.window();
            if user.focus.begin_frame(happens) {
                user.list = None;
                for (held, owner) in self.menu.held.iter_mut().zip(self.menu.owners) {
                    if owner == Some(number) {
                        held.ignore();
                    }
                }
            }
            let user = &self.menu.users[number];
            if let Some(now) = user.focus.window().filter(|now| Some(*now) != window && user.device != Device::Mouse) {
                if let Some(window) = Window::from_ptr(now) {
                    self.promote_window(window.number() as i32);
                }
            }
        }
    }

    /// Who gets what comes from a source now.
    fn source_owner(&self, source: Source) -> Option<usize> {
        let is_for_all = !self.engine.play_game_active || self.menu.is_open();
        let has = |player: usize, device: usize| self.input.player_device_type[player] as usize == device;
        let is_in_menu = |player: &usize| self.menu.users[*player].focus.is_used();
        const KEYBOARD: usize = PLAYER_DEVICE_KEYBOARD as usize;
        match source {
            Source::Keys(player) if !has(player, KEYBOARD) || !is_in_menu(&player) => None,
            Source::Keys(player) => Some(player),
            _ if is_for_all => Some(EVERYBODY),
            Source::Keyboard => {
                (0..PLAYERS).find(|player| has(*player, KEYBOARD) && is_in_menu(player)).or(Some(EVERYBODY))
            }
            Source::Pad(pad) => {
                let joystick = PLAYER_DEVICE_JOYSTICK_1 as usize + pad;
                (0..PLAYERS).find(|player| has(*player, joystick) && is_in_menu(player)).or(Some(EVERYBODY))
            }
        }
    }

    /// What is held there, and what was just pressed.
    fn source_actions(&self, source: Source) -> (Actions, Actions) {
        match source {
            Source::Keyboard => {
                let keys = |keys: &[bool]| {
                    let mut actions = Actions::NONE;
                    for (action, key) in KEYBOARD_ACTIONS {
                        actions.set(action, keys[key]);
                    }
                    actions
                };
                (keys(&self.input.key_down), keys(&self.input.key_pressed))
            }
            Source::Keys(player) => {
                let mut buttons = self.input.effective_bindings(player);
                if self.input.mouse_keyboard_profile[player] {
                    buttons[0] = SCANCODE_RETURN as u16;
                    buttons[1] = SCANCODE_ESCAPE as u16;
                }
                let keys = |keys: &[bool]| {
                    let mut actions = Actions::NONE;
                    for (action, button) in PLAYER_ACTIONS {
                        actions.set(action, keys[(buttons[button as usize] % MAX_KEY) as usize]);
                    }
                    actions
                };
                (keys(&self.input.key_down), keys(&self.input.key_pressed))
            }
            Source::Pad(pad) => {
                let list = self.pad_actions(pad);
                let buttons = |buttons: &[bool]| {
                    let mut actions = Actions::NONE;
                    for (action, button) in &list {
                        actions.set(*action, buttons[*button]);
                    }
                    actions
                };
                let [x, y, ..] = self.input.joystick_position_xy[pad];
                let number = 1 + pad;
                let tilted = stick([x, y], self.menu.held[number].held());
                (
                    buttons(&self.input.joystick_button_down[pad]).and(tilted),
                    buttons(&self.input.joystick_button_pressed[pad]),
                )
            }
        }
    }

    /// Delivers a menu action to a known widget without a physical controller.
    #[cfg(test)]
    pub(crate) fn action_at_widget_for_test(&mut self, player: usize, window: Ptr, item: u16, action: Action) -> bool {
        self.menu.begin_window(true);
        let user = &mut self.menu.users[player];
        user.device = Device::Pad;
        user.focus.begin_frame(Actions::NONE);
        if !user.focus.go_to(window, item) {
            return false;
        }
        user.focus.actions = Actions::from([action]);
        true
    }

    #[cfg(test)]
    pub(crate) fn focused_item_for_test(&self, player: usize, window: Ptr) -> Option<u16> {
        self.menu.users[player].focus.item_in(window)
    }

    #[cfg(test)]
    pub(crate) fn widget_area_for_test(&self, player: usize, window: Ptr, item: u16) -> Option<[f32; 4]> {
        self.menu.users[player].focus.widget_area_for_test(window, item)
    }

    /// What the buttons of a gamepad mean.  Those that a player uses for something else are left out.
    fn pad_actions(&self, pad: usize) -> Vec<(Action, usize)> {
        let player = self.input.player_device_type.iter().position(|device| *device as usize == pad + 2);
        let buttons: &[u16] = player.map_or(&[], |player| &self.input.player_device_button[player]);
        let is_items = |button: usize| buttons.get(PLAYER_DEVICE_BUTTON_ITEMS) == Some(&(button as u16));
        let is_used = |button: usize| buttons.contains(&(button as u16));
        let mut list = vec![(Action::Confirm, PAD_A), (Action::ButtonX, PAD_X), (Action::ButtonY, PAD_Y)];
        let ways = [(Action::Up, 20), (Action::Down, 21), (Action::Left, 22), (Action::Right, 23)];
        let others = [(Action::Back, PAD_B), (Action::Previous, PAD_LB), (Action::Next, PAD_RB)];
        list.extend(ways.into_iter().chain(others).filter(|(_, button)| !is_items(*button)));
        for button in [PAD_START, PAD_BACK].into_iter().filter(|button| !is_used(*button)) {
            list.extend([(Action::Menu, button), (Action::Back, button)]);
        }
        list
    }

    // ---- the widgets

    /// Tells the focus about something that can be picked, which is the current item of the current window.
    pub fn menu_widget(&mut self, kind: Kind, [x, y]: [f32; 2], [other_x, other_y]: [f32; 2]) -> Touch {
        let area = [x.min(other_x), y.min(other_y), x.max(other_x), y.max(other_y)];
        self.menu.touch = Touch::default();
        let Some(user) = self.menu.user else { return Touch::default() };
        if area[0] == area[2] || area[1] == area[3] {
            return Touch::default();
        }
        let window = self.current_window();
        let widget = Widget {
            window: window.ptr(),
            script: self.object.main_window_script_start[window.number() as usize],
            item: self.script.current_object_item,
            kind,
            layer: self.menu.layer,
            first: std::mem::take(&mut self.menu.first),
            view: self.split.shown,
            origin: [self.mem.get(window.x()), self.mem.get(window.y())],
            area,
        };
        let user = &mut self.menu.users[user];
        let look = user.focus.add(widget);
        self.menu.touch = Touch {
            is_covered: look == Look::Covered,
            is_focused: look == Look::Focused && user.device != Device::Mouse,
        };
        self.menu.touch
    }

    pub fn menu_confirm(&mut self, touch: Touch) -> bool {
        self.menu.take(touch, Action::Confirm)
    }

    /// Moves a slider that goes from 0 to 255.
    pub fn menu_slide(&mut self, touch: Touch, is_horizontal: bool, position: i32) -> i32 {
        let [less, more] = if is_horizontal { [Action::Left, Action::Right] } else { [Action::Up, Action::Down] };
        let steps = self.menu.take(touch, more) as i32 - self.menu.take(touch, less) as i32;
        if steps == 0 {
            position
        } else {
            slide(position, steps)
        }
    }

    /// Opens a list, or goes through the one that is open.
    pub fn menu_list(&mut self, touch: Touch, selected: i32, options: i32) -> ListTouch {
        if !touch.is_focused {
            return ListTouch::Nothing;
        }
        let is_confirmed = self.menu.take(touch, Action::Confirm);
        let Some(user) = self.menu.current() else { return ListTouch::Nothing };
        let Some(place) = user.focus.place() else { return ListTouch::Nothing };
        let Some((_, option)) = user.list.filter(|(widget, _)| widget.is_same(&place)) else {
            user.list = is_confirmed.then_some((place, selected.min(options - 1)));
            user.focus.is_held = is_confirmed;
            return if is_confirmed { ListTouch::Open(selected) } else { ListTouch::Nothing };
        };
        if is_confirmed || user.focus.actions.take(Action::Back) {
            user.list = None;
            return ListTouch::Closed(is_confirmed.then_some(option));
        }
        let steps = user.focus.actions.take(Action::Down) as i32 - user.focus.actions.take(Action::Up) as i32;
        let option = (option + steps).rem_euclid(options);
        user.list = Some((place, option));
        user.focus.is_held = true;
        ListTouch::Open(option)
    }

    /// Somebody wants to write in the current text.  Without a keyboard there are letters on the screen.
    pub fn menu_write(&mut self) {
        self.menu.writer = self.menu.user.filter(|user| self.menu.users[*user].device == Device::Pad);
        self.menu.writer_view = self.split.shown;
        self.menu.letters = Letters::default();
    }

    /// Shows the letters to who writes without a keyboard.
    fn menu_letters(&mut self) {
        let Some(user) = self.menu.writer else { return };
        let window = self.input.last_input_object;
        if self.input.input_active == 0 || window == NULL {
            self.menu.writer = None;
            return;
        }
        let mut letters = std::mem::take(&mut self.menu.letters);
        let mut focus = std::mem::take(&mut self.menu.users[user].focus);
        self.enter_window_view(self.menu.writer_view);
        if let Some(letter) = self.letters_update(&mut letters, &mut focus, window) {
            self.input_write_key_buffer(letter);
        }
        self.enter_window_view(None);
        (self.menu.letters, self.menu.users[user].focus) = (letters, focus);
    }

    /// Where the alternate text of a button goes when no mouse is over it.
    pub fn menu_text_place(&self) -> Option<[f32; 2]> {
        let user = self.menu.users.iter().find(|user| user.device != Device::Mouse && user.focus.place().is_some())?;
        user.focus.place().map(|widget| self.place_on_screen(widget.view, [widget.area[0], widget.area[3]]))
    }

    // ---- the end of the frame

    fn menu_end_frame(&mut self) {
        self.menu_letters();
        let has_moved = (self.input.mouse_x, self.input.mouse_y) != (self.input.mouse_last_x, self.input.mouse_last_y);

        let (window, item) = (self.input.mouse_current_object, self.input.mouse_current_item);
        let is_open = self.menu.is_open();
        if !self.engine.play_game_active && (has_moved || self.input.mouse_pressed[BUTTON0]) {
            self.menu.start_pad = None;
        }
        // WMAIN's painted atlas buttons already turn red when focused.
        // Keep the focus brackets for inventory and other widgets that need them.
        let main_index = self.sdf_find_filetype("WMAIN", SDF_FILE_IS_RUN);
        let main_script = if main_index != NULL && self.sdf_find_filetype("KUTRIM", SDF_FILE_IS_RGB) != NULL {
            self.sdf_index_get_data(main_index)
        } else {
            NULL
        };
        for number in 0..=PLAYERS {
            let user = &mut self.menu.users[number];
            if has_moved && user.focus.go_to(window, item) || has_moved && number == EVERYBODY {
                user.device = Device::Mouse;
            }
            // Players can't do anything in their own windows behind one for everybody
            let is_waiting = is_open && number != EVERYBODY;
            if user.device != Device::Mouse && user.list.is_none() && !is_waiting {
                if let Some(widget) = user.focus.place() {
                    if main_script == NULL || widget.script != main_script {
                        self.enter_window_view(widget.view);
                        self.draw_focus(widget.area);
                        self.enter_window_view(None);
                    }
                }
            }
        }
    }

    /// A physical controller that confirmed the menu starts the only joystick
    /// player, rather than an unrelated pad from Windows' enumeration order.
    /// This never changes keyboard assignments, multiplayer ownership or saves.
    pub(crate) fn bind_solo_start_pad(&mut self) {
        let Some(pad) = self.menu.start_pad.take() else { return };
        if self.input.mouse_pressed[BUTTON0] || pad >= PLAYERS {
            return;
        }
        let Some(player) = solo_joystick_player(&self.input.player_device_type) else { return };
        let device = PLAYER_DEVICE_JOYSTICK_1 as usize + pad;
        if device as i32 - 1 <= self.input.num_joystick
            && self.input.player_device_type[player] as usize != device
            && self.set_player_device(player as i32, PLAYER_DEVICE_TYPE, device as i32)
        {
            log!("INFO:   Solo player {} uses the controller that confirmed the menu: Joystick {}", player + 1, pad + 1);
        }
    }

    /// A frame around the widget with the focus.
    fn draw_focus(&mut self, area: [f32; 4]) {
        super::theme::focus(area);
    }
}

fn solo_joystick_player(devices: &[u8; PLAYERS]) -> Option<usize> {
    let mut active = devices.iter().enumerate().filter(|&(_, device)| *device != PLAYER_DEVICE_NONE);
    let (player, device) = active.next()?;
    (*device >= PLAYER_DEVICE_JOYSTICK_1 && active.next().is_none()).then_some(player)
}

#[cfg(test)]
#[test]
fn solo_pad_assignment_preserves_keyboard_and_multiplayer() {
    assert_eq!(solo_joystick_player(&[2, 0, 0, 0]), Some(0));
    assert_eq!(solo_joystick_player(&[0, 0, 3, 0]), Some(2));
    assert_eq!(solo_joystick_player(&[1, 0, 0, 0]), None);
    assert_eq!(solo_joystick_player(&[2, 3, 0, 0]), None);
    assert_eq!(solo_joystick_player(&[1, 2, 0, 0]), None);
    assert_eq!(solo_joystick_player(&[0, 0, 0, 0]), None);
}

/// What happens to a list.
pub enum ListTouch {
    Nothing,
    /// The option that would be picked now
    Open(i32),
    /// The option that was picked, if any
    Closed(Option<i32>),
}

const KEYBOARD_ACTIONS: [(Action, usize); 12] = [
    (Action::Up, SCANCODE_UP),
    (Action::Down, SCANCODE_DOWN),
    (Action::Left, SCANCODE_LEFT),
    (Action::Right, SCANCODE_RIGHT),
    (Action::Confirm, SCANCODE_RETURN),
    (Action::Confirm, SCANCODE_KP_ENTER),
    (Action::Back, SCANCODE_ESCAPE),
    (Action::Menu, SCANCODE_ESCAPE),
    (Action::Back, SCANCODE_BACKSPACE),
    (Action::Previous, SCANCODE_PAGEUP),
    (Action::Next, SCANCODE_PAGEDOWN),
    (Action::Next, SCANCODE_TAB),
];

/// While the inventory is open, the keys for playing work there.
const PLAYER_ACTIONS: [(Action, i32); 8] = [
    (Action::Up, PLAYER_DEVICE_BUTTON_MOVE_UP as i32),
    (Action::Down, PLAYER_DEVICE_BUTTON_MOVE_DOWN as i32),
    (Action::Left, PLAYER_DEVICE_BUTTON_MOVE_LEFT as i32),
    (Action::Right, PLAYER_DEVICE_BUTTON_MOVE_RIGHT as i32),
    (Action::Confirm, PLAYER_DEVICE_BUTTON_LEFT),
    (Action::Back, PLAYER_DEVICE_BUTTON_RIGHT),
    (Action::ButtonX, PLAYER_DEVICE_BUTTON_SPECIAL1),
    (Action::ButtonY, PLAYER_DEVICE_BUTTON_SPECIAL2),
];

// ---- what the scripts ask for

const MENU_USER: i32 = 0;
const MENU_LAYER: i32 = 1;
const MENU_FIRST: i32 = 2;
const MENU_ALWAYS: i32 = 2;
const MENU_TAKE: i32 = 3;
const MENU_DEVICE: i32 = 4;
const MENU_HELD: i32 = 5;
const MENU_IGNORE: i32 = 6;
const MENU_FOCUSED: i32 = 7;
const MENU_HERE: i32 = 8;
const MENU_STAY: i32 = 9;
const MENU_ITEM: i32 = 10;

impl Game {
    /// For what the current window draws from now on: `MENU_USER` is who can pick it, `MENU_LAYER` puts it in front
    /// of the rest, and with `MENU_FIRST` the next thing gets the focus first.  `MENU_IGNORE` is for when any button
    /// can be pressed: nobody does anything in the next frame.  With `MENU_STAY` the window uses the directions
    /// itself in the next frame, if the focus is there. `MENU_ITEM` moves within that window to a registered widget.
    pub fn menu_set(&mut self, what: i32, value: i32) {
        let window = self.script.current_object_data;
        match what {
            MENU_USER => self.menu.user = usize::try_from(value).ok().filter(|user| *user <= PLAYERS),
            MENU_LAYER => self.menu.layer = value as u8,
            MENU_FIRST => self.menu.first = if value == MENU_ALWAYS { First::Always } else { First::Usually },
            MENU_IGNORE => self.menu.is_ignored = value != 0,
            MENU_HERE => {
                if let Some(user) = self.menu.current() {
                    user.focus.go_to_window(value as Ptr);
                }
            }
            MENU_STAY => {
                if let Some(user) = self.menu.current().filter(|user| user.focus.window() == Some(window)) {
                    user.focus.is_held = value != 0;
                }
            }
            MENU_ITEM => {
                if let Some(user) = self.menu.current().filter(|user| user.focus.window() == Some(window)) {
                    if let Ok(item) = u16::try_from(value) {
                        user.focus.go_to(window, item);
                    }
                }
            }
            _ => log!("ERROR:  A script wanted to change {what} of a menu"),
        }
    }

    /// `MENU_TAKE` tells whether an action happens now, and uses it up.  `MENU_HELD` tells whether it's held.
    /// `MENU_DEVICE` is what the user has: 0 for a mouse, 1 for a keyboard and 2 for a gamepad.  `MENU_FOCUSED` tells
    /// whether the focus is on what was drawn last, and `MENU_HERE` whether it's in the current window.
    /// `MENU_ITEM` returns the focused widget number in the current window, or -1.
    pub fn menu_get(&mut self, what: i32, number: i32) -> i32 {
        let action = usize::try_from(number).ok().and_then(|number| Action::ALL.get(number));
        let window = self.script.current_object_data;
        let Some(user) = self.menu.current() else { return 0 };
        match what {
            MENU_TAKE => action.is_some_and(|action| {
                user.asked.set(*action, true);
                user.focus.actions.take(*action)
            }) as i32,
            MENU_HELD => action.is_some_and(|action| user.held.has(*action)) as i32,
            MENU_DEVICE => user.device as i32,
            MENU_HERE => (user.focus.window() == Some(window)) as i32,
            MENU_FOCUSED => self.menu.touch.is_focused as i32,
            MENU_ITEM => user.focus.item_in(window).map_or(-1, i32::from),
            _ => 0,
        }
    }
}

#[cfg(test)]
#[test]
fn startup_discarded_inputs_need_release_before_menu_actions() {
    let mut game = Box::<Game>::default();
    game.input.key_down[SCANCODE_RETURN] = true;
    game.input.key_pressed[SCANCODE_RETURN] = true;
    game.input.window_key_pressed[SCANCODE_RETURN] = true;
    game.input.mouse_down[BUTTON0] = 1;
    game.input.mouse_pressed[BUTTON0] = true;
    for pad in 0..PLAYERS {
        game.input.joystick_button_down[pad][PAD_A] = true;
        game.input.joystick_button_pressed[pad][PAD_A] = true;
    }
    game.discard_startup_input();
    assert!(game.input.key_down[SCANCODE_RETURN]);
    assert!(!game.input.key_pressed[SCANCODE_RETURN]);
    assert!(!game.input.window_key_pressed[SCANCODE_RETURN]);
    assert_eq!(game.input.mouse_down[BUTTON0], 1);
    assert!(!game.input.mouse_pressed[BUTTON0]);
    for pad in 0..PLAYERS {
        assert!(game.input.joystick_button_down[pad][PAD_A]);
        assert!(!game.input.joystick_button_pressed[pad][PAD_A]);
    }
    game.menu_begin_frame();
    for held in game.menu.held.iter().take(PLAYERS + 1) {
        assert!(held.held().is_empty(), "a button held from loading cannot act");
    }
    game.menu_begin_frame();
    for held in game.menu.held.iter().take(PLAYERS + 1) {
        assert!(held.held().is_empty(), "must remain ignored until release");
    }
    game.input.key_down[SCANCODE_RETURN] = false;
    for pad in 0..PLAYERS {
        game.input.joystick_button_down[pad][PAD_A] = false;
    }
    game.menu_begin_frame();
    game.input.key_down[SCANCODE_RETURN] = true;
    game.input.key_pressed[SCANCODE_RETURN] = true;
    for pad in 0..PLAYERS {
        game.input.joystick_button_down[pad][PAD_A] = true;
        game.input.joystick_button_pressed[pad][PAD_A] = true;
    }
    game.menu_begin_frame();
    for held in game.menu.held.iter().take(PLAYERS + 1) {
        assert!(held.held().has(Action::Confirm), "a new press after release works");
    }
}
