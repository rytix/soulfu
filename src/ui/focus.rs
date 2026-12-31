// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Going from button to button without a mouse.
//!
//! Windows tell where their buttons, lists and so on are when they draw them, and a [`Focus`] is on one of them.
//! No window needs a list of what is next to what.  `menu.rs` connects this to the game.

use crate::base::mem::Ptr;

/// What somebody can want from a menu, with a keyboard or a gamepad.  Scripts know them as `ACT_UP` and so on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Menu,
    Previous,
    Next,
    /// The third and the fourth button of a gamepad, for what only one menu has
    ButtonX,
    ButtonY,
}

impl Action {
    pub const ALL: [Action; 11] = [
        Action::Up,
        Action::Down,
        Action::Left,
        Action::Right,
        Action::Confirm,
        Action::Back,
        Action::Menu,
        Action::Previous,
        Action::Next,
        Action::ButtonX,
        Action::ButtonY,
    ];
    const DIRECTIONS: [Action; 4] = [Action::Up, Action::Down, Action::Left, Action::Right];

    fn is_vertical(self) -> bool {
        matches!(self, Action::Up | Action::Down)
    }
}

/// Some of the actions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Actions(u16);

impl Actions {
    pub const NONE: Actions = Actions(0);
    const DIRECTIONS: Actions = Actions(0b1111);

    pub fn set(&mut self, action: Action, is_there: bool) {
        if is_there {
            self.0 |= 1 << action as u16;
        }
    }

    pub fn has(self, action: Action) -> bool {
        self.0 & 1 << action as u16 != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn and(self, other: Actions) -> Actions {
        Actions(self.0 | other.0)
    }

    pub fn without(self, other: Actions) -> Actions {
        Actions(self.0 & !other.0)
    }

    /// Says if it's there, and uses it up.  Escape and Start stand for both Back and Menu, so those two go together.
    pub fn take(&mut self, action: Action) -> bool {
        let is_there = self.has(action);
        if is_there {
            *self = self.without(match action {
                Action::Back | Action::Menu => Actions::from([Action::Back, Action::Menu]),
                _ => Actions::from([action]),
            });
        }
        is_there
    }

    pub fn only<const N: usize>(self, list: [Action; N]) -> Actions {
        Actions(self.0 & Actions::from(list).0)
    }

    /// Only one direction at a time.  The one that was already held goes on.
    fn one_way(self, before: Actions) -> Actions {
        let mut ways = self.0 & Actions::DIRECTIONS.0;
        if ways.count_ones() > 1 && ways & before.0 != 0 {
            ways &= before.0;
        }
        Actions(self.0 & !Actions::DIRECTIONS.0 | ways.isolate_lowest_one())
    }
}

impl<const N: usize> From<[Action; N]> for Actions {
    fn from(list: [Action; N]) -> Self {
        Actions(list.iter().fold(0, |all, action| all | 1 << *action as u16))
    }
}

/// How long a direction is held until it repeats, and then between two of them, in milliseconds.
const FIRST_REPEAT: u32 = 380;
const NEXT_REPEAT: u32 = 130;

/// What is held on a keyboard or a gamepad.
#[derive(Default)]
pub struct Held {
    held: Actions,
    /// Was held when something else opened, and does nothing until it's let go
    ignored: Actions,
    repeat_at: u32,
}

impl Held {
    /// What happens now.  `pressed` has what was pressed since the last time, even if it isn't held anymore.
    pub fn update(&mut self, held: Actions, pressed: Actions, now: u32) -> Actions {
        let held = held.one_way(self.held);
        let pressed = pressed.one_way(Actions::NONE);
        self.ignored = Actions(self.ignored.0 & held.0);
        let mut happens = pressed.and(held.without(self.held)).without(self.ignored);

        let way = Actions(held.0 & Actions::DIRECTIONS.0).without(self.ignored);
        if !way.is_empty() {
            let is_same = way.0 == self.held.0 & Actions::DIRECTIONS.0 && pressed.0 & Actions::DIRECTIONS.0 == 0;
            if !is_same {
                self.repeat_at = now.wrapping_add(FIRST_REPEAT);
            } else if now.wrapping_sub(self.repeat_at) < u32::MAX / 2 {
                self.repeat_at = now.wrapping_add(NEXT_REPEAT);
                happens = happens.and(way);
            }
        }
        self.held = held;
        happens
    }

    /// What is held now was meant for something else.
    pub fn ignore(&mut self) {
        self.ignored = self.ignored.and(self.held);
    }

    pub fn held(&self) -> Actions {
        self.held.without(self.ignored)
    }
}

/// How far a stick has to go for a direction, and back until it's over.
const STICK_ON: f32 = 0.55;
const STICK_OFF: f32 = 0.35;

/// The direction of a stick.  The longer one wins, unless it already went the other way.
pub fn stick([x, y]: [f32; 2], before: Actions) -> Actions {
    let mut ways = Actions::NONE;
    for (way, value) in Action::DIRECTIONS.into_iter().zip([-y, y, -x, x]) {
        ways.set(way, value > if before.has(way) { STICK_OFF } else { STICK_ON });
    }
    if ways.0.count_ones() > 1 && ways.0 & before.0 == 0 {
        let vertical = Actions::from([Action::Up, Action::Down]);
        ways = if y.abs() >= x.abs() { Actions(ways.0 & vertical.0) } else { ways.without(vertical) };
    }
    ways
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Button,
    List,
    /// Left and right change it
    Slider,
    /// Up and down change it
    Scroll,
    Text,
}

/// Whether a widget gets the focus when its window opens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum First {
    #[default]
    No,
    /// Unless the focus was somewhere else in that window the last time
    Usually,
    Always,
}

/// Something in a window that can be picked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Widget {
    pub window: Ptr,
    /// Another window can get the same place when this one is closed, but with another script
    pub script: Ptr,
    pub item: u16,
    pub kind: Kind,
    /// Only the widgets of the highest layer can be picked.  The others are behind a question or a list.
    pub layer: u8,
    pub first: First,
    /// The player whose part of the screen the window is in, if there is one
    pub view: Option<usize>,
    /// Where the window is
    pub origin: [f32; 2],
    /// Left, top, right and bottom on the screen
    pub area: [f32; 4],
}

impl Widget {
    fn middle(&self) -> [f32; 2] {
        let [left, top, right, bottom] = self.area;
        [(left + right) * 0.5, (top + bottom) * 0.5]
    }

    /// Whether it's the same as before.  Numbers aren't enough, because a button that was just pressed has none.
    /// The window may be somewhere else now.
    pub fn is_same(&self, other: &Widget) -> bool {
        self.window == other.window && (self.is_like(other) || self.is_scaled_like(other))
    }

    /// A panel can change font/viewport scale when a merchant opens. The
    /// same numbered widget, uniformly scaled about the same window origin,
    /// is still the same control. Do not wait for missing-widget patience.
    fn is_scaled_like(&self, other: &Widget) -> bool {
        if (self.item, self.script, self.layer, self.kind) != (other.item, other.script, other.layer, other.kind) {
            return false;
        }
        let [w, h] = [self.area[2] - self.area[0], self.area[3] - self.area[1]];
        let [ow, oh] = [other.area[2] - other.area[0], other.area[3] - other.area[1]];
        if w <= 0.0 || h <= 0.0 || ow <= 0.0 || oh <= 0.0 {
            return false;
        }
        let scale = ow / w;
        if !(0.25..=4.0).contains(&scale) || (oh - h * scale).abs() > 0.1 {
            return false;
        }
        let (a, b) = (self.middle(), other.middle());
        (0..2).all(|i| ((a[i] - self.origin[i]) * scale - (b[i] - other.origin[i])).abs() < 0.35)
    }

    /// Whether it's the same thing, but maybe in a window that was closed and opened again.
    fn is_like(&self, other: &Widget) -> bool {
        let ([x, y], [other_x, other_y]) = (self.middle(), other.middle());
        (self.script, self.layer, self.kind) == (other.script, other.layer, other.kind)
            && (x - self.origin[0] - other_x + other.origin[0]).abs() < 1.5
            && (y - self.origin[1] - other_y + other.origin[1]).abs() < 1.5
    }

    /// Whether it's in the same window.
    fn is_beside(&self, other: &Widget) -> bool {
        self.window == other.window && self.script == other.script && self.layer == other.layer
    }

    fn distance(&self, other: &Widget) -> f32 {
        let ([x, y], [other_x, other_y]) = (self.middle(), other.middle());
        let elsewhere = if self.is_beside(other) { 0.0 } else { 1000.0 };
        (x - other_x).hypot(y - other_y) + elsewhere
    }
}

/// The space between two ranges, and 0 if they touch.
fn gap([low, high]: [f32; 2], [other_low, other_high]: [f32; 2]) -> f32 {
    (other_low - high).max(low - other_high).max(0.0)
}

fn least(widgets: &[Widget], cost: impl Fn(&Widget) -> Option<f32>) -> Option<Widget> {
    let costs = widgets.iter().filter_map(|widget| Some((cost(widget)?, widget)));
    costs.min_by(|(cost, _), (other, _)| cost.total_cmp(other)).map(|(_, widget)| *widget)
}

/// The next widget in a direction.  At the end it goes on at the other side.
fn next_to(widgets: &[Widget], from: &Widget, way: Action) -> Option<Widget> {
    // Along the direction and across it
    let (along, across) = if way.is_vertical() { (1, 0) } else { (0, 1) };
    let sign = if matches!(way, Action::Up | Action::Left) { -1.0 } else { 1.0 };
    let range = |widget: &Widget, axis: usize| [widget.area[axis], widget.area[axis + 2]];
    let ahead = |widget: &Widget| sign * (widget.middle()[along] - from.middle()[along]);
    let aside = |widget: &Widget| gap(range(from, across), range(widget, across));
    let drift = |widget: &Widget| {
        // Buttons below each other often begin at the same place, even if they aren't as long
        if way.is_vertical() {
            (widget.area[0] - from.area[0]).abs().min((widget.middle()[0] - from.middle()[0]).abs())
        } else {
            (widget.middle()[1] - from.middle()[1]).abs()
        }
    };
    let half = (from.area[along + 2] - from.area[along]) * 0.5;

    least(widgets, |widget| {
        // Left and right stay in their row
        let is_there = ahead(widget) > half * 0.6 && (way.is_vertical() || aside(widget) == 0.0);
        let space = gap(range(from, along), range(widget, along));
        is_there.then(|| space + aside(widget) * 3.0 + drift(widget) * 0.05)
    })
    .or_else(|| {
        least(widgets, |widget| {
            (ahead(widget) < 0.0 && aside(widget) == 0.0).then(|| ahead(widget) + drift(widget) * 0.05)
        })
    })
}

/// The order for reading: rows from the top, and each one from the left.
fn reading_order(widget: &Widget) -> (i32, i32) {
    ((widget.area[1] / 4.0) as i32, widget.area[0] as i32)
}

fn first_of(widgets: &[Widget]) -> Option<Widget> {
    widgets.iter().min_by_key(|widget| reading_order(widget)).copied()
}

/// The first widget of the next window, or of the one before.
fn next_window(widgets: &[Widget], from: &Widget, way: Action) -> Option<Widget> {
    let mut windows: Vec<Widget> = vec![];
    for widget in widgets {
        if !windows.iter().any(|other| other.is_beside(widget)) {
            let window: Vec<Widget> = widgets.iter().filter(|other| other.is_beside(widget)).copied().collect();
            windows.extend(first_of(&window));
        }
    }
    windows.sort_by_key(reading_order);
    let here = windows.iter().position(|window| window.is_beside(from))?;
    let step = if way == Action::Next { 1 } else { windows.len() - 1 };
    (windows.len() > 1).then(|| windows[(here + step) % windows.len()])
}

/// The steps that a slider has for those who don't use a mouse.
const SLIDER_STEP: i32 = 16;

/// Moves something that goes from 0 to 255.
pub fn slide(position: i32, steps: i32) -> i32 {
    (((position + SLIDER_STEP / 2) / SLIDER_STEP + steps) * SLIDER_STEP).clamp(0, 255)
}

/// How a widget should behave in this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Look {
    #[default]
    Normal,
    /// There's something in front of it, so that the mouse can't use it either
    Covered,
    Focused,
}

/// For how many frames the focus waits for its widget.  Buttons aren't there while they are pressed.
const PATIENCE: u8 = 12;

/// Which widget somebody is at.
#[derive(Default)]
pub struct Focus {
    /// What was there in the last frame, and what is there in this one until now
    before: Vec<Widget>,
    now: Vec<Widget>,
    at: Option<Widget>,
    missing: u8,
    /// A window that gets the focus as soon as there's something in it, and how long it can still take
    next: Option<(Ptr, u8)>,
    /// Where it was in other windows
    memory: Vec<Widget>,
    pub actions: Actions,
    /// The widget at the focus uses the directions itself, such as an open list
    pub is_held: bool,
}

impl Focus {
    /// Starts a frame.  Returns true if the focus is in another window now, and then what is held should be ignored.
    pub fn begin_frame(&mut self, actions: Actions) -> bool {
        self.before = std::mem::take(&mut self.now);
        let top = self.top_layer();
        self.before.retain(|widget| widget.layer == top);
        self.actions = actions;
        let is_held = std::mem::take(&mut self.is_held);
        if self.find() {
            self.actions = Actions::NONE;
            return true;
        }
        if !is_held {
            self.walk();
        }
        false
    }

    fn top_layer(&self) -> u8 {
        self.before.iter().map(|widget| widget.layer).max().unwrap_or(0)
    }

    /// Looks for the widget of the focus.  Returns true if it's in another window now.
    fn find(&mut self) -> bool {
        if let Some((window, patience)) = self.next.take() {
            let widgets: Vec<Widget> = self.before.iter().filter(|widget| widget.window == window).copied().collect();
            if !widgets.is_empty() {
                self.enter(&widgets);
                return true;
            }
            self.next = patience.checked_sub(1).map(|patience| (window, patience));
        }
        if let Some(at) = self.at {
            if let Some(same) = self.before.iter().find(|widget| widget.is_same(&at)) {
                (self.at, self.missing) = (Some(*same), 0);
                return false;
            }
            if self.before.iter().any(|widget| widget.is_beside(&at)) {
                self.missing += 1;
                if self.missing > PATIENCE {
                    let same_number = self
                        .before
                        .iter()
                        .find(|widget| widget.is_beside(&at) && (widget.item, widget.kind) == (at.item, at.kind));
                    self.at = same_number.copied().or_else(|| least(&self.before, |widget| Some(widget.distance(&at))));
                    self.missing = 0;
                }
                return false;
            }
        }
        if self.before.is_empty() {
            // Everything was closed
            self.remember();
            return self.at.take().is_some();
        }
        self.enter(&self.before.clone());
        true
    }

    /// Goes to the best one of these widgets, which are in other windows.
    fn enter(&mut self, widgets: &[Widget]) {
        self.remember();
        let find = |first: First| widgets.iter().find(move |widget| widget.first == first);
        let known = |is_it: fn(&Widget, &Widget) -> bool| {
            self.memory.iter().rev().find_map(|place| widgets.iter().find(|widget| is_it(place, widget)))
        };
        let known = known(Widget::is_same).or_else(|| known(Widget::is_like));
        let first = find(First::Always).or(known).or(find(First::Usually)).copied();
        self.at = first.or(first_of(widgets));
        self.missing = 0;
    }

    /// Goes to a window that has just opened, when it draws something to pick.
    pub fn go_to_window(&mut self, window: Ptr) {
        self.next = Some((window, PATIENCE));
    }

    fn remember(&mut self) {
        const MOST: usize = 24;
        if let Some(at) = self.at {
            self.memory.retain(|place| !(place.script == at.script && place.layer == at.layer));
            self.memory.push(at);
            if self.memory.len() > MOST {
                self.memory.remove(0);
            }
        }
    }

    /// Goes to other widgets.
    fn walk(&mut self) {
        for way in Action::DIRECTIONS {
            let Some(at) = self.at else { return };
            let is_its_own = match at.kind {
                Kind::Slider => !way.is_vertical(),
                Kind::Scroll => way.is_vertical(),
                _ => false,
            };
            if !is_its_own && self.actions.take(way) {
                self.at = next_to(&self.before, &at, way).or(self.at);
            }
        }
        for way in [Action::Previous, Action::Next] {
            let Some(at) = self.at else { return };
            if self.actions.has(way) {
                if let Some(widget) = next_window(&self.before, &at, way) {
                    self.actions.take(way);
                    self.at = Some(widget);
                }
            }
        }
    }

    /// A widget is drawn.
    pub fn add(&mut self, widget: Widget) -> Look {
        self.now.push(widget);
        if self.before.first().is_some_and(|top| top.layer > widget.layer) {
            Look::Covered
        } else if self.at.is_some_and(|at| at.is_same(&widget)) {
            Look::Focused
        } else {
            Look::Normal
        }
    }

    /// Goes to a widget that was picked in another way.  Returns false if it isn't there.
    pub fn go_to(&mut self, window: Ptr, item: u16) -> bool {
        let widget = self.before.iter().find(|widget| (widget.window, widget.item) == (window, item)).copied();
        if widget.is_some() {
            (self.at, self.missing) = (widget, 0);
        }
        widget.is_some()
    }

    /// Where the focus is, if that was drawn in this frame.
    pub fn place(&self) -> Option<Widget> {
        let at = self.at?;
        self.now.iter().find(|widget| widget.is_same(&at)).copied()
    }

    #[cfg(test)]
    pub(crate) fn widget_area_for_test(&self, window: Ptr, item: u16) -> Option<[f32; 4]> {
        self.now.iter().find(|widget| (widget.window, widget.item) == (window, item)).map(|widget| widget.area)
    }

    /// The focused widget in a particular window, including before it is redrawn.
    pub fn item_in(&self, window: Ptr) -> Option<u16> {
        self.at.filter(|widget| widget.window == window).map(|widget| widget.item)
    }

    /// The window where it is.
    pub fn window(&self) -> Option<Ptr> {
        self.at.map(|at| at.window)
    }

    /// Whether the actions for that go to another window.
    pub fn has_more_windows(&self) -> bool {
        self.at.is_some_and(|at| next_window(&self.before, &at, Action::Next).is_some())
    }

    /// Whether there was something to pick in the last frame.
    pub fn is_used(&self) -> bool {
        !self.before.is_empty() || !self.now.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(window: Ptr, item: u16, [x, y]: [f32; 2]) -> Widget {
        Widget { window, script: window, item, area: [x, y, x + 20.0, y + 10.0], ..Default::default() }
    }

    fn pressed(action: Action) -> Actions {
        Actions::from([action])
    }

    /// Shows the same widgets for a frame.  Returns the number of the one with the focus.
    fn show(focus: &mut Focus, actions: Actions, widgets: &[Widget]) -> Option<u16> {
        focus.begin_frame(actions);
        let looks: Vec<Look> = widgets.iter().map(|widget| focus.add(*widget)).collect();
        looks.iter().position(|look| *look == Look::Focused).map(|i| widgets[i].item)
    }

    /// Shows them for long enough to have a focus.
    fn open(widgets: &[Widget]) -> Focus {
        let mut focus = Focus::default();
        show(&mut focus, Actions::NONE, widgets);
        show(&mut focus, Actions::NONE, widgets);
        focus
    }

    #[test]
    fn explicit_window_item_reaches_a_row_without_vertical_overlap() {
        let widgets = [button(1, 20, [0., 0.]), button(1, 60, [50., 45.]), button(2, 20, [0., 0.])];
        let mut focus = open(&widgets[..2]);
        assert!(focus.go_to(1, 60));
        assert_eq!(focus.item_in(1), Some(60));
        assert!(next_to(&widgets[..2], &widgets[1], Action::Left).is_none(), "generic geometric row cannot cross");
        assert_eq!(focus.item_in(2), None);
        assert!(!focus.go_to(1, 21), "unregistered unknown row cannot receive focus");
        assert!(focus.go_to(1, 20));
        assert_eq!(focus.item_in(1), Some(20));
    }
    #[test]
    fn it_goes_back_to_where_it_was_last() {
        let (bag, helper) = (button(1, 0, [0.0, 0.0]), button(2, 0, [0.0, 50.0]));
        let question = Widget { layer: 1, ..button(2, 1, [0.0, 50.0]) };
        let mut focus = open(&[bag]);
        focus.go_to_window(2);
        for widgets in [vec![bag, helper], vec![bag, helper, question], vec![bag, helper]] {
            show(&mut focus, Actions::NONE, &widgets);
            show(&mut focus, Actions::NONE, &widgets);
        }
        assert_eq!(focus.window(), Some(2));
    }

    #[test]
    fn it_knows_a_window_that_was_closed_and_opened_again() {
        let menu = |window| [0, 1, 2].map(|i| Widget { script: 9, ..button(window, i, [0.0, i as f32 * 12.0]) });
        let mut focus = open(&menu(1));
        assert_eq!(show(&mut focus, pressed(Action::Down), &menu(1)), Some(1));
        for widgets in [&[button(2, 0, [0.0, 0.0])][..], &menu(3)] {
            show(&mut focus, Actions::NONE, widgets);
            show(&mut focus, Actions::NONE, widgets);
        }
        assert_eq!(show(&mut focus, Actions::NONE, &menu(3)), Some(1));
    }

    #[test]
    fn a_new_window_can_get_the_focus() {
        let (bag, helper) = (button(1, 0, [0.0, 0.0]), button(2, 0, [0.0, 50.0]));
        let mut focus = open(&[bag]);
        focus.go_to_window(2);
        assert_eq!(show(&mut focus, Actions::NONE, &[bag]), Some(0));
        focus.begin_frame(Actions::NONE);
        assert_eq!(focus.window(), Some(1));
        show(&mut focus, Actions::NONE, &[bag, helper]);
        show(&mut focus, Actions::NONE, &[bag, helper]);
        assert_eq!(focus.window(), Some(2));
        // It goes back when that one is closed
        show(&mut focus, Actions::NONE, &[bag]);
        show(&mut focus, Actions::NONE, &[bag]);
        assert_eq!(focus.window(), Some(1));
    }

    #[test]
    fn directions_repeat_when_they_are_held() {
        let mut held = Held::default();
        let down = pressed(Action::Down);
        assert_eq!(held.update(down, down, 1000), down);
        let repeats: Vec<u32> =
            (1010..1800).step_by(10).filter(|now| !held.update(down, Actions::NONE, *now).is_empty()).collect();
        assert_eq!(repeats, [1380, 1510, 1640, 1770]);

        let confirm = pressed(Action::Confirm);
        assert_eq!(held.update(confirm, confirm, 2000), confirm);
        assert!((2010..5000).all(|now| held.update(confirm, Actions::NONE, now).is_empty()), "only once");
    }

    #[test]
    fn short_taps_count_and_what_was_held_before_does_not() {
        let mut held = Held::default();
        let confirm = pressed(Action::Confirm);
        assert_eq!(held.update(Actions::NONE, confirm, 0), confirm, "it was let go in the same frame");

        held.update(confirm, confirm, 10);
        held.ignore();
        assert!(held.held().is_empty());
        assert_eq!(held.update(confirm, Actions::NONE, 20), Actions::NONE);
        held.update(Actions::NONE, Actions::NONE, 30);
        assert_eq!(held.update(confirm, confirm, 40), confirm);
    }

    #[test]
    fn there_is_only_one_direction_at_a_time() {
        let mut held = Held::default();
        let right = pressed(Action::Right);
        held.update(right, right, 0);
        let both = right.and(pressed(Action::Down));
        assert_eq!(held.update(both, Actions::NONE, 10), Actions::NONE, "right goes on");
        assert_eq!(held.held(), right);
    }

    #[test]
    fn sticks_do_not_tremble() {
        let up = pressed(Action::Up);
        assert_eq!(stick([0.0, -0.5], Actions::NONE), Actions::NONE);
        assert_eq!(stick([0.0, -0.6], Actions::NONE), up);
        assert_eq!(stick([0.0, -0.4], up), up);
        assert_eq!(stick([0.0, -0.3], up), Actions::NONE);
        assert_eq!(stick([0.6, -0.7], Actions::NONE), up, "the longer one");
        assert!(stick([0.7, -0.6], up).has(Action::Up), "the one from before");
    }

    #[test]
    fn escape_is_used_up_as_a_whole() {
        let mut actions = Actions::from([Action::Back, Action::Menu, Action::Confirm]);
        assert!(actions.take(Action::Back));
        assert!(!actions.take(Action::Menu));
        assert!(actions.take(Action::Confirm));
        assert!(!actions.take(Action::Confirm));
    }

    #[test]
    fn it_goes_through_columns_and_starts_again() {
        let column = [0, 1, 2].map(|i| button(1, i, [0.0, i as f32 * 12.0]));
        let mut focus = open(&column);
        let places = [Action::Down, Action::Down, Action::Down, Action::Up]
            .map(|way| show(&mut focus, pressed(way), &column).unwrap());
        assert_eq!(places, [1, 2, 0, 2]);
        assert_eq!(show(&mut focus, pressed(Action::Left), &column), Some(2), "nothing is there");
    }

    #[test]
    fn it_goes_through_rows_and_grids() {
        // 0 1 2
        // 3 4 5
        //  666
        let mut grid: Vec<Widget> =
            (0..6).map(|i| button(1, i, [(i % 3) as f32 * 22.0, (i / 3) as f32 * 12.0])).collect();
        grid.push(Widget { area: [0.0, 24.0, 64.0, 34.0], ..button(1, 6, [0.0, 0.0]) });
        let mut focus = open(&grid);
        let ways = [Action::Right, Action::Down, Action::Right, Action::Right, Action::Down, Action::Down];
        assert_eq!(ways.map(|way| show(&mut focus, pressed(way), &grid).unwrap()), [1, 4, 5, 3, 6, 0]);
    }

    #[test]
    fn it_goes_from_window_to_window() {
        let widgets = [
            button(1, 0, [0.0, 0.0]),
            button(1, 1, [0.0, 12.0]),
            button(2, 0, [100.0, 0.0]),
            button(3, 0, [0.0, 100.0]),
        ];
        let mut focus = open(&widgets);
        show(&mut focus, pressed(Action::Down), &widgets);
        let mut turn = |way| {
            show(&mut focus, pressed(way), &widgets);
            focus.place().unwrap().window
        };
        assert_eq!([turn(Action::Next), turn(Action::Next), turn(Action::Next)], [2, 3, 1]);
        assert_eq!(turn(Action::Previous), 3);
    }

    #[test]
    fn a_question_covers_the_rest_and_the_focus_comes_back() {
        let behind = [0, 1, 2].map(|i| button(1, i, [0.0, i as f32 * 12.0]));
        let mut focus = open(&behind);
        assert_eq!(show(&mut focus, pressed(Action::Down), &behind), Some(1));

        let mut question = behind.to_vec();
        let answer = |i: u16, first| Widget { layer: 1, first, ..button(1, 10 + i, [i as f32 * 22.0, 6.0]) };
        question.extend([answer(0, First::No), answer(1, First::Always)]);
        show(&mut focus, Actions::NONE, &question);
        assert!(focus.begin_frame(pressed(Action::Confirm)), "it's somewhere else");
        assert!(focus.actions.is_empty(), "nobody saw the question yet");
        assert_eq!(focus.add(question[1]), Look::Covered);
        assert_eq!(focus.add(question[3]), Look::Normal);
        assert_eq!(focus.add(question[4]), Look::Focused);

        show(&mut focus, Actions::NONE, &behind);
        assert_eq!(show(&mut focus, Actions::NONE, &behind), Some(1));
    }

    #[test]
    fn pressed_buttons_and_moved_windows_keep_the_focus() {
        let widgets = [0, 1, 2].map(|i| button(1, i, [0.0, i as f32 * 12.0]));
        let mut focus = open(&widgets);
        show(&mut focus, pressed(Action::Down), &widgets);
        for _ in 0..PATIENCE {
            assert_eq!(show(&mut focus, Actions::NONE, &[widgets[0], widgets[2]]), None);
        }
        let moved = widgets.map(|widget| Widget {
            origin: [50.0, 30.0],
            area: std::array::from_fn(|i| widget.area[i] + [50.0, 30.0][i % 2]),
            ..widget
        });
        show(&mut focus, Actions::NONE, &moved);
        assert_eq!(show(&mut focus, Actions::NONE, &moved), Some(1));

        // What went away for good leaves it to what is near
        for _ in 0..=PATIENCE {
            show(&mut focus, Actions::NONE, &[moved[2]]);
        }
        assert_eq!(show(&mut focus, Actions::NONE, &[moved[2]]), Some(2));
    }

    #[test]
    fn sliders_use_their_directions() {
        let widgets = [Widget { kind: Kind::Slider, ..button(1, 0, [0.0, 0.0]) }, button(1, 1, [0.0, 12.0])];
        let mut focus = open(&widgets);
        focus.begin_frame(pressed(Action::Right));
        assert!(focus.actions.take(Action::Right), "the slider can have it");
        focus.add(widgets[0]);
        focus.add(widgets[1]);
        assert_eq!(show(&mut focus, pressed(Action::Down), &widgets), Some(1));

        assert_eq!([slide(100, 1), slide(100, -1), slide(250, 1), slide(3, -1)], [112, 80, 255, 0]);
        assert_eq!(slide(slide(0, 16), -16), 0);
    }

    #[test]
    fn open_lists_use_all_directions() {
        let widgets = [0, 1].map(|i| button(1, i, [0.0, i as f32 * 12.0]));
        let mut focus = open(&widgets);
        focus.is_held = true;
        focus.begin_frame(pressed(Action::Down));
        assert!(focus.actions.has(Action::Down));
        assert_eq!(focus.add(widgets[0]), Look::Focused);
    }

    #[test]
    fn it_ends_with_the_last_window() {
        let widgets = [0, 1].map(|i| button(1, i, [0.0, i as f32 * 12.0]));
        let mut focus = open(&widgets);
        show(&mut focus, pressed(Action::Down), &widgets);
        focus.begin_frame(Actions::NONE);
        assert!(focus.is_used(), "the last frame still had it");
        assert!(focus.begin_frame(Actions::NONE), "what is held isn't for what comes next");
        assert!(!focus.is_used() && focus.place().is_none());

        show(&mut focus, Actions::NONE, &widgets);
        assert_eq!(show(&mut focus, Actions::NONE, &widgets), Some(1), "it remembers the place");
    }

    #[test]
    fn it_can_follow_the_mouse() {
        let widgets = [0, 1, 2].map(|i| button(1, i, [0.0, i as f32 * 12.0]));
        let mut focus = open(
            &widgets
                .map(|widget| Widget { first: if widget.item == 1 { First::Usually } else { First::No }, ..widget }),
        );
        assert_eq!(focus.place().unwrap().item, 1);
        focus.go_to(1, 2);
        assert_eq!(show(&mut focus, Actions::NONE, &widgets), Some(2));
    }
}
