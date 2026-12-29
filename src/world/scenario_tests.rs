// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The test game of `datadir/WTEST.SRC`, which shows one place after the other.

use super::test_room::TestRoom;
use crate::prelude::*;

const SCENARIOS: i32 = 59;
const ORDER: [i32; SCENARIOS as usize] = [6, 7, 33, 34, 35, 8, 36, 37, 38, 0, 1, 2, 3, 4, 5, 39, 9, 40, 41, 42, 43, 44, 16, 17, 18, 19, 20, 45, 10, 46, 47, 48, 49, 50, 11, 51, 52, 53, 54, 12, 15, 55, 56, 57, 21, 27, 22, 23, 24, 25, 26, 28, 29, 30, 31, 32, 58, 13, 14];
#[path = "cellar_restore_tests.rs"]
mod cellar_restore_tests;
/// Scenarios that do not require a group of ordinary monsters: towns, bosses, shrines and the Tower approach.
const WITHOUT_MONSTERS: [i32; 50] = [6, 7, 33, 34, 35, 8, 36, 37, 38, 0, 1, 3, 4, 5, 39, 9, 40, 41, 42, 43, 44, 16, 17, 18, 19, 20, 45, 10, 46, 47, 48, 49, 50, 11, 51, 52, 53, 54, 12, 15, 55, 56, 57, 21, 27, 26, 32, 58, 13, 14];
const CLASSES: usize = 9;

/// Where the high scores end in CONFIG.DAT
const SCORES_END: u32 = 384 + 100 * 20;

const F2: usize = 59;
const F3: usize = 60;

/// How many points the levels up to the last one give
const POINTS: i32 = 45;
const STATS: usize = 5;

impl TestRoom {
    fn window(&mut self, name: &str) -> Window {
        let script = self.file(name, SDF_FILE_IS_RUN);
        Window::from_ptr(self.obj_spawn(WINDOW, 0.0, 0.0, 1.0, script, 65535)).unwrap()
    }

    fn draw(&mut self, window: Window, name: &str) {
        let script = self.file(name, SDF_FILE_IS_RUN);
        self.fast_run_script(script, FAST_FUNCTION_REFRESH, window.ptr());
    }

    fn press_key(&mut self, window: Window, key: usize) {
        self.input.window_key_pressed[key] = true;
        self.draw(window, "WTEST");
        self.input.window_key_pressed[key] = false;
    }

    fn hero(&self) -> Character {
        Character::nth(self.mem.u16(LOCAL_PLAYER_CHARACTER) as u32)
    }

    fn monsters(&self) -> usize {
        let is_monster = |ch: &Character| self.is_alive(*ch) && self.mem[ch.team()] == TEAM_MONSTER;
        (0..MAX_CHARACTER as u32).map(Character::nth).filter(is_monster).count()
    }

    fn all_stats(&self, ch: Character) -> [i32; STATS] {
        [ch.hits_max(), ch.mana_max(), ch.strength(), ch.dexterity(), ch.intelligence()]
            .map(|stat| self.mem[stat] as i32)
    }
}

/// A test game that has just begun.
fn new_game() -> (TestRoom, Window) {
    let mut room = TestRoom::new();
    room.input.player_device_type = [PLAYER_DEVICE_KEYBOARD, 0, 0, 0];
    let window = room.window("WTEST");
    room.draw(window, "WTEST");
    (room, window)
}

/// Whether the current room is one of this scenario.
fn is_there(room: &mut TestRoom, scenario: i32) -> bool {
    let number = room.call("MAPGEN.GETCURRENTROOM", &[]);
    room.call("WTEST.ISFITTING", &[number, scenario]) != 0
}

#[test]
fn it_begins_in_castle_town() {
    let (mut room, _) = new_game();
    assert!(is_there(&mut room, 6));
    assert!(room.engine.play_game_active);
}

#[test]
fn the_keys_go_through_all_scenarios() {
    let (mut room, window) = new_game();
    for scenario in ORDER.into_iter().skip(1).chain([ORDER[0]]) {
        let last = room.hero();
        let last_class = room.mem[last.class()];
        room.press_key(window, F3);
        assert!(is_there(&mut room, scenario), "{scenario}");
        let hero = room.hero();
        assert!(room.is_alive(hero), "{scenario}");
        assert_ne!(room.mem[hero.class()], last_class, "{scenario}");
        if !WITHOUT_MONSTERS.contains(&scenario) {
            assert!(room.monsters() > 2, "{scenario}: {}", room.monsters());
        }
        if matches!(scenario, 21 | 27) {
            // The approach and city have no ordinary hostile population.
            assert_eq!(room.monsters(), 0, "safe Tower scenario {scenario}");
        }
        if matches!(scenario, 26 | 32) {
            let name = if scenario == 26 { "CWTSENT" } else { "CWTMAGUS" };
            let script = room.file(name, SDF_FILE_IS_RUN);
            let bosses = (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .filter(|ch| {
                    room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script
                })
                .count();
            assert_eq!(bosses, 1, "Tower scenario {scenario} must contain {name}");
        }
        if scenario == 15 {
            // The approved siege is a town where the sentry introduces the first wave.
            assert_eq!(room.map.dwarf_siege.stage(), 0);
            assert_eq!(room.particles("PDWFSIEG").len(), 1);
        }
    }
    for scenario in [ORDER[SCENARIOS as usize - 1], ORDER[SCENARIOS as usize - 2]] {
        room.press_key(window, F2);
        assert!(is_there(&mut room, scenario), "{scenario}");
    }
}

#[test]
fn every_scenario_has_a_name() {
    let source = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/datadir/WTEST.SRC")).unwrap();
    assert!(source.contains(&format!("#define SCENARIOS     {SCENARIOS} ")));
    for language in ["ENGLISH", "FRENCH", "GERMAN", "ITALIAN", "POLISH", "SPANISH"] {
        let path = format!("{}/language/{language}.json", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path).unwrap();
        let names = text.split_once("\"scenarios\": [").unwrap().1.split_once(']').unwrap().0;
        assert_eq!(names.lines().filter(|line| line.contains('"')).count(), SCENARIOS as usize, "{language}");
    }
}

#[test]
fn heroes_can_use_what_they_have() {
    let (mut room, window) = new_game();
    let mut seen = [false; CLASSES];
    for _ in 0..200 {
        let hero = Character::from_ptr(room.call_as(window.ptr(), "WTEST.NEWHERO", &[0]) as u32).unwrap();
        let class = room.mem[hero.class()];
        seen[class as usize] = true;
        assert_eq!((room.mem[hero.level()], room.mem.get(hero.experience())), (10, 10000), "{class}");
        assert_eq!(room.mem[hero.hits()], room.mem[hero.hits_max()], "{class}");
        assert_eq!(room.mem[hero.mana()], room.mem[hero.mana_max()], "{class}");
        assert_eq!(room.mem[hero.stat_points()], 0, "{class}");
        let bag: Vec<_> = (0..16).map(|i| hero.item(i)).collect();
        let hands = [hero.weapon(0), hero.weapon(1)];
        for slot in bag.into_iter().chain(hands) {
            let item = room.mem.item(slot);
            let needs = room.item.types.get(item as i32).unwrap().clone();
            let [_, mana, strength, dexterity, intelligence] = room.all_stats(hero);
            assert!(strength >= needs.strength as i32, "{class}: {item}");
            assert!(dexterity >= needs.dexterity as i32, "{class}: {item}");
            assert!(intelligence >= needs.intelligence as i32, "{class}: {item}");
            assert!(mana >= needs.mana as i32, "{class}: {item}");
            assert_ne!(room.call("CLASSES.CANUSE", &[hero.ptr() as i32, item as i32]), 0, "{class}: {item}");
        }
        room.object.main_character_on[hero.number() as usize] = 0;
        if seen == [true; CLASSES] {
            return;
        }
    }
    panic!("{seen:?}");
}

#[test]
fn heroes_have_the_points_of_their_level() {
    let (mut room, _) = new_game();
    for class in 0..CLASSES as u8 {
        let hero = room.spawn_player([0.0, 0.0], class);
        let before = room.all_stats(hero);
        room.call("WTEST.LEARN", &[hero.ptr() as i32]);
        let after = room.all_stats(hero);
        let spent: i32 = after.iter().zip(before).map(|(after, before)| after - before).sum();
        assert_eq!(spent, POINTS, "{class}");
        assert!(after.iter().all(|stat| *stat <= 50), "{class}: {after:?}");
        room.object.main_character_on[hero.number() as usize] = 0;
    }
}

#[test]
fn everybody_with_a_device_plays() {
    let mut room = TestRoom::new();
    room.input.player_device_type = [PLAYER_DEVICE_KEYBOARD, 0, 2, 3];
    let window = room.window("WTEST");
    room.draw(window, "WTEST");
    let who: Vec<_> = (0..4).map(|i| room.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2) != 65535).collect();
    assert_eq!(who, [true, false, true, true]);
}

#[test]
fn the_same_scenario_starts_again_when_all_have_died() {
    let (mut room, window) = new_game();
    room.press_key(window, F3);
    room.press_key(window, F2);
    let dead = room.hero();
    room.object.main_character_on[dead.number() as usize] = 0;
    room.draw(window, "WTEST");
    assert!(!room.is_alive(room.hero()), "it waits for the end of the music");
    room.call("WTEST.AGAIN", &[]);
    room.draw(window, "WTEST");
    assert!(room.is_alive(room.hero()) && is_there(&mut room, ORDER[0]));
}

#[test]
fn nothing_of_it_is_kept() {
    let (mut room, window) = new_game();
    room.press_key(window, F3);
    let config = room.sdf_index_get_data(room.sdf_find_index("CONFIG.DAT"));
    let size = SCORES_END;
    let before = room.mem.slice(config, size).to_vec();
    assert_eq!(room.call("WPAUSE.CANSAVE", &[]), 0, "not even in a town");
    let hero = room.hero();
    room.call("WHISCORE.ADDCHARACTER", &[hero.number() as i32]);
    assert!(room.mem.slice(config, size) == before);

    // Without the window it's a usual game again
    let pause = room.window("WPAUSE");
    room.call_as(pause.ptr(), "WPAUSE.LEAVE", &[]);
    assert_ne!(room.call("WPAUSE.CANSAVE", &[]), 0);
    room.call("WHISCORE.ADDCHARACTER", &[hero.number() as i32]);
    assert!(room.mem.slice(config, size) != before);
}

// These exercise the native settings and test-game scripts, not a mock menu.
fn config_test_path() -> std::path::PathBuf {
    let expected = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/qa-home").canonicalize().unwrap();
    for variable in ["HOME", "USERPROFILE"] {
        assert_eq!(std::path::PathBuf::from(std::env::var_os(variable).unwrap()).canonicalize().unwrap(), expected);
    }
    let path = crate::home_path("CONFIG.DAT").expect("isolated QA profile");
    assert_eq!(path.parent().unwrap().parent().unwrap().canonicalize().unwrap(), expected);
    path
}

#[test]
#[ignore = "requires explicitly isolated QA home"]
fn settings_save_changes_persist_before_exit_and_reload() {
    let path = config_test_path();
    let mut room = TestRoom::new();
    let config = room.file("CONFIG", SDF_FILE_IS_DAT);
    room.mem[config + 65] = 77;
    room.mem[config + 66] = 88;
    room.save_config(&path);
    let window = room.window("WSETTING");
    assert_eq!(room.mem.get(window.stat(5)), (77u16 << 8) | 88);
    room.mem.set(window.stat(5), (43u16 << 8) | 157);
    room.mem.set(window.stat(6), 250u16 << 8); // The real Save Changes button action.
    room.draw(window, "WSETTING");
    assert_eq!((room.mem[config + 65], room.mem[config + 66]), (43, 157));
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(
        (bytes[65], bytes[66]),
        (43, 157),
        "disk config must persist when Save Changes completes, even before exit"
    );
    let mut fresh = TestRoom::new();
    assert!(fresh.load_config(&path));
    let reloaded = fresh.file("CONFIG", SDF_FILE_IS_DAT);
    assert_eq!((fresh.mem[reloaded + 65], fresh.mem[reloaded + 66]), (43, 157));
}

#[test]
#[ignore = "requires explicitly isolated QA home"]
fn settings_test_game_applies_unsaved_options_and_reopens_without_restart() {
    let path = config_test_path();
    let mut room = TestRoom::new();
    room.input.player_device_type = [PLAYER_DEVICE_KEYBOARD, 0, 0, 0];
    let config = room.file("CONFIG", SDF_FILE_IS_DAT);
    room.mem[config + 65] = 77;
    room.mem[config + 66] = 88;
    room.save_config(&path);
    let window = room.window("WSETTING");
    room.mem.set(window.stat(11), (5u16 << 8) | 250); // Secret click count and Test Game action.
    room.mem.set(window.stat(5), (31u16 << 8) | 127);
    room.draw(window, "WSETTING");
    let script = room.file("WTEST", SDF_FILE_IS_RUN);
    let test = room.object.main_window_order[..room.object.main_used_window_count as usize]
        .iter()
        .copied()
        .find(|&n| room.object.main_window_script_start[n as usize] == script)
        .map(|n| Window::nth(n as u32))
        .expect("Test Game starts in the same process");
    assert_eq!(
        (room.mem[config + 65], room.mem[config + 66]),
        (31, 127),
        "Test Game must not silently cancel changed settings"
    );
    room.draw(test, "WTEST");
    let pause = room.window("WPAUSE");
    room.call_as(pause.ptr(), "WPAUSE.LEAVE", &[]);
    let reopened = room.window("WSETTING");
    assert_eq!(
        room.call_as(reopened.ptr(), "WSETTING.HASTESTS", &[]),
        1,
        "revealed Test Game remains accessible after returning"
    );
    room.mem.set(reopened.stat(11), (5u16 << 8) | 250);
    room.draw(reopened, "WSETTING");
    assert_eq!((room.mem[config + 65], room.mem[config + 66]), (31, 127));
}

#[test]
fn test_game_order_preserves_scene_ids_and_wraps_both_directions() {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let mut ids = std::collections::BTreeSet::new();
    for (i, id) in ORDER.into_iter().enumerate() {
        assert!(ids.insert(id));
        assert_eq!(room.call("WTEST.ORDERAT", &[i as i32]), id);
        assert_eq!(room.call("WTEST.ORDERINDEX", &[id]), i as i32);
        assert_eq!(room.call("WTEST.STEPSCENARIO", &[id, 1]), ORDER[(i+1)%ORDER.len()]);
        assert_eq!(room.call("WTEST.STEPSCENARIO", &[id, 0]), ORDER[(i+ORDER.len()-1)%ORDER.len()]);
        let selected = room.call("WTEST.PICKROOM", &[id]);
        assert!((0..room.map.num_map_room as i32).contains(&selected), "scene {id} must exist");
        assert_eq!(room.call("WTEST.ISFITTING", &[selected,id]), 1);
    }
}
