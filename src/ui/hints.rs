// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The buttons that do something now, in the lower right corner of the screen.  F1 shows and hides them.
//!
//! In menus these are the ones for menus, and while playing those of each player, with the names of the items that
//! they use.  It isn't a window, because there can only be a few of those, and it's behind all of them.
//! `HINTS.SRC` tells what the keys and the texts are called.

use super::focus::{Action, Actions};
use crate::prelude::*;
use crate::world::shape::CLASS_DRUID;
use std::collections::HashMap;

const PLAYERS: usize = MAX_LOCAL_PLAYER as usize;
/// This bit of this byte in CONFIG.DAT hides them.
const CONFIG_BYTE: u32 = 71;
const CONFIG_HIDDEN: u8 = 8;
const ITEM_JUMP: u16 = 1;

/// Longer names of items are cut.
const LONGEST_NAME: usize = 16;
/// For these the name itself is in parentheses, such as SPELL ORB (HASTE).  For others that's only a detail.
const GROUPS: [&[u8]; 2] = [b"SPELL ORB", b"BOOK"];
/// From the sides of the screen, and from the text to the end of its background
const MARGIN: f32 = 4.0;
const PADDING: f32 = 2.5;
const BACKGROUND: [u8; 4] = [16, 6, 4, 130];
/// Lines are a bit higher than letters.
const LINE: f32 = 1.12;
/// Parts of the screen that aren't higher than this get smaller letters and fewer lines.
const SMALL_VIEW: f32 = 250.0;
/// The window of a player, in its letters: from the middle to its side, and its height while it's closed.
/// See `PANEL_WIDTH` and `Height()` in `WSTATUS.SRC`.
const STATUS_HALF: f32 = 10.1;
const STATUS_HEIGHT: f32 = 4.6;

/// What a button does, in the order of `corner.names` in the language files.
#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Walk,
    Camera,
    Zoom,
    LeftHand,
    RightHand,
    Special1,
    Special2,
    Items,
    Menu,
    Hide,
    Move,
    Pick,
    Back,
    Page,
    Point,
    LetGoToPick,
    Aim,
    LetGoToConfirm,
    Cancel,
    GetOff,
    Attack,
    Done,
    /// Not something to do, but what the mouse is called
    Mouse,
}

const HANDS: [What; 4] = [What::LeftHand, What::RightHand, What::Special1, What::Special2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Button {
    Key(u8),
    Pad(u8),
    Mouse,
}

impl Button {
    /// The number that `HINTS.SRC` gets.
    fn code(self) -> i32 {
        match self {
            Button::Key(key) => key as i32,
            Button::Pad(button) => 256 + button as i32,
            Button::Mouse => 0,
        }
    }
}

const ARROWS: [Button; 4] = [
    Button::Key(SCANCODE_UP as u8),
    Button::Key(SCANCODE_LEFT as u8),
    Button::Key(SCANCODE_DOWN as u8),
    Button::Key(SCANCODE_RIGHT as u8),
];
/// Pressing the stick is a button too, and has the same name.
const STICK: Button = Button::Pad(9);
const ESCAPE: Button = Button::Key(SCANCODE_ESCAPE as u8);
const ENTER: Button = Button::Key(SCANCODE_RETURN as u8);
const TAB: Button = Button::Key(SCANCODE_TAB as u8);
const PAD_A: Button = Button::Pad(1);
const PAD_B: Button = Button::Pad(2);
const PAD_RB: Button = Button::Pad(6);
const PAD_START: Button = Button::Pad(8);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Name {
    What(What),
    Item(u16),
    /// The number of a text
    Text(i32),
}

#[derive(Clone, Debug, PartialEq)]
struct Line {
    name: Name,
    /// The buttons of each player who shares this list
    buttons: Vec<Vec<Button>>,
}

fn line(what: What, buttons: impl Into<Vec<Button>>) -> Line {
    Line { name: Name::What(what), buttons: vec![buttons.into()] }
}

/// What somebody plays with.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Controls {
    is_keyboard: bool,
    mouse_profile: bool,
    buttons: [u16; 9],
}

impl Controls {
    fn button(&self, what: usize) -> Vec<Button> {
        let button = self.buttons[what] as u8;
        match button {
            0 => vec![],
            _ if self.is_keyboard => vec![Button::Key(button)],
            _ => vec![Button::Pad(button)],
        }
    }

    fn ways(&self, ways: &[usize]) -> Vec<Button> {
        ways.iter().flat_map(|way| self.button(*way)).collect()
    }

    fn walk(&self) -> Vec<Button> {
        const WAYS: [usize; 4] = [
            PLAYER_DEVICE_BUTTON_MOVE_UP,
            PLAYER_DEVICE_BUTTON_MOVE_LEFT,
            PLAYER_DEVICE_BUTTON_MOVE_DOWN,
            PLAYER_DEVICE_BUTTON_MOVE_RIGHT,
        ];
        if self.is_keyboard {
            self.ways(&WAYS)
        } else {
            vec![STICK]
        }
    }

    fn turn(&self) -> Vec<Button> {
        if self.mouse_profile {
            vec![Button::Key(SCANCODE_Q as u8), Button::Key(SCANCODE_E as u8)]
        } else if self.is_keyboard {
            vec![Button::Mouse]
        } else {
            self.ways(&[PLAYER_DEVICE_BUTTON_MOVE_LEFT, PLAYER_DEVICE_BUTTON_MOVE_RIGHT])
        }
    }

    fn zoom(&self) -> Vec<Button> {
        if self.mouse_profile {
            vec![Button::Key(252)]
        } else if self.is_keyboard {
            vec![Button::Key(SCANCODE_MINUS as u8), Button::Key(SCANCODE_EQUALS as u8)]
        } else {
            self.ways(&[PLAYER_DEVICE_BUTTON_MOVE_UP, PLAYER_DEVICE_BUTTON_MOVE_DOWN])
        }
    }

    fn menu(&self) -> Vec<Button> {
        vec![if self.is_keyboard { ESCAPE } else { PAD_START }]
    }

    /// The buttons for menus, in a window of this player.
    fn in_menus(&self) -> MenuButtons {
        if !self.is_keyboard {
            return MenuButtons::pad();
        }
        let [pick, back] = [0, 1].map(|hand| self.button(hand));
        MenuButtons { ways: self.walk(), pick, back, page: vec![TAB], done: ENTER }
    }
}

/// What a player can do now.
#[derive(Clone, Debug, PartialEq)]
enum Doing {
    /// What each of the four buttons for items does, if anything
    Playing([Option<Name>; 4]),
    /// A wheel is open while this button is held
    Pointing(usize),
    /// Aims with the item of this button
    Aiming(usize),
    /// The character isn't there
    Waiting,
}

fn player_lines(controls: &Controls, doing: &Doing, is_small: bool) -> Vec<Line> {
    let mut lines = match doing {
        Doing::Playing(hands) => {
            let mut lines = vec![line(What::Walk, controls.walk())];
            for (button, name) in hands.iter().enumerate() {
                lines.extend(name.map(|name| Line { name, buttons: vec![controls.button(button)] }));
            }
            lines.push(line(What::Items, controls.button(PLAYER_DEVICE_BUTTON_ITEMS)));
            if !is_small {
                lines.extend([line(What::Camera, controls.turn()), line(What::Zoom, controls.zoom())]);
            }
            lines.push(line(What::Menu, controls.menu()));
            lines
        }
        Doing::Pointing(button) => {
            vec![line(What::Point, controls.walk()), line(What::LetGoToPick, controls.button(*button))]
        }
        Doing::Aiming(button) => {
            let other = (0..4).find(|other| other != button).unwrap_or(0);
            vec![
                line(What::Aim, controls.walk()),
                line(What::LetGoToConfirm, controls.button(*button)),
                line(What::Cancel, controls.button(other)),
            ]
        }
        Doing::Waiting => vec![line(What::Menu, controls.menu())],
    };
    lines.retain(|line| !line.buttons[0].is_empty());
    lines
}

/// One list for players who share the screen.  Who has the same buttons as somebody else shares a column with them.
/// Returns the players of each column too.
fn shared_lines(players: &[(usize, Controls)]) -> (Vec<Line>, Vec<Vec<usize>>) {
    let mut columns: Vec<(Controls, Vec<usize>)> = vec![];
    for (player, controls) in players {
        match columns.iter_mut().find(|(other, _)| other == controls) {
            Some((_, players)) => players.push(*player),
            None => columns.push((*controls, vec![*player])),
        }
    }
    let row = |what: What, buttons: &dyn Fn(&Controls) -> Vec<Button>| Line {
        name: Name::What(what),
        buttons: columns.iter().map(|(controls, _)| buttons(controls)).collect(),
    };
    let mut lines = vec![row(What::Walk, &Controls::walk)];
    lines.extend(HANDS.iter().enumerate().map(|(hand, what)| row(*what, &move |controls| controls.button(hand))));
    lines.push(row(What::Items, &|controls| controls.button(PLAYER_DEVICE_BUTTON_ITEMS)));
    lines.push(row(What::Menu, &Controls::menu));
    (lines, columns.into_iter().map(|(_, players)| players).collect())
}

/// What the windows that somebody can use wait for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Needs {
    pub has_widgets: bool,
    /// The actions that scripts have asked for
    pub asked: Actions,
    pub has_more_windows: bool,
    pub has_pad: bool,
    pub is_writing: bool,
    /// Without a keyboard there are letters to pick
    pub has_letters: bool,
}

struct MenuButtons {
    ways: Vec<Button>,
    pick: Vec<Button>,
    back: Vec<Button>,
    page: Vec<Button>,
    /// After writing something
    done: Button,
}

impl MenuButtons {
    fn pad() -> Self {
        MenuButtons { ways: vec![STICK], pick: vec![PAD_A], back: vec![PAD_B], page: vec![PAD_RB], done: PAD_B }
    }

    fn keyboard() -> Self {
        MenuButtons { ways: ARROWS.into(), pick: vec![ENTER], back: vec![ESCAPE], page: vec![TAB], done: ENTER }
    }
}

/// `pick` is the text for picking, if it's something else now.
fn menu_lines(buttons: MenuButtons, needs: Needs, pick: Option<i32>) -> Vec<Line> {
    if needs.is_writing && !needs.has_letters {
        return vec![line(What::Done, [buttons.done])];
    }
    let mut lines = vec![];
    if needs.has_widgets {
        lines.push(line(What::Move, buttons.ways));
        let name = pick.map_or(Name::What(What::Pick), Name::Text);
        lines.push(Line { name, buttons: vec![buttons.pick] });
    }
    if needs.is_writing {
        lines.push(line(What::Done, [buttons.done]));
        return lines;
    }
    if needs.asked.has(Action::Back) {
        lines.push(line(What::Back, buttons.back));
    }
    if needs.has_more_windows || needs.asked.has(Action::Next) {
        lines.push(line(What::Page, buttons.page));
    }
    lines
}

/// Writes the names of some buttons as one: W, A, S and D are "WASD", and the four ways of a stick are the stick.
fn join(names: &[&[u8]]) -> Vec<u8> {
    let Some((first, others)) = names.split_first() else { return vec![] };
    if others.is_empty() {
        return first.to_vec();
    }
    let same = |i: &usize| others.iter().all(|name| name.get(*i) == first.get(*i));
    let start = (0..first.len()).take_while(same).count();
    let ends: Vec<&[u8]> = names.iter().map(|name| &name[start..]).collect();
    if ends.iter().any(|end| end.len() != 1) {
        return names.join(&b'/');
    }
    let is_arrow = |end: &[u8]| (220..224).contains(&end[0]);
    if start > 0 && ends.iter().all(|end| is_arrow(end)) {
        return first[..start].to_vec();
    }
    [&first[..start], &ends.concat()].concat()
}

/// How the name of an item, such as "SHORT SWORD (EDGE: 1-4)", is written in the list: "Short sword".
fn short_name(name: &[u8]) -> Vec<u8> {
    let (group, detail) = match name.iter().position(|letter| *letter == b'(') {
        Some(place) => (name[..place].trim_ascii_end(), &name[place + 1..]),
        None => (name, &[][..]),
    };
    let detail = detail.strip_suffix(b")").unwrap_or(detail);
    let name = if GROUPS.contains(&group) && !detail.is_empty() { detail } else { group };
    let mut short = name[..name.len().min(LONGEST_NAME)].to_ascii_lowercase();
    if let Some(first) = short.first_mut() {
        first.make_ascii_uppercase();
    }
    short
}

/// Goes up from its place in the corner until no window is in front of it.  If there's no such place it stays.
fn go_above(corner: [f32; 2], [w, h]: [f32; 2], windows: &[[f32; 4]]) -> [f32; 2] {
    let [x, mut y] = corner;
    while y >= 0.0 {
        let is_in_front =
            |[left, top, right, bottom]: &&[f32; 4]| *left < x + w && *right > x && *top < y + h && *bottom > y;
        match windows.iter().find(is_in_front) {
            Some([_, top, ..]) => y = top - h - PADDING,
            None => return [x, y],
        }
    }
    corner
}

/// Where the list may be on what a player sees, or on the whole screen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Room {
    /// There are only menus, which are in front of it
    Free,
    /// The windows of so many players are at the bottom, with letters of this size
    Status(usize, f32, f32),
    /// The player uses that window, which is large then
    BesideStatus(f32),
}

/// The left upper corner of a list, if there's enough room for it.
fn place([width, height]: [f32; 2], [w, h]: [f32; 2], room: Room) -> Option<[f32; 2]> {
    let corner = [width - MARGIN - w, height - MARGIN - h];
    let fits_beside = |letter: f32| corner[X] >= width * 0.5 + STATUS_HALF * letter;
    match room {
        Room::Free => Some(corner),
        Room::Status(1, letter, _) | Room::BesideStatus(letter) if fits_beside(letter) => Some(corner),
        Room::Status(_, letter, status_height) => Some([corner[X], corner[Y] - status_height * letter]),
        Room::BesideStatus(_) => None,
    }
}

struct List {
    /// The player whose part of the screen it's in
    view: Option<usize>,
    lines: Vec<Line>,
    /// The players of each column, if they need to know which one is theirs
    columns: Vec<Vec<usize>>,
    room: Room,
}

/// A list as it's written, in letters.
struct Page {
    lines: Vec<(Vec<Vec<u8>>, Vec<u8>)>,
    /// How wide each column of buttons is
    columns: Vec<usize>,
    names: usize,
}

impl Page {
    fn new(lines: Vec<(Vec<Vec<u8>>, Vec<u8>)>) -> Self {
        let count = lines.iter().map(|(buttons, _)| buttons.len()).max().unwrap_or(0);
        let width = |column: usize| lines.iter().filter_map(|(buttons, _)| buttons.get(column)).map(Vec::len).max();
        let columns = (0..count).map(|column| width(column).unwrap_or(0)).collect();
        let names = lines.iter().map(|(_, name)| name.len()).max().unwrap_or(0);
        Page { lines, columns, names }
    }

    /// Where the names begin.  There's a space after each column.
    fn names_at(&self) -> usize {
        self.columns.iter().map(|width| width + 1).sum()
    }

    fn size(&self, letter: f32) -> [f32; 2] {
        let across = (self.names_at() + self.names) as f32 * letter;
        [across + PADDING * 2.0, self.lines.len() as f32 * letter * LINE + PADDING * 2.0]
    }
}

#[derive(Default)]
pub struct HintState {
    /// The number of the text for the first [`What`]
    names: i32,
    keys: HashMap<Button, Vec<u8>>,
    /// The button that the script is asked for
    asked: Option<Button>,
    /// Where the windows were in the last frame: left, top, right and bottom
    windows: Vec<[f32; 4]>,
    /// Whether a player sees them in the inventory
    is_in_panels: [bool; PLAYERS],
    /// What picking does in the inventory of a player, if the window told that in the last frame
    picks: [Option<i32>; PLAYERS],
}

impl HintState {
    /// A window is drawn there, on the whole screen.
    pub fn avoid(&mut self, window: [f32; 4]) {
        self.windows.push(window);
    }
}

impl Game {
    /// Before the windows, so that they're in front.
    pub fn hints_draw(&mut self) {
        if self.hints_key() {
            self.hints_toggle();
        }
        self.hints.is_in_panels = [false; PLAYERS];
        let picks = std::mem::take(&mut self.hints.picks);
        let windows = std::mem::take(&mut self.hints.windows);
        let has_menus = self.engine.play_game_active || self.menu.has_backdrop;
        if !has_menus || self.hints_are_hidden() {
            return;
        }
        for list in self.hints_lists(picks) {
            self.hints_draw_list(&list, &windows);
        }
    }

    // ---- F1

    /// Somebody may play with F1, or choose it for that now.
    fn hints_key(&self) -> bool {
        const KEY: usize = SCANCODE_F1;
        let is_used = (0..PLAYERS).any(|player| {
            self.hints_controls(player)
                .is_some_and(|controls| controls.is_keyboard && controls.buttons.contains(&(KEY as u16)))
        });
        self.input.key_pressed[KEY] && !is_used && !self.menu.is_ignored()
    }

    fn hints_config(&self) -> Option<Ptr> {
        let index = self.sdf_find_filetype("CONFIG", SDF_FILE_IS_DAT);
        (index != NULL).then(|| self.sdf_index_get_data(index) + CONFIG_BYTE)
    }

    fn hints_are_hidden(&self) -> bool {
        self.hints_config().is_none_or(|flags| self.mem[flags] & CONFIG_HIDDEN != 0)
    }

    fn hints_toggle(&mut self) {
        if let Some(flags) = self.hints_config() {
            self.mem[flags] ^= CONFIG_HIDDEN;
        }
    }

    // ---- what goes in the lists

    fn hints_controls(&self, player: usize) -> Option<Controls> {
        let device = self.input.player_device_type[player];
        let buttons = self.input.effective_bindings(player);
        (device != 0).then_some(Controls { is_keyboard: device == PLAYER_DEVICE_KEYBOARD, mouse_profile: self.input.mouse_keyboard_profile[player], buttons })
    }

    fn hints_lists(&self, picks: [Option<i32>; PLAYERS]) -> Vec<List> {
        let mut lists = if !self.engine.play_game_active || self.menu.is_open() {
            let needs = self.menu.needs(None, self.input.input_active > 0);
            let buttons = if needs.has_pad { MenuButtons::pad() } else { MenuButtons::keyboard() };
            vec![List { view: None, lines: menu_lines(buttons, needs, None), columns: vec![], room: Room::Free }]
        } else {
            self.hints_playing(picks)
        };
        lists.retain(|list| !list.lines.is_empty());
        if let Some(list) = lists.first_mut() {
            let count = list.lines[0].buttons.len();
            let mut buttons = vec![vec![]; count];
            buttons[0].push(Button::Key(SCANCODE_F1 as u8));
            list.lines.push(Line { name: Name::What(What::Hide), buttons });
        }
        lists
    }

    /// WSTATUS already measures its body in quarter letters. Reserve that actual
    /// height plus the native title/spacing, rather than guessing from its class.
    fn hints_status_height(&self, player: usize) -> f32 {
        let binding = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
        let script = self.sdf_find_filetype("WSTATUS", SDF_FILE_IS_RUN);
        if script != NULL && binding < MAX_CHARACTER {
            if let Some(win) = Window::from_ptr(self.find_window(self.sdf_index_get_data(script), i32::from(binding))) {
                let measured = self.mem.get(win.stat(17));
                if measured > 0 {
                    return (f32::from(measured) * 0.25 + 1.85).max(STATUS_HEIGHT);
                }
            }
        }
        STATUS_HEIGHT + 3.75
    }

    fn hints_playing(&self, picks: [Option<i32>; PLAYERS]) -> Vec<List> {
        let players: Vec<(usize, Controls)> = self
            .split_players()
            .into_iter()
            .filter_map(|player| self.hints_controls(player).map(|controls| (player, controls)))
            .collect();
        let letter = |count: usize, player: usize| {
            let width = self.player_screen(player).0[X] / count as f32;
            self.script.script_window_scale.min(width / (STATUS_HALF * 2.0))
        };
        if players.len() > 1 && !self.split.is_on() {
            let (lines, columns) = shared_lines(&players);
            let height = players.iter().map(|(p, _)| self.hints_status_height(*p)).fold(STATUS_HEIGHT, f32::max);
            let room = Room::Status(players.len(), letter(players.len(), players[0].0), height);
            return vec![List { view: None, lines, columns, room }];
        }
        let mut lists = vec![];
        for (player, controls) in players {
            let needs = self.menu.needs(Some(player), self.input.input_active > 0);
            let is_small = self.player_screen(player).0[Y] < SMALL_VIEW;
            let letter = letter(1, player);
            let (lines, room) = if needs.has_widgets {
                let lines = if picks[player] == Some(-1) {
                    // The four configured action buttons choose slots; the Items button backs out.
                    let actions = (0..4).flat_map(|slot| controls.button(slot)).collect::<Vec<_>>();
                    vec![line(What::Pick, actions), line(What::Back, controls.button(PLAYER_DEVICE_BUTTON_ITEMS))]
                } else {
                    menu_lines(controls.in_menus(), needs, picks[player])
                };
                (lines, Room::BesideStatus(letter))
            } else {
                (player_lines(&controls, &self.hints_doing(player), is_small), Room::Status(1, letter, self.hints_status_height(player)))
            };
            lists.push(List { view: Some(player), lines, columns: vec![], room });
        }
        lists
    }

    fn hints_doing(&self, player: usize) -> Doing {
        let ch = Character::nth(self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2) as u32);
        if self.object.main_character_on[ch.number() as usize] == 0 || self.mem[ch.hits()] == 0 {
            Doing::Waiting
        } else if let Some(button) = self.wheel_button(player) {
            Doing::Pointing(button)
        } else if let Some(button) = self.aim_button(player) {
            Doing::Aiming(button)
        } else {
            Doing::Playing(std::array::from_fn(|button| self.hints_hand(ch, button)))
        }
    }

    /// What a button for an item does.
    fn hints_hand(&self, ch: Character, button: usize) -> Option<Name> {
        let item = self.mem.item(ch.weapon(button as u32));
        let is_riding = self.mem.get(ch.mount()) < MAX_CHARACTER;
        // Only Druids turn into something, and that's what they have chosen
        let is_animal = self.mem[ch.class()] == CLASS_DRUID && self.mem[ch.chosen()] != 0;
        match item {
            ITEM_JUMP if is_riding => Some(Name::What(What::GetOff)),
            _ if is_riding => None,
            _ if is_animal && button < 2 && item != ITEM_JUMP => Some(Name::What(What::Attack)),
            0 => None,
            _ => Some(Name::Item(item)),
        }
    }

    // ---- drawing

    fn hints_draw_list(&mut self, list: &List, windows: &[[f32; 4]]) {
        let mut lines = vec![];
        if list.columns.len() > 1 {
            let numbers = |players: &Vec<usize>| players.iter().map(|player| b'1' + *player as u8).collect();
            lines.push((list.columns.iter().map(numbers).collect(), vec![]));
        }
        for line in &list.lines {
            let buttons = line.buttons.iter().map(|buttons| self.hints_buttons(buttons)).collect();
            lines.push((buttons, self.hints_name(line.name)));
        }
        let page = Page::new(lines);
        self.enter_window_view(list.view);
        let size = [self.display.virtual_x, self.display.virtual_y];
        let letter = if size[Y] < SMALL_VIEW { 5.0 } else { 6.0 };
        if let Some(mut place) = place(size, page.size(letter), list.room) {
            if list.room == Room::Free {
                place = go_above(place, page.size(letter), windows);
            }
            self.hints_draw_page(&page, place, letter);
            if let (Some(player), Room::BesideStatus(_)) = (list.view, list.room) {
                self.hints.is_in_panels[player] = true;
            }
        }
        self.enter_window_view(None);
    }

    fn hints_draw_page(&mut self, page: &Page, [left, top]: [f32; 2], letter: f32) {
        let [w, h] = page.size(letter);
        display_texture_off();
        self.display_rectangle(BACKGROUND, [left, top, left + w, top + h]);
        display_texture_on();
        display_pick_texture(self.display.texture_ascii);
        for (i, (buttons, name)) in page.lines.iter().enumerate() {
            let y = top + PADDING + (i as f32 + (LINE - 1.0) * 0.5) * letter * LINE;
            let mut x = left + PADDING;
            self.display_color(YELLOW);
            for (button, width) in buttons.iter().zip(&page.columns) {
                self.display_string(button.as_slice(), x, y, letter);
                x += (width + 1) as f32 * letter;
            }
            self.display_color(WHITE);
            self.display_string(name.as_slice(), left + PADDING + page.names_at() as f32 * letter, y, letter);
        }
    }

    fn hints_name(&mut self, name: Name) -> Vec<u8> {
        let number = match name {
            Name::Item(item) => {
                self.item_get_type_name(item);
                return short_name(self.mem.cstr(NAME_STRING));
            }
            Name::Text(number) => number,
            Name::What(what) => {
                if self.hints.names == 0 {
                    self.hints_ask(None);
                }
                self.hints.names + what as i32
            }
        };
        self.mem.cstr(self.language_text(number)).to_vec()
    }

    fn hints_buttons(&mut self, buttons: &[Button]) -> Vec<u8> {
        if buttons == [Button::Mouse] {
            return self.hints_name(Name::What(What::Mouse));
        }
        for button in buttons {
            if !self.hints.keys.contains_key(button) {
                self.hints_ask(Some(*button));
            }
        }
        let names: Vec<&[u8]> =
            buttons.iter().filter_map(|button| self.hints.keys.get(button)).map(Vec::as_slice).collect();
        join(&names)
    }

    /// Asks the script for the texts, and what a button is called.
    fn hints_ask(&mut self, button: Option<Button>) {
        let script = self.sdf_find_filetype("HINTS", SDF_FILE_IS_RUN);
        if script == NULL {
            return;
        }
        self.hints.asked = button;
        let script = self.sdf_index_get_data(script);
        self.fast_run_script(script, FAST_FUNCTION_REFRESH, NULL);
        self.hints.asked = None;
    }
}

// ---- what the scripts ask for

const HINT_NAMES: i32 = 0;
const HINT_BUTTON: i32 = 1;
const HINT_PANELS: i32 = 2;

impl Game {
    /// `HINT_NAMES` and `HINT_BUTTON` are the answers of `HINTS.SRC`.  With `HINT_PANELS` the inventory of a player
    /// tells what picking does there now, which is the number of a text.
    pub fn hints_set(&mut self, what: i32, number: i32, value: i32) {
        match what {
            HINT_NAMES => self.hints.names = value,
            HINT_BUTTON => {
                if let Some(button) = self.hints.asked {
                    self.hints.keys.insert(button, self.mem.cstr(value as Ptr).to_vec());
                }
            }
            HINT_PANELS => {
                if let Some(pick) = usize::try_from(number).ok().and_then(|player| self.hints.picks.get_mut(player)) {
                    *pick = Some(value);
                }
            }
            _ => log!("ERROR:  A script wanted to change {what} of the hints"),
        }
    }

    /// `HINT_BUTTON` is the key that needs a name, from 256 on a button of a gamepad, or 0.  `HINT_PANELS` tells
    /// whether a player sees here what the buttons do in the inventory.
    pub fn hints_get(&self, what: i32, number: i32) -> i32 {
        match what {
            HINT_BUTTON => self.hints.asked.map_or(0, Button::code),
            HINT_PANELS => {
                let player = usize::try_from(number).ok();
                player.and_then(|player| self.hints.is_in_panels.get(player)).copied().unwrap_or(false) as i32
            }
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::language::Language;
    use crate::world::test_room::TestRoom;

    const KEYBOARD: Controls = Controls { is_keyboard: true, mouse_profile: false, buttons: [13, 14, 24, 12, 8, 26, 22, 4, 7] };
    const PAD: Controls = Controls { is_keyboard: false, mouse_profile: false, buttons: [1, 2, 3, 4, 5, 26, 29, 24, 27] };

    fn names(lines: &[Line]) -> Vec<Name> {
        lines.iter().map(|line| line.name).collect()
    }

    #[test]
    fn only_items_that_are_there_have_a_line() {
        let hands = [Some(Name::Item(144)), None, Some(Name::Item(1)), None];
        let lines = player_lines(&KEYBOARD, &Doing::Playing(hands), true);
        let what = [What::Items, What::Menu].map(Name::What);
        assert_eq!(names(&lines), [Name::What(What::Walk), Name::Item(144), Name::Item(1), what[0], what[1]]);
        assert_eq!(lines[1].buttons, [[Button::Key(13)]]);
        assert_eq!(lines[2].buttons, [[Button::Key(24)]]);
        let large = player_lines(&KEYBOARD, &Doing::Playing(hands), false);
        assert_eq!(large.len(), lines.len() + 2, "there's room for the camera too");
    }

    #[test]
    fn buttons_that_are_not_set_are_left_out() {
        let controls = Controls { buttons: [1, 0, 0, 0, 0, 0, 0, 0, 0], ..PAD };
        let lines = player_lines(&controls, &Doing::Playing([Some(Name::Item(1)); 4]), false);
        assert_eq!(names(&lines), [Name::What(What::Walk), Name::Item(1), Name::What(What::Menu)]);
    }

    #[test]
    fn wheels_and_aiming_have_their_own_buttons() {
        let lines = player_lines(&PAD, &Doing::Pointing(3), false);
        assert_eq!(lines, [line(What::Point, [STICK]), line(What::LetGoToPick, [Button::Pad(4)])]);
        let lines = player_lines(&PAD, &Doing::Aiming(0), false);
        assert_eq!(lines[1..], [line(What::LetGoToConfirm, [PAD_A]), line(What::Cancel, [PAD_B])]);
        assert_eq!(player_lines(&PAD, &Doing::Waiting, false), [line(What::Menu, [PAD_START])]);
    }

    #[test]
    fn players_with_the_same_buttons_share_a_column() {
        let (lines, columns) = shared_lines(&[(0, PAD), (1, KEYBOARD), (3, PAD)]);
        assert_eq!(columns, [vec![0, 3], vec![1]]);
        assert!(lines.iter().all(|line| line.buttons.len() == 2));
        assert_eq!(lines[1].buttons, [[PAD_A], [Button::Key(13)]]);
    }

    #[test]
    fn menus_only_show_what_they_wait_for() {
        let needs = Needs { has_widgets: true, ..Default::default() };
        let what = |needs: Needs, pick: Option<i32>| names(&menu_lines(MenuButtons::keyboard(), needs, pick));
        assert_eq!(what(needs, None), [What::Move, What::Pick].map(Name::What));
        assert_eq!(what(needs, Some(7)), [Name::What(What::Move), Name::Text(7)]);
        let asked = Actions::from([Action::Back, Action::Next]);
        let all = [What::Move, What::Pick, What::Back, What::Page].map(Name::What);
        assert_eq!(what(Needs { asked, ..needs }, None), all);
        assert_eq!(what(Needs::default(), None), [], "there's nothing to do");
    }

    #[test]
    fn who_writes_only_needs_to_know_how_to_stop() {
        let needs = Needs { has_widgets: true, is_writing: true, ..Default::default() };
        assert_eq!(menu_lines(MenuButtons::keyboard(), needs, None), [line(What::Done, [ENTER])]);
        let lines = menu_lines(MenuButtons::pad(), Needs { has_letters: true, ..needs }, None);
        assert_eq!(names(&lines), [What::Move, What::Pick, What::Done].map(Name::What));
    }

    #[test]
    fn buttons_with_similar_names_are_one() {
        let check = |names: &[&[u8]], joined: &[u8]| assert_eq!(join(names), joined);
        check(&[], b"");
        check(&[b"Start"], b"Start");
        check(&[b"W", b"A", b"S", b"D"], b"WASD");
        check(&[&[220], &[222], &[221], &[223]], &[220, 222, 221, 223]);
        check(&[b"RS\xDE", b"RS\xDF"], b"RS");
        check(&[b"Num8", b"Num4", b"Num5", b"Num6"], b"Num8456");
        check(&[b"LT", b"RT"], b"LT/RT");
        check(&[b"Shift", b"Q"], b"Shift/Q");
        check(&[b"Num", b"Num1"], b"Num/Num1");
    }

    #[test]
    fn the_list_never_hides_behind_the_window_of_a_player() {
        let list = [100.0, 60.0];
        let corner = [400.0 - MARGIN - 100.0, 300.0 - MARGIN - 60.0];
        assert_eq!(place([400.0, 300.0], list, Room::Free), Some(corner));
        assert_eq!(place([400.0, 300.0], list, Room::Status(1, 6.0, STATUS_HEIGHT)), Some(corner), "there's room beside it");
        let above = Some([corner[X], corner[Y] - STATUS_HEIGHT * 6.0]);
        assert_eq!(place([400.0, 300.0], list, Room::Status(2, 6.0, STATUS_HEIGHT)), above);
        let narrow = place([260.0, 200.0], list, Room::Status(1, 6.0, STATUS_HEIGHT)).unwrap();
        assert!(narrow[Y] + 60.0 <= 200.0 - STATUS_HEIGHT * 6.0);
        let enlarged = place([260.0, 200.0], list, Room::Status(1, 6.0, STATUS_HEIGHT + 2.5)).unwrap();
        assert!((narrow[Y] - enlarged[Y] - 15.0).abs() < 0.001, "extra real HUD rows reserve exactly their measured height");
        assert_eq!(place([260.0, 200.0], list, Room::BesideStatus(6.0)), None);
    }

    #[test]
    fn items_have_short_names() {
        let check = |name: &[u8], short: &[u8]| assert_eq!(short_name(name), short);
        check(b"JUMP", b"Jump");
        check(b"SHORT SWORD (EDGE: 1-4, WOUND: 1)", b"Short sword");
        check(b"SPELL ORB (LIGHTNING BOLT)", b"Lightning bolt");
        check(b"SHIELD (LEFT HAND)", b"Shield");
        check(b"SUPER HEALING POTION", b"Super healing po");
        check(b"SPELL ORB", b"Spell orb");
        check(b"", b"");
    }

    #[test]
    fn windows_are_not_in_front_if_there_is_room_above_them() {
        let (corner, list) = ([300.0, 250.0], [96.0, 46.0]);
        assert_eq!(go_above(corner, list, &[]), corner);
        assert_eq!(go_above(corner, list, &[[50.0, 260.0, 290.0, 290.0]]), corner, "that's beside it");
        let above = go_above(corner, list, &[[50.0, 260.0, 340.0, 290.0]]);
        assert_eq!(above, [300.0, 260.0 - 46.0 - PADDING]);
        let two = go_above(corner, list, &[[50.0, 260.0, 340.0, 290.0], [310.0, 180.0, 390.0, 250.0]]);
        assert_eq!(two, [300.0, 180.0 - 46.0 - PADDING]);
        assert_eq!(go_above(corner, list, &[[310.0, 10.0, 390.0, 290.0]]), corner, "it's as high as the screen");
    }

    #[test]
    fn everything_has_a_name_in_all_languages() {
        for entry in std::fs::read_dir("language").unwrap() {
            let path = entry.unwrap().path();
            let language = Language::read(&std::fs::read(&path).unwrap()).unwrap();
            let names = language.texts("corner.names").unwrap_or_else(|| panic!("{} has none", path.display()));
            assert_eq!(names.len(), What::Mouse as usize + 1, "{}", path.display());
            assert!(names.iter().all(|name| (1..=LONGEST_NAME).contains(&name.chars().count())), "{names:?}");
        }
    }

    #[test]
    fn the_script_knows_the_names() {
        let mut room = TestRoom::new();
        room.set_language(0);
        let name = |room: &mut TestRoom, what| String::from_utf8(room.hints_name(Name::What(what))).unwrap();
        assert_eq!(name(&mut room, What::Walk), "Walk");
        assert_eq!(name(&mut room, What::Mouse), "Mouse");
        let buttons = |room: &mut TestRoom, buttons: Vec<Button>| room.hints_buttons(&buttons);
        assert_eq!(buttons(&mut room, KEYBOARD.walk()), b"WASD");
        assert_eq!(buttons(&mut room, vec![Button::Key(SCANCODE_F1 as u8)]), b"F1");
        assert_eq!(buttons(&mut room, PAD.turn()), b"RS");
        assert_eq!(buttons(&mut room, PAD.zoom()), b"LT/RT");
        assert_eq!(buttons(&mut room, KEYBOARD.turn()), b"Mouse");
        assert_eq!(room.hints_name(Name::Item(ITEM_JUMP)), b"Jump");
    }

    #[test]
    fn f1_hides_them_unless_somebody_plays_with_it() {
        let mut room = TestRoom::new();
        room.spawn_player([0.0, 0.0], 0);
        room.input.player_device_type[0] = PLAYER_DEVICE_KEYBOARD;
        room.input.player_device_button[0] = KEYBOARD.buttons;
        assert!(!room.hints_are_hidden(), "they're there at first");
        assert!(!room.hints_key());
        room.input.key_pressed[SCANCODE_F1] = true;
        assert!(room.hints_key());
        room.hints_toggle();
        assert!(room.hints_are_hidden());
        room.hints_toggle();
        assert!(!room.hints_are_hidden());
        room.input.player_device_button[0][0] = SCANCODE_F1 as u16;
        assert!(!room.hints_key());
    }
}
