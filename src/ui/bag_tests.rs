// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What players do with their items in the inventory, with `WBAG.SRC` and the scripts of the items.

use crate::prelude::*;
use crate::world::test_room::TestRoom;

// Numbers of items
const SHORT_SWORD: u16 = 144;
const HEAL: u16 = 34;
const ICE_BRAND: u16 = 255;
const MYSTIC_ICE: u16 = 381;

// Slots, as the scripts count them
const FIRST: i32 = 224;
const LEFT: i32 = 242;
const RIGHT: i32 = 243;
const HEAD: i32 = 246;

// What the list has, as in WBAG.SRC
const SELL: i32 = 1;
const USE: i32 = 2;
const TO_RIGHT: i32 = 4;
const TAKE_OFF: i32 = 8;
const GIVE: i32 = 10;
const DISCARD: i32 = 11;

/// A player with one item in the first slot, and nothing in the hands.
fn player_with(item: u16) -> (TestRoom, Character, Window) {
    let mut room = TestRoom::new();
    let player = room.spawn_player([0.0, 0.0], if item == ICE_BRAND || item == MYSTIC_ICE { 5 } else { 0 });
    for i in 0..16 {
        room.mem.set_item(player.item(i), 0);
    }
    for stat in [player.strength(), player.dexterity(), player.intelligence(), player.mana(), player.mana_max()] {
        room.mem[stat] = 50;
    }
    let window = room.open_status(player);
    for slot in [LEFT, RIGHT] {
        put(&mut room, player, slot, 0);
    }
    put(&mut room, player, FIRST, item);
    (room, player, window)
}

fn put(room: &mut TestRoom, ch: Character, slot: i32, item: u16) {
    room.put_item(ch.ptr() + slot as u32, item as i32);
}

fn item(room: &TestRoom, ch: Character, slot: i32) -> u16 {
    room.item_at(ch.ptr() + slot as u32)
}

impl TestRoom {
    /// Asks a function of WBAG something about the player.
    fn bag(&mut self, window: Window, function: &str, arguments: &[i32]) -> bool {
        self.call_as(window.ptr(), &format!("WBAG.{function}"), arguments) != 0
    }
}

#[test]
fn a_sword_goes_to_a_hand_and_back() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    let ptr = player.ptr() as i32;
    assert!(room.bag(window, "PICK", &[FIRST]));
    assert!(!room.bag(window, "ISALLOWED", &[ptr, SELL]), "there's no shop");
    assert!(!room.bag(window, "ISALLOWED", &[ptr, TAKE_OFF]));
    assert!(!room.bag(window, "ISALLOWED", &[ptr, GIVE]), "nobody is there");
    assert!(room.bag(window, "ISALLOWED", &[ptr, TO_RIGHT]));
    room.bag(window, "DO", &[ptr, TO_RIGHT]);
    assert_eq!((item(&room, player, FIRST), item(&room, player, RIGHT)), (0, SHORT_SWORD));

    room.bag(window, "PICK", &[RIGHT]);
    assert!(!room.bag(window, "ISALLOWED", &[ptr, TO_RIGHT]), "it's already there");
    assert!(room.bag(window, "ISALLOWED", &[ptr, TAKE_OFF]));
    room.bag(window, "DO", &[ptr, TAKE_OFF]);
    assert_eq!((item(&room, player, FIRST), item(&room, player, RIGHT)), (SHORT_SWORD, 0));
}

#[test]
fn weak_players_cannot_hold_everything() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    let fits = [player.ptr() as i32, SHORT_SWORD as i32, RIGHT];
    assert!(room.bag(window, "FITS", &fits));
    assert!(!room.bag(window, "FITS", &[fits[0], fits[1], HEAD]), "it isn't a hat");
    room.mem[player.strength()] = 0;
    room.mem[player.dexterity()] = 0;
    assert!(!room.bag(window, "FITS", &fits));
}

#[test]
fn a_full_bag_keeps_what_is_worn() {
    let (mut room, player, window) = player_with(HEAL);
    let ptr = player.ptr() as i32;
    (0..16).for_each(|i| put(&mut room, player, FIRST + i, HEAL));
    put(&mut room, player, RIGHT, SHORT_SWORD);
    room.bag(window, "PICK", &[RIGHT]);
    assert!(!room.bag(window, "DO", &[ptr, TAKE_OFF]));
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD);
}

#[test]
fn potions_are_used_up() {
    let (mut room, player, window) = player_with(HEAL);
    room.mem[player.hits_max()] = 20;
    room.mem[player.hits()] = 5;
    room.bag(window, "PICK", &[FIRST]);
    assert!(room.bag(window, "ISALLOWED", &[player.ptr() as i32, USE]));
    room.bag(window, "DO", &[player.ptr() as i32, USE]);
    assert_eq!(item(&room, player, FIRST), 0);
    assert!(room.mem[player.hits()] > 5);
}

#[test]
fn helpers_get_items_until_their_bag_is_full() {
    let (mut room, player, window) = player_with(HEAL);
    let helper = room.spawn("CSQUIRE", [6.0, 0.0], TEAM_GOOD, 0);
    room.mem.set(helper.owner(), player.number());
    room.mem[helper.hits()] = 10;
    (0..8).for_each(|i| put(&mut room, helper, FIRST + i, 0));
    let [ptr, other] = [player.ptr() as i32, helper.ptr() as i32];

    room.bag(window, "PICK", &[FIRST]);
    assert!(room.bag(window, "ISALLOWED", &[ptr, GIVE]));
    room.bag(window, "GIVETO", &[ptr, other]);
    assert_eq!((item(&room, player, FIRST), item(&room, helper, FIRST)), (0, HEAL));

    (0..8).for_each(|i| put(&mut room, helper, FIRST + i, HEAL));
    put(&mut room, player, FIRST, HEAL);
    room.bag(window, "PICK", &[FIRST]);
    assert!(!room.bag(window, "GIVETO", &[ptr, other]));
    assert_eq!(item(&room, player, FIRST), HEAL, "it doesn't get lost");
}

#[test]
fn an_orb_waits_for_an_item_and_can_be_called_off() {
    let (mut room, player, window) = player_with(MYSTIC_ICE);
    let ptr = player.ptr() as i32;
    room.mem[player.intelligence()] = 0;
    room.mem.set(player.money(), 1000);
    put(&mut room, player, RIGHT, SHORT_SWORD);
    let gold = room.call("IBRAND.ENCHANTGOLD", &[SHORT_SWORD as i32, (SHORT_SWORD | 3) as i32]);
    assert!(gold > 0 && gold < 1000, "actual tier fee must be positive");
    room.bag(window, "PICK", &[FIRST]);
    room.bag(window, "DO", &[ptr, USE]);
    assert!(room.script.enchant_cursor_active);
    assert!(room.bag(window, "GOBACK", &[]));
    assert!(!room.script.enchant_cursor_active);
    assert!(!room.bag(window, "GOBACK", &[]), "now the window closes");
    assert_eq!(room.mem[player.mana()], 50, "cancel costs no mana");
    assert_eq!(room.mem.get(player.money()), 1000, "cancel costs no gold");
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD);

    room.bag(window, "PICK", &[FIRST]);
    room.bag(window, "DO", &[ptr, USE]);
    room.bag(window, "PICK", &[RIGHT]);
    assert_eq!(room.script.enchant_cursor_target_item as i32, RIGHT);
    assert_eq!(room.mem[player.mana()], 34, "approved Ice Brand uses 16 regular mana");
    assert_eq!(room.mem[player.mana_tapped()], 0, "no permanent mana tap");
    assert_eq!(room.mem.get(player.money()), 1000 - gold as u16);
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD | 3, "successful ice enchantment");
    assert_eq!(item(&room, player, FIRST), MYSTIC_ICE, "orbs stay");
}

#[test]
fn nobody_throws_away_what_cannot_be_sold() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    let ptr = player.ptr() as i32;
    room.bag(window, "PICK", &[FIRST]);
    assert!(room.bag(window, "ISALLOWED", &[ptr, DISCARD]));
    room.bag(window, "DO", &[ptr, DISCARD]);
    assert_eq!(item(&room, player, FIRST), SHORT_SWORD, "there's a question first");
}

// The new flow uses the same native swap as the action list. Both controller
// confirmation and a mouse click without dragging enter SelectSlot.
#[test]
fn direct_pick_equips_either_hand_and_returns_the_old_item() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    let ptr = player.ptr() as i32;
    assert!(room.bag(window, "SELECTSLOT", &[FIRST, 1]));
    assert_eq!(item(&room, player, FIRST), SHORT_SWORD, "selection does not move the item");
    assert!(room.bag(window, "CANPLACE", &[ptr, LEFT]));
    assert!(room.bag(window, "CANPLACE", &[ptr, RIGHT]));
    assert!(!room.bag(window, "CANPLACE", &[ptr, HEAD]));
    assert!(room.bag(window, "SELECTSLOT", &[LEFT, 1]));
    assert_eq!((item(&room, player, FIRST), item(&room, player, LEFT)), (0, SHORT_SWORD));

    put(&mut room, player, FIRST, 184); // hammer
    assert!(room.bag(window, "SELECTSLOT", &[FIRST, 1]));
    assert!(room.bag(window, "SELECTSLOT", &[LEFT, 1]));
    assert_eq!((item(&room, player, FIRST), item(&room, player, LEFT)), (SHORT_SWORD, 184));
    assert!(room.bag(window, "SELECTSLOT", &[FIRST, 1]));
    assert!(room.bag(window, "SELECTSLOT", &[RIGHT, 1]));
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD);
    assert!(room.bag(window, "SELECTSLOT", &[RIGHT, 1]));
    assert!(room.bag(window, "SELECTSLOT", &[FIRST, 1]));
    assert_eq!((item(&room, player, FIRST), item(&room, player, RIGHT)), (SHORT_SWORD, 0));
}

#[test]
fn direct_pick_refuses_invalid_slots_and_cancels_without_loss() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    let ptr = player.ptr() as i32;
    assert!(room.bag(window, "SELECTSLOT", &[FIRST, 1]));
    assert!(!room.bag(window, "SELECTSLOT", &[HEAD, 1]));
    assert_eq!(item(&room, player, FIRST), SHORT_SWORD);
    room.mem[player.strength()] = 0;
    room.mem[player.dexterity()] = 0;
    assert!(!room.bag(window, "CANPLACE", &[ptr, RIGHT]));
    assert!(!room.bag(window, "SELECTSLOT", &[RIGHT, 1]));
    assert!(room.bag(window, "GOBACK", &[]));
    assert_eq!((item(&room, player, FIRST), item(&room, player, RIGHT)), (SHORT_SWORD, 0));
    assert!(!room.bag(window, "GOBACK", &[]));
}

#[test]
fn quick_pick_does_not_replace_two_occupied_hands_or_special_items() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    put(&mut room, player, LEFT, 48); // shield, left only
    assert!(room.bag(window, "QUICK", &[FIRST, 1]));
    assert_eq!(item(&room, player, FIRST), SHORT_SWORD, "even an empty hand requires a choice");
    assert_eq!(item(&room, player, RIGHT), 0);
    assert!(room.bag(window, "SELECTSLOT", &[RIGHT, 1]));
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD);
    assert_eq!(item(&room, player, LEFT), 48);
    put(&mut room, player, FIRST, 184);
    assert!(room.bag(window, "QUICK", &[FIRST, 1]));
    assert_eq!(item(&room, player, FIRST), 184, "requires an explicit occupied hand");
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD);
    assert_eq!(item(&room, player, LEFT), 48);
    assert!(room.bag(window, "SELECTSLOT", &[RIGHT, 1]));
    assert_eq!((item(&room, player, FIRST), item(&room, player, RIGHT)), (SHORT_SWORD, 184));

    // Same quick action on a piece of armor goes to its sole compatible slot.
    put(&mut room, player, FIRST, 64);
    assert!(room.bag(window, "QUICK", &[FIRST, 1]));
    assert_eq!(item(&room, player, HEAD), 64);
    assert!(room.bag(window, "QUICK", &[HEAD, 1]));
    assert_eq!(item(&room, player, FIRST), 64);
    // A shield or bow is restricted to the left hand, as before.
    put(&mut room, player, FIRST, 56);
    assert!(room.bag(window, "QUICK", &[FIRST, 1]));
    assert_eq!(item(&room, player, FIRST), 56, "even a bow asks for its left slot");
    assert!(!room.bag(window, "CANPLACE", &[player.ptr() as i32, RIGHT]));
    assert!(room.bag(window, "CANPLACE", &[player.ptr() as i32, LEFT]));
    assert!(room.bag(window, "SELECTSLOT", &[LEFT, 1]));
    assert_eq!((item(&room, player, LEFT), item(&room, player, RIGHT)), (56, 184));
}

#[test]
fn quick_takeoff_refuses_full_bag_and_quick_use_drinks_potions() {
    let (mut room, player, window) = player_with(HEAL);
    for i in 0..16 {
        put(&mut room, player, FIRST + i, HEAL);
    }
    put(&mut room, player, RIGHT, SHORT_SWORD);
    assert!(!room.bag(window, "QUICK", &[RIGHT, 1]));
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD);
    room.mem[player.hits_max()] = 20;
    room.mem[player.hits()] = 5;
    assert!(room.bag(window, "QUICK", &[FIRST, 1]));
    assert!(room.mem[player.hits()] > 5);
    assert!(room.bag(window, "QUICK", &[RIGHT, 1]));
    assert_eq!((item(&room, player, FIRST), item(&room, player, RIGHT)), (SHORT_SWORD, 0));
}

#[test]
fn direct_context_retains_giving_and_compact_panel_fallback() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    let helper = room.spawn("CSQUIRE", [6.0, 0.0], TEAM_GOOD, 0);
    room.mem.set(helper.owner(), player.number());
    room.mem[helper.hits()] = 10;
    for i in 0..6 {
        put(&mut room, helper, FIRST + i, 0);
    }
    assert!(room.bag(window, "SELECTSLOT", &[FIRST, 1]));
    assert!(room.bag(window, "CONTEXT", &[RIGHT]));
    assert!(room.bag(window, "ISALLOWED", &[player.ptr() as i32, GIVE]));
    assert!(room.bag(window, "GOBACK", &[]));
    assert!(room.bag(window, "SELECTSLOT", &[FIRST, 0]), "compact view still opens actions");
    assert!(room.bag(window, "GIVETO", &[player.ptr() as i32, helper.ptr() as i32]));
    assert_eq!((item(&room, player, FIRST), item(&room, helper, FIRST)), (0, SHORT_SWORD));
}

#[test]
fn direct_selection_is_private_to_each_local_status_window() {
    let (mut room, player, first_window) = player_with(SHORT_SWORD);
    let second = room.spawn("CPLAYER", [5.0, 0.0], TEAM_GOOD, 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, second.number());
    room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
    for stat in [second.strength(), second.dexterity(), second.intelligence(), second.mana(), second.mana_max()] {
        room.mem[stat] = 50;
    }
    put(&mut room, second, FIRST, 184);
    put(&mut room, second, RIGHT, 0);
    let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
    let second_window = Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, 1.0, script, 65535)).unwrap();
    assert!(room.bag(first_window, "SELECTSLOT", &[FIRST, 1]));
    assert!(room.bag(second_window, "SELECTSLOT", &[FIRST, 1]));
    assert!(room.bag(second_window, "SELECTSLOT", &[RIGHT, 1]));
    assert_eq!(item(&room, second, RIGHT), 184);
    assert_eq!(item(&room, player, FIRST), SHORT_SWORD);
    assert!(room.bag(first_window, "SELECTSLOT", &[LEFT, 1]));
    assert_eq!(item(&room, player, LEFT), SHORT_SWORD);
}

/// The real mouse hit-test in RowIcon, with a fixed headless window transform.
fn mouse_icon(room: &mut TestRoom, window: Window, slot: i32, x: f32, button: Option<usize>) {
    room.script.script_window_x = 10.0;
    room.script.script_window_y = 10.0;
    room.script.script_window_scale = 8.0;
    room.script.current_object_item = 100;
    room.input.mouse_x = 10.0 + (x + 1.0) * 8.0;
    room.input.mouse_y = 18.0;
    room.input.mouse_last_object = window.ptr();
    room.input.mouse_last_item = 100;
    room.input.mouse_is_elsewhere = false;
    room.input.mouse_pressed = [false; 4];
    room.input.mouse_down = [0; 4];
    if let Some(button) = button {
        room.input.mouse_pressed[button] = true;
        room.input.mouse_down[button] = 1;
    }
    // The interpreter keeps integer and float parameters in separate arrays.
    let function = crate::script::compiler::function_place(&**room, b"WSTATUS", b"ROWICON").unwrap();
    let run = room.file("WSTATUS", SDF_FILE_IS_RUN);
    room.script.current_object_data = window.ptr();
    room.menu_set(0, 255);
    let stack = room.mem.enter();
    let ints = room.mem.alloca(4);
    let floats = room.mem.alloca(8);
    room.mem.set_i32(ints, slot);
    room.mem.set_f32(floats, x);
    room.mem.set_f32(floats + 4, 0.0);
    room.run_script(run + function as u32, run, 1, ints, 2, floats);
    room.mem.leave(stack);
    println!(
        "mouse icon {slot} returned {}, item {} current {} last {} cur obj {} last obj {} expected {}, stat3={}",
        room.script.return_int,
        room.script.current_object_item,
        room.input.mouse_current_item,
        room.input.mouse_last_item,
        room.input.mouse_current_object,
        room.input.mouse_last_object,
        window.ptr(),
        room.mem.get(window.stat(3))
    );
}

#[test]
fn mouse_click_then_click_equips_and_right_click_takes_off() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    room.mem.set(window.stat(1), 0x0101);
    mouse_icon(&mut room, window, FIRST, 0.0, Some(0));
    assert_eq!(room.mem.get(window.stat(3)) >> 8, FIRST as u16, "left press starts classic drag");
    room.input.mouse_down[0] = 0;
    room.input.mouse_pressed[0] = false;
    room.call_as(window.ptr(), "WSTATUS.SPECIALDRAGDROPSTUFF", &[]);
    mouse_icon(&mut room, window, FIRST, 0.0, None);
    assert_eq!(room.mem.get(window.stat(15)) & 255, 6, "click without drag selects");
    mouse_icon(&mut room, window, RIGHT, 4.0, Some(0));
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD);
    mouse_icon(&mut room, window, RIGHT, 4.0, Some(1));
    assert_eq!((item(&room, player, FIRST), item(&room, player, RIGHT)), (SHORT_SWORD, 0));
}

#[test]
fn controller_menu_confirm_selects_and_configured_action_equips() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.engine.play_game_active = true;
    // A native offscreen display (the playtest backend never opens a window).
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("inventory-native");
    std::fs::create_dir_all(&output).unwrap();
    let inputs = output.join("input.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(playtest::active());
    assert!(room.display_setup((1440, 900), false));
    room.display_load_all_textures();
    playtest::stop_recording_for_benchmark();
    room.menu = Default::default();
    room.engine.play_game_active = true;
    room.input.mouse_is_elsewhere = true;
    room.input.mouse_x = 450.0;
    room.input.mouse_last_x = 450.0;
    room.input.mouse_y = 270.0;
    room.input.mouse_last_y = 270.0;
    room.input.mouse_current_object = 0;
    room.input.mouse_last_object = 0;
    room.call_as(window.ptr(), "WSTATUS.OPENPANELS", &[window.ptr() as i32, player.ptr() as i32]);
    println!(
        "opened panels; gem2={}, is_open={}",
        room.mem.get(window.stat(1)) >> 8,
        room.mem.get(window.stat(15)) >> 8
    );
    assert_eq!(room.mem.get(window.stat(1)) >> 8, 1, "the headless HD view fits both panels");
    room.mem.set(window.x(), 100.0);
    room.mem.set(window.y(), 20.0);
    put(&mut room, player, LEFT, 48); // shield remains on the left
    room.input.player_device_button[0][0] = 3;
    room.input.player_device_button[0][1] = 2;
    room.input.player_device_button[0][2] = 1;
    room.input.player_device_button[0][3] = 4;
    let picture = |room: &mut TestRoom, name: &str| {
        gl::skip(false);
        room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
        display_zbuffer_write_on();
        room.display_clear_buffers();
        room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();
        display_texture_on();
        display_blend_trans();
        display_cull_on();
        room.windows_update();
        playtest::drawing::save_picture(output.join(name).to_str().unwrap()).unwrap();
    };
    // Draw the real widget and send the menu Confirm action, then a mapped combat button.
    room.windows_update();
    picture(&mut room, "01-before.bmp");
    let status_script = room.file("WSTATUS", SDF_FILE_IS_RUN);
    use crate::ui::focus::Action;
    assert!(room.action_at_widget_for_test(0, window.ptr(), 110, Action::Confirm));
    room.fast_run_script(status_script, FAST_FUNCTION_REFRESH, window.ptr());
    assert_eq!(room.mem.get(window.stat(15)) & 255, 6, "Confirm selected the first bag slot");
    assert_eq!(item(&room, player, FIRST), SHORT_SWORD);
    picture(&mut room, "02-selected.bmp");
    // The combat-right shortcut can be rebound; simulate the gamepad's configured X.
    room.input.player_device_button[0][0] = 4;
    room.input.player_device_button[0][1] = 3;
    room.input.player_device_button[0][2] = 1;
    room.input.player_device_button[0][3] = 2;
    room.input.joystick_button_pressed[0][3] = true;
    room.input_update();
    assert_eq!(room.player_input(0, 1), 1);
    assert!(room.bag(window, "HANDLEACTIONSELECTION", &[player.ptr() as i32, 0]));
    room.input.joystick_button_pressed[0].fill(false);
    picture(&mut room, "03-equipped.bmp");
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD);
    assert_eq!(item(&room, player, LEFT), 48);
    put(&mut room, player, FIRST, 184);
    assert!(room.bag(window, "SELECTSLOT", &[FIRST, 1]));
    picture(&mut room, "04-replace-selected.bmp");
    assert!(room.bag(window, "SELECTSLOT", &[RIGHT, 1]));
    picture(&mut room, "05-replaced.bmp");
    assert_eq!(
        (item(&room, player, FIRST), item(&room, player, LEFT), item(&room, player, RIGHT)),
        (SHORT_SWORD, 48, 184),
        "the old weapon returns to the bag, shield stays"
    );
    // Enchantments are now Mystic player abilities. Keep the native quick-equip regression.
    room.mem[player.class()] = 5;
    room.run_function(player, FAST_FUNCTION_MODELSETUP);
    put(&mut room, player, FIRST + 1, ICE_BRAND);
    assert!(room.bag(window, "QUICK", &[FIRST + 1, 1]));
    picture(&mut room, "06-orb-four-slots.bmp");
    assert!(!room.script.enchant_cursor_active, "Quick does not cast an enchantment");
    // Capture a real Portuguese inventory tooltip after the control regression.
    room.mem[player.class()] = 4;
    room.run_function(player, FAST_FUNCTION_MODELSETUP);
    room.engine.language_file[6] = room.file("PTBR", SDF_FILE_IS_LAN);
    room.set_language(6);
    assert_eq!(room.engine.user_language, 6);
    room.mem.set(window.stat(15), 0x0100);
    put(&mut room, player, FIRST, 133);
    put(&mut room, player, FIRST + 1, 2);
    picture(&mut room, "07-tooltip-layout.bmp");
    let [l, t, r, b] = room.widget_area_for_test(0, window.ptr(), 110).unwrap();
    room.input.mouse_is_elsewhere = false;
    room.input.mouse_x = (l + r) * 0.5;
    room.input.mouse_y = (t + b) * 0.5;
    room.input.mouse_last_object = window.ptr();
    room.input.mouse_last_item = 110;
    picture(&mut room, "08-tooltip-tame-ptbr.bmp");
    assert_eq!(item(&room, player, FIRST), 133);
    let [l, t, r, b] = room.widget_area_for_test(0, window.ptr(), 111).unwrap();
    room.input.mouse_x = (l + r) * 0.5;
    room.input.mouse_y = (t + b) * 0.5;
    room.input.mouse_last_object = window.ptr();
    room.input.mouse_last_item = 111;
    picture(&mut room, "09-tooltip-talk-ptbr.bmp");
    assert_eq!(item(&room, player, FIRST + 1), 2);
}

// Quick never silently assigns an action slot, and does not invoke spell
// DirectUsage, even for enchantment orbs that support it through the context.
#[test]
fn quick_orbs_wait_for_each_of_the_four_configured_slots() {
    let (mut room, player, window) = player_with(ICE_BRAND);
    let ptr = player.ptr() as i32;
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.input.player_device_button[0][..4].copy_from_slice(&[1, 2, 3, 4]);
    let old: [u16; 4] = std::array::from_fn(|i| item(&room, player, LEFT + i as i32));
    for selected in 0..4 {
        put(&mut room, player, FIRST, ICE_BRAND);
        assert!(room.bag(window, "QUICK", &[FIRST, 1]));
        assert!(!room.script.enchant_cursor_active);
        for slot in LEFT..=245 {
            assert!(room.bag(window, "CANPLACE", &[ptr, slot]));
        }
        room.input.joystick_button_pressed[0][selected + 1] = true;
        assert!(room.bag(window, "HANDLEACTIONSELECTION", &[ptr, 0]));
        room.input.joystick_button_pressed[0].fill(false);
        assert_eq!(item(&room, player, LEFT + selected as i32), ICE_BRAND);
        assert_eq!(item(&room, player, FIRST), old[selected]);
        put(&mut room, player, LEFT + selected as i32, old[selected]);
    }
}

#[test]
fn fixed_left_items_require_a_valid_explicit_button_and_cancel_is_safe() {
    let (mut room, player, window) = player_with(48);
    let ptr = player.ptr() as i32;
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.input.player_device_button[0][..4].copy_from_slice(&[1, 2, 3, 4]);
    for shield_or_bow in [48, 56] {
        put(&mut room, player, FIRST, shield_or_bow);
        assert!(room.bag(window, "QUICK", &[FIRST, 1]));
        assert_eq!(item(&room, player, FIRST), shield_or_bow);
        assert!(room.bag(window, "CANPLACE", &[ptr, LEFT]));
        for slot in RIGHT..=245 {
            assert!(!room.bag(window, "CANPLACE", &[ptr, slot]));
        }
        room.input.joystick_button_pressed[0][2] = true;
        assert!(room.bag(window, "HANDLEACTIONSELECTION", &[ptr, 0]));
        room.input.joystick_button_pressed[0].fill(false);
        assert_eq!(item(&room, player, FIRST), shield_or_bow);
        assert!(room.bag(window, "GOBACK", &[]));
        assert!(room.bag(window, "QUICK", &[FIRST, 1]));
        room.input.joystick_button_pressed[0][1] = true;
        room.input.joystick_button_pressed[0][2] = true;
        assert!(room.bag(window, "HANDLEACTIONSELECTION", &[ptr, 0]));
        room.input.joystick_button_pressed[0].fill(false);
        assert_eq!(item(&room, player, FIRST), shield_or_bow, "ambiguous simultaneous presses never move the item");
        room.input.joystick_button_pressed[0][1] = true;
        assert!(room.bag(window, "HANDLEACTIONSELECTION", &[ptr, 0]));
        room.input.joystick_button_pressed[0].fill(false);
        assert_eq!(item(&room, player, LEFT), shield_or_bow);
    }
}

#[test]
fn dropping_on_quick_equip_keeps_consumables_and_action_items_for_a_choice() {
    let (mut room, player, window) = player_with(HEAL);
    room.mem[player.hits_max()] = 20;
    room.mem[player.hits()] = 5;
    assert!(room.bag(window, "EQUIPSHORTCUT", &[FIRST, 1]));
    assert_eq!(item(&room, player, FIRST), HEAL);
    assert_eq!(room.mem[player.hits()], 5, "dragging a potion never drinks it");
    assert!(room.bag(window, "SELECTSLOT", &[244, 1]));
    assert_eq!(item(&room, player, 244), HEAL);
    put(&mut room, player, FIRST, SHORT_SWORD);
    assert!(room.bag(window, "EQUIPSHORTCUT", &[FIRST, 1]));
    assert_eq!(item(&room, player, FIRST), SHORT_SWORD);
    assert_eq!(item(&room, player, RIGHT), 0);
}

#[test]
fn configured_action_buttons_are_independent_for_two_players() {
    let (mut room, first, first_window) = player_with(SHORT_SWORD);
    let second = room.spawn("CPLAYER", [5.0, 0.0], TEAM_GOOD, 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, second.number());
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1 + 1;
    for stat in [second.strength(), second.dexterity(), second.intelligence(), second.mana(), second.mana_max()] {
        room.mem[stat] = 50;
    }
    put(&mut room, second, FIRST, 184);
    put(&mut room, second, LEFT, 0);
    put(&mut room, second, RIGHT, 0);
    let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
    let second_window = Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, 1.0, script, 65535)).unwrap();
    assert!(room.bag(first_window, "QUICK", &[FIRST, 1]));
    assert!(room.bag(second_window, "QUICK", &[FIRST, 1]));
    // Same physical button, different configured action for each player.
    room.input.player_device_button[0][1] = 3;
    room.input.player_device_button[1][0] = 3;
    room.input.joystick_button_pressed[0][3] = true;
    room.input.joystick_button_pressed[1][3] = true;
    room.input_update();
    assert_eq!(room.player_input(0, 1), 1);
    assert_eq!(room.player_input(1, 0), 1);
    assert!(room.bag(first_window, "HANDLEACTIONSELECTION", &[first.ptr() as i32, 0]));
    assert!(room.bag(second_window, "HANDLEACTIONSELECTION", &[second.ptr() as i32, 1]));
    assert_eq!(item(&room, first, RIGHT), SHORT_SWORD);
    assert_eq!(item(&room, second, LEFT), 184);
}

// The picker is rendered through WSTATUS for each local viewport, not a
// separate global overlay. Exercise narrow 16:9 and 4:3 local viewports.
#[test]
fn floating_picker_uses_independent_native_viewports() {
    let (mut room, first, first_window) = player_with(SHORT_SWORD);
    let second = room.spawn("CPLAYER", [8.0, 0.0], TEAM_GOOD, 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, second.number());
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1 + 1;
    room.input.player_device_button[0][..4].copy_from_slice(&[3, 2, 1, 4]);
    room.input.player_device_button[1][..4].copy_from_slice(&[2, 4, 3, 1]);
    for stat in [second.strength(), second.dexterity(), second.intelligence(), second.mana(), second.mana_max()] {
        room.mem[stat] = 50;
    }
    room.mem[second.class()] = 5;
    room.run_function(second, FAST_FUNCTION_MODELSETUP);
    put(&mut room, second, FIRST, ICE_BRAND);
    let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
    let second_window = Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, 1.0, script, 65535)).unwrap();
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("inventory-native");
    std::fs::create_dir_all(&output).unwrap();
    let inputs = output.join("split-input.txt");
    let frames = output.join("split-frames.txt");
    std::fs::write(&inputs, "seed 17\n999 end\n").unwrap();
    playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    room.engine.play_game_active = true;
    assert!(room.display_setup((1280, 720), false));
    room.display_load_all_textures();
    playtest::stop_recording_for_benchmark();
    room.split.is_wanted = true;
    room.split_update();
    assert!(room.split.is_on(), "the players have separate viewports");
    room.input.mouse_is_elsewhere = true;
    room.menu = Default::default();
    for (player, window) in [(first, first_window), (second, second_window)] {
        room.call_as(window.ptr(), "WSTATUS.OPENPANELS", &[window.ptr() as i32, player.ptr() as i32]);
        assert!(room.bag(window, "SELECTSLOT", &[FIRST, 1]));
    }
    let picture = |room: &mut TestRoom, filename: &str| {
        gl::skip(false);
        room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
        room.display_clear_buffers();
        room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();
        display_texture_on();
        display_blend_trans();
        display_cull_on();
        room.windows_update();
        playtest::drawing::save_picture(output.join(filename).to_str().unwrap()).unwrap();
    };
    picture(&mut room, "v3-split-1280x720.bmp");
    assert_eq!(item(&room, first, FIRST), SHORT_SWORD);
    assert_eq!(item(&room, second, FIRST), ICE_BRAND);
    room.input.joystick_button_pressed[0][2] = true;
    room.input.joystick_button_pressed[1][1] = true;
    assert!(room.bag(first_window, "HANDLEACTIONSELECTION", &[first.ptr() as i32, 0]));
    assert!(room.bag(second_window, "HANDLEACTIONSELECTION", &[second.ptr() as i32, 1]));
    assert_eq!(item(&room, first, RIGHT), SHORT_SWORD);
    assert_eq!(item(&room, second, 245), ICE_BRAND);
}

#[test]
fn item_in_only_reads_real_slots_and_bound_characters() {
    use crate::world::item::take_invalid_item_reads;

    for count in [1u32, 2, 4] {
        let mut room = TestRoom::new();
        let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
        let mut players = Vec::new();
        for p in 0..count {
            let player = room.spawn("CPLAYER", [p as f32 * 5.0, 0.0], TEAM_GOOD, 0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p * 2, player.number());
            players.push(player);
        }
        for (p, player) in players.into_iter().enumerate() {
            let window = Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, p as f32, script, 65535)).unwrap();
            room.mem.set(window.binding(), player.number());
            for offset in 0..6 {
                room.mem.set_item(window.shop_item(offset), HEAL + offset as u16);
            }
            for offset in 0..16 {
                room.mem.set_item(player.item(offset), SHORT_SWORD + offset as u16);
            }
            for offset in 0..4 {
                room.mem.set_item(player.weapon(offset), SHORT_SWORD + offset as u16);
            }
            for slot in [player.helmet(), player.body_armor(), player.leg_armor()] {
                room.mem.set_item(slot, HEAL);
            }
            take_invalid_item_reads();
            for offset in 0..6 {
                assert_eq!(room.call_as(window.ptr(), "WBAG.ITEMIN", &[140 + offset]), (HEAL as i32) + offset);
            }
            for offset in 0..16 {
                assert_eq!(room.call_as(window.ptr(), "WBAG.ITEMIN", &[224 + offset]), (SHORT_SWORD as i32) + offset);
            }
            for offset in 0..4 {
                assert_eq!(room.call_as(window.ptr(), "WBAG.ITEMIN", &[242 + offset]), (SHORT_SWORD as i32) + offset);
            }
            for offset in 246..249 {
                assert_eq!(room.call_as(window.ptr(), "WBAG.ITEMIN", &[offset]), HEAL as i32);
            }
            for sentinel in [-1, 0, 139, 146, 223, 240, 241, 249, 250, 251, 252, 253, 254, 255, 256] {
                assert_eq!(room.call_as(window.ptr(), "WBAG.ITEMIN", &[sentinel]), 0);
            }
            room.mem.set(window.binding(), 65535);
            for slot in [224, 239, 242, 248] {
                assert_eq!(room.call_as(window.ptr(), "WBAG.ITEMIN", &[slot]), 0);
            }
            assert_eq!(take_invalid_item_reads(), 0, "player {p} of {count}: invalid item address read");
        }
    }
}

#[test]
#[ignore = "native gamepad grimoire open/back and wheel screenshots"]
fn grimoire_confirm_opens_directly_and_back_keeps_inventory_one_two_four() {
    use crate::ui::focus::Action;
    let base = std::env::var_os("SOULFU_BOOK_BASELINE").is_some();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join(if base {
        "book-direct-before"
    } else {
        "book-direct-after"
    });
    std::fs::create_dir_all(&dir).unwrap();
    for count in [1usize, 2, 4] {
        let mut room = TestRoom::new();
        let heroes: Vec<_> = (0..count).map(|p| room.spawn_player([p as f32 * 6., 0.], 1)).collect();
        for p in count..4 {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, 65535);
        }
        for (p, &hero) in heroes.iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, hero.number());
            room.input.player_device_type[p] = PLAYER_DEVICE_JOYSTICK_1 + p as u8;
            room.input.player_device_controls_active[p] = 1;
            room.input.player_device_button[p][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
            room.mem[hero.intelligence()] = 50;
            room.mem[hero.mana_max()] = 50;
            room.mem[hero.mana()] = 50;
            room.equip(hero, 0, 365);
            put(&mut room, hero, FIRST, 366);
            put(&mut room, hero, FIRST + 1, SHORT_SWORD);
            assert!(room.arcane_set(hero.number() as i32, 3, 0));
            for (i, id) in [232, 233, 237].into_iter().enumerate() {
                assert!(room.arcane_set(hero.number() as i32, 2, id));
                assert!(room.arcane_set(hero.number() as i32, 10 + i as i32, id));
            }
        }
        let inputs = dir.join(format!("input-{count}.txt"));
        let frames = dir.join(format!("frames-{count}.txt"));
        std::fs::write(&inputs, "seed 21\n999 end\n").unwrap();
        playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
        room.engine.play_game_active = true;
        assert!(room.display_setup((1440, 900), false));
        room.display_load_all_textures();
        playtest::stop_recording_for_benchmark();
        room.split.is_wanted = true;
        room.split_update();
        room.input.mouse_is_elsewhere = true;
        let status_script = room.file("WSTATUS", SDF_FILE_IS_RUN);
        let book_script = room.file("WARC", SDF_FILE_IS_RUN);
        let mut statuses = Vec::new();
        for (p, &hero) in heroes.iter().enumerate() {
            let status = room.obj_spawn(WINDOW, 0., 0., p as f32, status_script, 65535);
            room.call_as(status, "WSTATUS.OPENPANELS", &[status as i32, hero.ptr() as i32]);
            statuses.push(Window::from_ptr(status).unwrap());
        }
        let draw = |room: &mut TestRoom| {
            gl::skip(false);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();
            display_texture_on();
            display_blend_trans();
            display_cull_on();
            room.windows_update();
        };
        let picture = |room: &mut TestRoom, suffix: &str| {
            draw(room);
            playtest::drawing::save_picture(dir.join(format!("{count}-{suffix}.bmp")).to_str().unwrap()).unwrap();
        };
        let press = |room: &mut TestRoom, p: usize, button: usize| {
            room.input.joystick_button_down[p][button] = true;
            room.input.joystick_button_pressed[p][button] = true;
            draw(room);
            room.input.joystick_button_down[p][button] = false;
            room.input.joystick_button_pressed[p][button] = false;
            draw(room);
        };
        let close = |room: &mut TestRoom, p: usize, hero: Character| {
            draw(room);
            draw(room);
            press(room, p, 2);
            let book = room.find_window(book_script, hero.number() as i32);
            if book != NULL {
                // Offscreen fixture can leave focus on the manually refreshed status.
                // Dispatch the same Back menu action to the actual modal widget.
                assert!(room.action_at_widget_for_test(p, book, 80, Action::Back));
                room.fast_run_script(book_script, FAST_FUNCTION_REFRESH, book);
                room.end_window_view();
                draw(room);
                println!("count {count}: player {p} Back via native modal menu action");
            } else {
                println!("count {count}: player {p} Back via physical pad B");
            }
            assert_eq!(room.find_window(book_script, hero.number() as i32), NULL);
        };
        draw(&mut room);
        draw(&mut room);
        picture(&mut room, "inventory-before");
        for (p, &status) in statuses.iter().enumerate() {
            let hero = heroes[p];
            assert!(room.action_at_widget_for_test(p, status.ptr(), 110, Action::Confirm));
            // Dispatch the Confirm through the real widget before testing physical B/reopen.
            room.fast_run_script(status_script, FAST_FUNCTION_REFRESH, status.ptr());
            room.end_window_view();
            draw(&mut room);
            println!(
                "count {count} player {p} focus {:?} bag step {} slot {} book {}",
                room.focused_item_for_test(p, status.ptr()),
                room.mem.get(status.stat(15)) & 255,
                room.mem.get(status.stat(16)) & 255,
                room.find_window(book_script, hero.number() as i32)
            );
            if base {
                assert_eq!(room.mem.get(status.stat(15)) & 255, 6);
                assert_eq!(room.find_window(book_script, hero.number() as i32), NULL);
            } else {
                assert_eq!(room.mem.get(status.stat(15)) & 255, 0);
                assert_ne!(room.find_window(book_script, hero.number() as i32), NULL);
            }
            assert_eq!(item(&room, hero, FIRST), 366);
            assert_eq!(item(&room, hero, LEFT), 365);
        }
        picture(&mut room, "A-backpack");
        if base {
            for (p, &status) in statuses.iter().enumerate() {
                room.call_as(status.ptr(), "WBAG.GOBACK", &[]);
                assert_eq!(room.call_as(status.ptr(), "IGRIM.OPEN", &[heroes[p].ptr() as i32]), 1);
            }
        }
        picture(&mut room, "favorites");
        for (p, &status) in statuses.iter().enumerate() {
            let hero = heroes[p];
            close(&mut room, p, hero);
            assert_eq!(room.mem.get(status.stat(15)) & 255, 0);
            assert_ne!(room.mem.get(status.stat(15)) >> 8, 0, "B leaves inventory open");
            if !base {
                assert!(room.action_at_widget_for_test(p, status.ptr(), 200, Action::Confirm));
                room.fast_run_script(status_script, FAST_FUNCTION_REFRESH, status.ptr());
                room.end_window_view();
                draw(&mut room);
                assert_ne!(room.find_window(book_script, hero.number() as i32), NULL);
                close(&mut room, p, hero);
                assert_eq!(item(&room, hero, LEFT), 365);
                assert_eq!(item(&room, hero, FIRST), 366);
                assert!(room.bag(status, "QUICK", &[FIRST + 1, 1]));
                assert_eq!(room.mem.get(status.stat(15)) & 255, 6);
                room.call_as(status.ptr(), "WBAG.GOBACK", &[]);
            }
            room.call_as(status.ptr(), "WSTATUS.CLOSEPANELS", &[status.ptr() as i32]);
            room.wheel_set(hero.number() as i32, 0, 5);
            room.wheel_set(hero.number() as i32, 1, 4);
        }
        picture(&mut room, "gameplay-wheel");
    }
}

#[test]
#[ignore = "explicit opt-in native CPU HUD/inventory pilot screenshots"]
fn ui_r1_hud_inventory_captures_for_one_two_and_four() {
    let out=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui-r1-native-pilot");
    std::fs::create_dir_all(&out).unwrap();
    for count in [1usize,2,4] {
        let mut room=TestRoom::new();
        let input=out.join(format!("input-{count}.txt"));let frames=out.join(format!("frames-{count}.txt"));
        std::fs::write(&input,"seed 17\n999 end\n").unwrap();
        playtest::start(input.to_str().unwrap(),frames.to_str().unwrap()).unwrap();
        room.engine.play_game_active=true;
        assert!(room.display_setup((1280,720),false));
        assert!(!room.platform.uses_gpu_renderer(),"run with --no-default-features");
        room.display_load_all_textures();
        let srf=room.file("JUNGLE00",SDF_FILE_IS_SRF);
        let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
        room.map_enter_room(srf,walls,-1);
        room.call("MAPGEN.TEXTURESET",&[srf as i32,0,0]);
        let width=room.system_get(crate::script::system::SYS_SCREENPARAMS,0,2) as f32;

        let mut heroes=vec![];
        let mut windows=vec![];
        let status=room.file("WSTATUS",SDF_FILE_IS_RUN);
        for i in 0..count {
            let class=[3u8,4,1,8][i];
            room.object.global_spawn_class=class;
            let hero=if i==0 {room.spawn_player([0.0,0.0],class)}else{room.spawn("CPLAYER",[i as f32*2.0,0.0],TEAM_GOOD,0)};
            let [x,y]=room.place(hero);
            let floor=room.room_heightmap_height(room.common.roombuffer,x,y);
            assert!(floor > -12.0 && floor < 20.0);
            room.mem.set_floats(hero.ptr(),&[x,y,floor,x,y]);
            room.mem.set_floats(hero.velocity_x().ptr(),&[0.;3]);
            room.mem[hero.class()]=class;
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2*i as u32,hero.number());
            room.input.player_device_type[i]=if i==0{PLAYER_DEVICE_KEYBOARD}else{PLAYER_DEVICE_JOYSTICK_1+(i-1) as u8};
            if i != 0 { room.input.player_device_button[i][..4].copy_from_slice(&[3,2,1,4]); }
            room.mem[hero.strength()]=50;
            room.mem[hero.dexterity()]=50;
            room.mem[hero.intelligence()]=50;
            room.mem[hero.hits_max()]=42;
            room.mem[hero.hits()]=35-i as u8;
            room.mem[hero.mana_max()]=if class==1 {20}else{0};
            room.mem[hero.mana()]=if class==1 {12}else{0};
            room.mem.set(hero.money(),if i==3 {65535} else {486+i as u16});
            room.mem[hero.keys()]=if i==3 {255} else {3};
            if class==3 {
                room.equip(hero,1,8);
                let addr=hero.ptr() as i32;
                let initial=room.ammo_get(addr,0);
                for _ in 0..initial { assert!(room.ammo_set(addr,1,0)); }
                assert!(room.ammo_set(addr,0,15));
                assert_eq!(room.ammo_get(addr,0),15);
                assert_eq!(room.call("WSTATUS.AMMOROWS",&[addr]),1);
            } else if class==4 {
                room.equip(hero,0,288);
                room.mem.set_item(hero.item(8),10);
                room.mem.set_item(hero.item(9),19);
            } else {
                room.equip(hero,0,SHORT_SWORD);
            }
            put(&mut room,hero,FIRST,HEAL);
            let win=Window::from_ptr(room.obj_spawn(WINDOW,(i as f32+0.5)*width/count as f32,0.,i as f32,status,65535)).unwrap();
            heroes.push(hero);windows.push(win);
        }

        for index in 0..32 {
            let wave=room.file(&format!("MPWAWA{index:02}"),SDF_FILE_IS_RGB);
            let shimmer=room.file(&format!("MPSHIM{index:02}"),SDF_FILE_IS_RGB);
            room.water.texture_water[index]=room.mem.u32(wave+2);
            room.water.texture_shimmer[index]=room.mem.u32(shimmer+2);
        }
        playtest::stop_recording_for_benchmark();
        for i in count..4 { room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2*i as u32,MAX_CHARACTER); room.input.player_device_type[i]=0; }
        room.run(1);
        room.display.line_mode=3;
        room.display.volumetric_shadows_on=false;
        room.input.mouse_is_elsewhere=true;
        let picture=|r:&mut TestRoom,name:&str| {
            gl::skip(false);
            r.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[40,40,40]);
            display_zbuffer_write_on();
            r.display_clear_buffers();
            r.character_bone_frame_all();
            r.display.drawing_world=true;
            let [x,y]=r.place(heroes[0]);
            let z=r.mem.get(heroes[0].z());
            let camera=crate::graphics::camera::Camera{turn:[27500,4500],turn_add:[0;2],distance:35.,wanted_distance:35.,target:[x,y,z+2.]};
            r.display_look_from(&camera);
            display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
            if r.split.is_on(){r.draw_views();}else{r.draw_world();}
            r.display.drawing_world=false;
            r.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();display_texture_on();display_blend_trans();display_cull_on();
            r.encounter_draw();r.hints_draw();r.windows_update();
            gl::show::<()>(|_,_|Ok(())).unwrap();
            playtest::drawing::save_picture(out.join(format!("{count}-{name}.bmp")).to_str().unwrap()).unwrap();
        };
        let original:Vec<_>=heroes.iter().map(|&hero|[242,243,244,245].map(|slot|item(&room,hero,slot))).collect();
        let currency:Vec<_>=heroes.iter().map(|&hero|(room.mem.get(hero.money()),room.mem[hero.keys()])).collect();
        picture(&mut room,"closed-shared-15");
        let addr=heroes[0].ptr() as i32;
        let rounds=room.ammo_get(addr,0);
        assert_eq!(rounds,15);
        for _ in 0..rounds { assert!(room.ammo_set(addr,1,0)); }
        assert_eq!(room.ammo_get(addr,0),0);
        picture(&mut room,"closed-shared-zero");
        assert!(room.ammo_set(heroes[0].ptr() as i32,0,15));
        if count>1 {
            room.split.is_wanted=true;room.split_update();assert!(room.split.is_on());
            let targets:Vec<[f32;3]>=heroes.iter().map(|&h| {
                let [x,y]=room.place(h);[x,y,room.mem.get(h.z())+2.]
            }).collect();
            for (i,camera) in room.split.cameras().enumerate() {
                *camera=crate::graphics::camera::Camera{turn:[27500u16.wrapping_add(i as u16*2500),4500],turn_add:[0;2],distance:28.,wanted_distance:28.,target:targets[i]};
            }
            picture(&mut room,"closed-split");
        }
        for (i,(&hero,&win)) in heroes.iter().zip(&windows).enumerate(){
            assert_eq!([242,243,244,245].map(|slot|item(&room,hero,slot)),original[i],"HUD drawing cannot change actual slots");
            assert_eq!((room.mem.get(hero.money()),room.mem[hero.keys()]),currency[i],"HUD drawing cannot spend currency or keys");
            room.call_as(win.ptr(),"WSTATUS.OPENPANELS",&[win.ptr() as i32,hero.ptr() as i32]);
        }
        picture(&mut room,"inventory");
        for &win in &windows {assert!(room.bag(win,"SELECTSLOT",&[FIRST,1]));}
        picture(&mut room,"picker");
    }
}

#[test]
fn tooltip_hints_requirements_and_hover_are_read_only() {
    let (mut room, player, window) = player_with(133);
    let hero = player.ptr() as i32;
    room.mem[player.class()] = 4;
    let mut hints = Vec::new();
    for id in [1, 2, 3, 4, 7, 133, 134, 378, 34, 365] {
        let hint = room.call("WTOOLTIP.EXPLANATION", &[hero, id]);
        assert!(hint > 0, "missing hint for {id}");
        assert!(!hints.contains(&hint), "wrong hint for {id}");
        hints.push(hint);
    }
    room.mem.set(window.stat(1), 0x0101);
    mouse_icon(&mut room, window, FIRST, 0.0, None);
    assert_eq!(room.mem.get(window.stat(9)), 32768 | 133, "actual mouse hover wins");
    assert_eq!(item(&room, player, FIRST), 133);
    assert_eq!(room.mem[player.mana()], 50);
    room.mem[player.class()] = 5;
    room.mem[player.intelligence()] = 0;
    assert_eq!(room.call("CLASSES.REQUIREDINT", &[hero, MYSTIC_ICE as i32]), 0);
    let cost = room.call("CLASSES.REQUIREDMANA", &[hero, MYSTIC_ICE as i32]);
    assert_eq!(cost, 16);
    let text = room.call("WTOOLTIP.REQUIREMENTS", &[hero, MYSTIC_ICE as i32]);
    let bytes = room.mem.cstr(text as u32);
    assert!(bytes.windows(2).any(|w| w == b"16"), "shows the real mana cost");
    assert!(!bytes.windows(3).any(|w| w.eq_ignore_ascii_case(b"INT")));
    assert!(room.call("WTOOLTIP.EXPLANATION", &[hero, MYSTIC_ICE as i32]) > 0);
    room.mem[player.class()] = 1;
    assert_eq!(room.call("ARCANE.ISPAGE", &[hero, 232]), 1);
    assert!(room.call("WTOOLTIP.EXPLANATION", &[hero, 232]) > 0);
    assert_ne!(room.call("WTOOLTIP.EXPLANATION", &[hero, 232]), room.call("WTOOLTIP.EXPLANATION", &[hero, 233]));
    assert_eq!(item(&room, player, FIRST), 133);
    assert_eq!(room.mem[player.mana()], 50);
}

#[test]
fn controller_shop_requires_inventory_button_and_allows_navigation() {
    let (mut room, hero, window) = player_with(SHORT_SWORD);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/shop-focus-native");
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("input.txt");
    let frames = dir.join("frames.txt");
    std::fs::write(&input, "seed 17\n999 end\n").unwrap();
    playtest::start(input.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(room.display_setup((1440, 900), false));
    assert!(!room.platform.uses_gpu_renderer());
    room.display_load_all_textures();
    playtest::stop_recording_for_benchmark();
    room.menu = Default::default();
    room.engine.play_game_active = true;
    room.input.num_joystick = 1;
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.input.player_device_button[0][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
    room.input.player_device_controls_active[0] = 1;
    room.input.mouse_is_elsewhere = true;
    room.input.mouse_x = 400.0;
    room.input.mouse_y = 250.0;
    room.input.mouse_last_x = 400.0;
    room.input.mouse_last_y = 250.0;
    room.mem.set(window.stat(19), 0);
    room.mem.set(window.stat(20), 1); // auto-opening mouse shop preference
    room.mem.set(window.x(), 100.0);
    room.mem.set(window.y(), 20.0);
    room.call_as(window.ptr(), "PSHOP.SETUPSHOPINVENTORY", &[window.ptr() as i32, 1]);
    assert_ne!(room.mem.get(window.stat(5)) >> 8, 0, "native merchant available");
    room.windows_update();
    room.input_update();
    room.windows_update();
    room.input_update();
    room.windows_update();
    room.input_update();
    assert_eq!(room.mem.get(window.stat(15)) >> 8, 0, "proximity does not open inventory");
    assert_ne!(room.input.player_device_controls_active[0],0);
    room.input.player_device_inventory_toggle[0]=true;
    room.windows_update();
    room.input.player_device_inventory_toggle[0]=false;
    room.input_update();
    room.windows_update();
    room.input_update();
    assert_eq!(room.mem.get(window.stat(15)) >> 8, 1, "explicit inventory button opens focus");
    assert_eq!(room.input.player_device_controls_active[0], 0, "player can navigate without moving character");
    assert!(!room.menu.is_open(), "no global menu is open");
    let first = room.focused_item_for_test(0, window.ptr()).expect("automatic native focus");
    println!("initial focus {first}; first widgets {:?} {:?}", room.widget_area_for_test(0, window.ptr(), 110), room.widget_area_for_test(0, window.ptr(), 111));
    room.input.joystick_position_xy[0][0] = 1.0;
    room.input.joystick_button_pressed[0][23] = true;
    room.input.joystick_button_down[0][23] = true;
    room.windows_update();
    room.input_update();
    println!("right held focus {:?}", room.focused_item_for_test(0, window.ptr()));
    room.input.joystick_position_xy[0][0] = 0.0;
    room.input.joystick_button_pressed[0][23] = false;
    room.input.joystick_button_down[0][23] = false;
    room.windows_update();
    room.input_update();
    let next = room.focused_item_for_test(0, window.ptr()).expect("still focused on the inventory");
    println!("navigation: {first} -> {next}; global menu={}", room.menu.is_open());
    assert_ne!(first, next, "stick changes selection without opening the menu");
    assert!(room.is_alive(hero));
    // The usual Back button closes focus and allows walking away, without
    // repeatedly auto-entering on the shop particle's next refresh.
    room.input.joystick_button_pressed[0][2] = true;
    room.input.joystick_button_down[0][2] = true;
    room.windows_update();
    room.input_update();
    room.input.joystick_button_pressed[0][2] = false;
    room.input.joystick_button_down[0][2] = false;
    room.windows_update();
    room.input_update();
    assert_eq!(room.mem.get(window.stat(15)) >> 8, 0);
    assert_ne!(room.input.player_device_controls_active[0], 0);
    room.call_as(window.ptr(), "PSHOP.SETUPSHOPINVENTORY", &[window.ptr() as i32, 1]);
    room.windows_update();
    room.input_update();
    assert_eq!(room.mem.get(window.stat(15)) >> 8, 0, "remaining in range doesn't reopen focus");
}
