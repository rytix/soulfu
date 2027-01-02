// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Native startup script flow after the synchronous loading finishes.
use super::test_room::TestRoom;
use crate::prelude::*;

fn windows(r: &TestRoom, script: &str) -> Vec<Window> {
    let run = r.file(script, SDF_FILE_IS_RUN);
    (0..r.object.main_used_window_count as usize)
        .map(|i| Window::nth(r.object.main_window_order[i] as u32))
        .filter(|w| r.object.main_window_script_start[w.number() as usize] == run)
        .collect()
}

fn spawn_startup(r: &mut TestRoom, players: usize, pending: bool, old_intro: bool) -> Ptr {
    r.obj_setup();
    let _ = r.sound.take_test_played();
    let config = r.file("CONFIG", SDF_FILE_IS_DAT);
    r.mem[config + 65] = 111;
    r.mem[config + 66] = 77;
    r.mem[config + 67] = 2;
    r.mem[config + 71] = (r.mem[config + 71] & !2) | if old_intro { 2 } else { 0 };
    r.mem[config + 73] = u8::from(pending);
    r.input.num_joystick = 4;
    r.input.player_device_type.fill(PLAYER_DEVICE_NONE);
    for slot in 0..4u32 {
        r.mem[config + 256 + (slot << 5) + 23] = if slot < players as u32 { slot as u8 + 1 } else { 0 };
    }
    // The same entry point Game::setup invokes after display_loadin(1.0).
    let start = r.file("WSTART", SDF_FILE_IS_RUN);
    r.obj_spawn(WINDOW, 200.0, 150.0, 0.0, start, MAX_WINDOW as u16);
    assert!(windows(r, "WSTART").is_empty(), "startup controller must remove itself");
    assert_eq!(r.sound.effect_volume, 111);
    assert_eq!(r.sound.music_volume, 77);
    assert_eq!(r.engine.user_language as u8, 2);
    assert_eq!(r.input.mouse_draw, 1);
    assert_eq!(r.call("WMAIN.NUMBEROFLOCALPLAYERS", &[]), players as i32);
    assert_eq!((r.mem[config + 71] >> 1) & 1, u8::from(old_intro), "retain legacy setting bit");
    config
}

fn direct_menu(r: &TestRoom) {
    assert_eq!(windows(r, "WMAIN").len(), 1, "one real main menu");
    assert!(windows(r, "WSCREEN").is_empty(), "no resolution check without pending changes");
    assert!(windows(r, "WSPLASH").is_empty(), "no automatic intro");
    assert!(windows(r, "WLOADER").is_empty(), "no save menu at startup");
}

#[test]
fn startup_direct_for_1_2_4_devices_and_both_legacy_intro_flags() {
    for players in [1, 2, 4] {
        for old_intro in [false, true] {
            let mut r = TestRoom::new();
            spawn_startup(&mut r, players, false, old_intro);
            direct_menu(&r);
            // The approved castle view replaces the old non-interactive speaker, not a
            // separate waiting/confirmation screen.
            assert!(windows(&r, "WBUBBLE").is_empty(), "approved castle vista is not obscured");
            assert!(!r.engine.play_game_active);
            // Startup ambient sound is still started, independently of the removed intro music.
            let insect = r.file("=INSECT", SDF_FILE_IS_RAW);
            assert_eq!(r.sound.take_test_played().iter().filter(|&&file| file == insect).count(), 1);
        }
    }
}

#[test]
fn startup_pending_video_confirmation_goes_to_menu_once() {
    for old_intro in [false, true] {
        let mut r = TestRoom::new();
        let config = spawn_startup(&mut r, 2, true, old_intro);
        let screens = windows(&r, "WSCREEN");
        assert_eq!(screens.len(), 1);
        assert!(windows(&r, "WMAIN").is_empty());
        assert!(windows(&r, "WSPLASH").is_empty());
        let screen = screens[0];
        assert_eq!(r.mem.get(screen.stat(1)), 1000, "existing confirmation time");
        r.input.mouse_is_elsewhere = true;
        menu_frame(&mut r);
        menu_frame(&mut r);
        startup_key(&mut r, SCANCODE_RETURN);
        startup_key(&mut r, SCANCODE_RETURN);
        for _ in 0..8 {
            menu_frame(&mut r);
        }
        direct_menu(&r);
        assert_eq!(r.mem[config + 73], 0);
        assert_eq!(r.engine.quitgame, 0);
    }
}

#[test]
fn startup_video_timeout_keeps_original_safe_defaults() {
    let mut r = TestRoom::new();
    let config = spawn_startup(&mut r, 4, true, false);
    let screen = windows(&r, "WSCREEN")[0];
    for (offset, value) in [(68, 9), (69, 32), (70, 32), (72, 0)] {
        r.mem[config + offset] = value;
    }
    r.mem.set(screen.stat(1), 0);
    r.call_as(screen.ptr(), "WSCREEN.REFRESH", &[]);
    assert_eq!(
        [r.mem[config + 68], r.mem[config + 69], r.mem[config + 70], r.mem[config + 72], r.mem[config + 73]],
        [3, 16, 16, 1, 0]
    );
    assert_ne!(r.engine.quitgame, 0);
    assert!(windows(&r, "WMAIN").is_empty());
    assert!(windows(&r, "WSPLASH").is_empty());
}

#[test]
fn startup_retains_menu_attribution_and_manual_intro() {
    // These are existing authored text and manual routes, not replaced
    // art or a hidden copyright screen.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let main = std::fs::read(root.join("datadir/WMAIN.SRC")).unwrap();
    assert!(main.windows(b"Copyright 2007, Aaron Bishop".len()).any(|x| x == b"Copyright 2007, Aaron Bishop"));
    assert!(main.windows(b"www.AaronBishopGames.com".len()).any(|x| x == b"www.AaronBishopGames.com"));
    assert!(root.join("license.txt").is_file());
    let tools = std::fs::read(root.join("datadir/WTOOLS.SRC")).unwrap();
    assert!(tools.windows(b"FILE:WSPLASH.RUN".len()).any(|x| x == b"FILE:WSPLASH.RUN"));
}

#[test]
#[ignore = "requires the explicitly isolated startup QA HOME/USERPROFILE"]
fn startup_load_game_still_opens_the_native_slot_menu() {
    let qa = std::env::var_os("HOME").unwrap();
    assert_eq!(std::path::Path::new(&qa), std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qa-home"));
    assert_eq!(Some(qa), std::env::var_os("USERPROFILE"));
    let mut r = TestRoom::new();
    spawn_startup(&mut r, 1, false, false);
    let main = windows(&r, "WMAIN")[0];
    r.input.mouse_is_elsewhere = true;
    menu_frame(&mut r);
    menu_frame(&mut r);
    startup_key(&mut r, SCANCODE_RETURN); // wake native keyboard focus, no activation
    startup_key(&mut r, SCANCODE_DOWN);
    assert_eq!(r.focused_item_for_test(MAX_LOCAL_PLAYER as usize, main.ptr()), Some(1));
    startup_key(&mut r, SCANCODE_RETURN);
    for _ in 0..8 {
        menu_frame(&mut r);
    }
    assert_eq!(windows(&r, "WLOADER").len(), 1, "load-game must still show save slots");
    assert!(windows(&r, "WMAIN").is_empty());
    assert!(windows(&r, "WSPLASH").is_empty());
}

#[test]
fn startup_a_native_catalog_has_one_record_of_each_new_texture() {
    let r = TestRoom::new();
    for name in [
        "=KUBOOT", "=KUTRIM", "=KUAIR", "KUR1BG0", "KUR1BG1", "KUR1BG2", "KUR1BG3", "KUR1BG4", "KUR1BG5", "KUR1BG6",
        "KUR1BG7",
    ] {
        let mut padded = [0; 8];
        padded[..name.len()].copy_from_slice(name.as_bytes());
        let count = (0..r.datafile.sdf_num_files as u32)
            .map(|i| r.datafile.sdf_index + i * 16)
            .filter(|&index| r.mem[index + 4] & 15 == SDF_FILE_IS_RGB && r.mem.slice(index + 8, 8) == padded)
            .count();
        assert_eq!(count, 1, "{name}");
        let rgb = r.file(name, SDF_FILE_IS_RGB);
        assert_eq!(r.sdf_read_unsigned_short(rgb + 6), 512, "{name} width");
        assert_eq!(r.sdf_read_unsigned_short(rgb + 8), 512, "{name} height");
    }
    for i in 0..8 {
        assert_ne!(r.file(&format!("BACKDRP{i}"), SDF_FILE_IS_RGB), NULL);
    }
}

fn menu_frame(r: &mut TestRoom) {
    // Use native SSC refresh, focus registration and input, without GPU drawing or a window.
    gl::skip(true);
    r.engine.main_frame_skip = 1;
    r.engine.play_game_active = false;
    r.windows_update();
}

fn startup_key(r: &mut TestRoom, key: usize) {
    r.input.key_down[key] = true;
    r.input.key_pressed[key] = true;
    menu_frame(r);
    r.input.key_down[key] = false;
    r.input.key_pressed[key] = false;
    menu_frame(r);
}

#[test]
fn startup_a_native_menu_keyboard_and_gamepad_use_the_registered_rows() {
    const EVERYONE: usize = MAX_LOCAL_PLAYER as usize;
    for players in [1, 2, 4] {
        let mut r = TestRoom::new();
        spawn_startup(&mut r, players, false, false);
        let menu = windows(&r, "WMAIN")[0];
        r.input.mouse_is_elsewhere = true;
        menu_frame(&mut r);
        menu_frame(&mut r);
        assert_eq!(r.focused_item_for_test(EVERYONE, menu.ptr()), Some(0));
        // A real keyboard or pad input is first used after the mouse.
        // The native guard must show focus and not open New Game.
        let pulse = |r: &mut TestRoom, confirm: bool| {
            if players == 1 {
                let key = if confirm { SCANCODE_RETURN } else { SCANCODE_DOWN };
                r.input.key_down[key] = true;
                r.input.key_pressed[key] = true;
                menu_frame(r);
                r.input.key_down[key] = false;
                r.input.key_pressed[key] = false;
            } else {
                let pad = players - 2;
                let button = if confirm { 1 } else { 21 };
                r.input.joystick_button_down[pad][button] = true;
                r.input.joystick_button_pressed[pad][button] = true;
                menu_frame(r);
                r.input.joystick_button_down[pad][button] = false;
                r.input.joystick_button_pressed[pad][button] = false;
            }
            menu_frame(r);
        };
        pulse(&mut r, true);
        assert_eq!(windows(&r, "WMAIN").len(), 1);
        for item in 1..=3 {
            pulse(&mut r, false);
            assert_eq!(r.focused_item_for_test(EVERYONE, menu.ptr()), Some(item), "players={players}");
        }
        pulse(&mut r, true);
        for _ in 0..8 {
            menu_frame(&mut r);
        }
        assert!(windows(&r, "WMAIN").is_empty(), "Settings must leave main menu");
        assert_eq!(windows(&r, "WSETTING").len(), 1, "one Settings window; players={players}");
        assert!(windows(&r, "WSPAWN").is_empty());
        assert!(windows(&r, "WLOADER").is_empty());
    }
}

#[test]
fn startup_a_native_flags_keep_language_ids_and_tools_gap() {
    const EVERYONE: usize = MAX_LOCAL_PLAYER as usize;
    let mut r = TestRoom::new();
    let config = spawn_startup(&mut r, 1, false, false);
    let menu = windows(&r, "WMAIN")[0];
    menu_frame(&mut r);
    menu_frame(&mut r);
    for item in [0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14] {
        assert!(r.widget_area_for_test(EVERYONE, menu.ptr(), item).is_some(), "native widget {item}");
    }
    assert!(r.widget_area_for_test(EVERYONE, menu.ptr(), 5).is_none());
    // The user requested Brazil first, English second, then all other languages.
    // Preserve registration IDs while verifying the actual left-to-right hit areas.
    let order = [14, 13, 12, 11, 10, 9, 8];
    for pair in order.windows(2) {
        let left = r.widget_area_for_test(EVERYONE, menu.ptr(), pair[0]).unwrap();
        let right = r.widget_area_for_test(EVERYONE, menu.ptr(), pair[1]).unwrap();
        assert!(left[2] < right[0], "flags have the requested order and do not overlap");
    }
    // Preserve the first six native flag targets and add Portuguese at item 14.
    for item in 8..15 {
        let [l, t, right, b] = r.widget_area_for_test(EVERYONE, menu.ptr(), item).unwrap();
        r.input.mouse_is_elsewhere = false;
        r.input.mouse_x = (l + right) * 0.5;
        r.input.mouse_y = (t + b) * 0.5;
        menu_frame(&mut r);
        r.input_update();
        menu_frame(&mut r);
        r.input_update();
        assert_eq!(r.input.mouse_last_object, menu.ptr());
        assert_eq!(r.input.mouse_last_item, item);
        r.input.mouse_pressed[BUTTON0] = true;
        r.input.mouse_down[BUTTON0] = 1;
        menu_frame(&mut r);
        r.input_update();
        r.input.mouse_down[BUTTON0] = 0;
        r.input.mouse_pressed[BUTTON0] = false;
        menu_frame(&mut r);
        r.input_update();
        let expected = if item == 14 { 6 } else { (13 - item) as u8 };
        assert_eq!(r.mem[config + 67], expected, "stored language for widget {item}");
        assert_eq!(r.engine.user_language, expected);
    }
    // The language ID is saved in the existing config byte and native setup restores it.
    let lang = r.file("LANGUAGE", SDF_FILE_IS_RUN);
    r.set_language(0);
    r.fast_run_script(lang, FAST_FUNCTION_SETUP, NULL);
    assert_eq!(r.engine.user_language, 6);
    let credits = r.call("WMAIN.PROJECTCREDIT", &[1]) as Ptr;
    assert_eq!(r.mem.cstr(credits), b"Kenzo - dire\xE7\xE3o e desenvolvimento de Kenzorn");
    r.set_language(15);
    assert_eq!(r.engine.user_language, 0);
    r.set_language(6);
    if DEVTOOL {
        r.input.key_down[6] = true;
        menu_frame(&mut r);
        assert!(r.widget_area_for_test(EVERYONE, menu.ptr(), 5).is_some());
        assert!(r.widget_area_for_test(EVERYONE, menu.ptr(), 6).is_some());
        r.input.key_down[6] = false;
        menu_frame(&mut r);
        assert!(r.widget_area_for_test(EVERYONE, menu.ptr(), 5).is_none());
        assert!(r.widget_area_for_test(EVERYONE, menu.ptr(), 6).is_some());
    }
}

#[test]
fn startup_a_native_bootstrap_is_decoded_and_uploaded_only_once() {
    // TestRoom creates a PID-private archive using the native compiler.
    // Load that raw archive into a fresh Game as real startup does, not an
    // already decoded test room. The platform has no window or GPU worker.
    drop(TestRoom::new());
    let variant = if DEVTOOL { "test_room_devtool" } else { "test_room" };
    let archive = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("{variant}-{}.sdf", std::process::id()));
    let mut g = Box::<Game>::default();
    g.get_mainbuffer();
    g.datafile.sdf_dev_size = [0; 16];
    assert!(g.sdf_load(archive.to_str().unwrap()));
    g.display_kanji_setup();
    gl::skip(true);
    let before = g.datafile.sdf_extra_files;
    let compressed = (0..g.datafile.sdf_num_files as u32)
        .map(|i| g.datafile.sdf_index + i * 16)
        .filter(|&index| {
            matches!(g.mem[index + 4] & 15, SDF_FILE_IS_PCX | SDF_FILE_IS_JPG | SDF_FILE_IS_OGG | SDF_FILE_IS_DDD)
        })
        .count() as i32;
    assert!(!g.draw_animated_startup(0.0, 0.0), "geometric fallback without bootstrap RGB");
    g.prepare_startup_atlas();
    let rgb = g.sdf_find_filetype("=KUBOOT", SDF_FILE_IS_RGB);
    assert_ne!(rgb, NULL);
    let data = g.sdf_index_get_data(rgb);
    let tex = g.mem.u32(data + 2);
    assert_ne!(tex, 0);
    assert_ne!(g.display.texture_ascii, 0);
    for (language, label) in [b"LOADING".as_slice(),b"CHARGEMENT",b"LADEN",b"CARICAMENTO",b"WCZYTYWANIE",b"CARGANDO",b"CARREGANDO"].iter().enumerate() {
        g.engine.user_language = language as u8;
        assert_eq!(g.startup_language_label(), *label);
    }
    g.engine.user_language = 0;
    assert_eq!(g.datafile.sdf_extra_files, before - 2);
    assert!(g.draw_animated_startup(0.5, 0.17), "native atlas renders before normal decode");
    // Repeating preparation does not allocate another record or texture.
    g.prepare_startup_atlas();
    assert_eq!(g.mem.u32(data + 2), tex);
    assert_eq!(g.datafile.sdf_extra_files, before - 2);
    g.sine_table_setup();
    assert!(g.random_setup(5) && g.load_definitions());
    g.sdf_decode(SDF_ALL, true);
    assert_eq!(g.sdf_find_filetype("=KUBOOT", SDF_FILE_IS_RGB), rgb);
    assert_eq!(g.datafile.sdf_extra_files, before - compressed, "one record per compressed asset");
    g.display_load_startup_textures();
    assert_eq!(g.mem.u32(data + 2), tex, "initial full upload must reuse the bootstrap texture");
    println!("native startup index headroom: {}", g.datafile.sdf_extra_files);
}

#[test]
fn portuguese_bootstrap_font_is_prepared_once_without_changing_progress() {
    drop(TestRoom::new());
    let variant = if DEVTOOL { "test_room_devtool" } else { "test_room" };
    let archive = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("{variant}-{}.sdf", std::process::id()));
    let mut g = Box::<Game>::default();
    g.get_mainbuffer();
    g.datafile.sdf_dev_size = [0; 16];
    assert!(g.sdf_load(archive.to_str().unwrap()));
    g.engine.user_language = 6;
    g.display_kanji_setup();
    gl::skip(true);
    let before = g.datafile.sdf_extra_files;
    let count = (0..g.datafile.sdf_num_files as u32)
        .map(|i| g.datafile.sdf_index + i * 16)
        .filter(|&i| matches!(g.mem[i+4] & 15, SDF_FILE_IS_PCX | SDF_FILE_IS_JPG | SDF_FILE_IS_OGG | SDF_FILE_IS_DDD))
        .count() as i32;
    g.prepare_startup_atlas();
    let ascii = g.sdf_find_filetype("=ASCII", SDF_FILE_IS_RGB);
    assert_ne!(ascii, NULL);
    let data = g.sdf_index_get_data(ascii);
    let texture = g.mem.u32(data + 2);
    assert_ne!(texture, 0);
    assert_eq!(g.datafile.sdf_extra_files, before - 2);
    assert!(g.draw_animated_startup(0.25, 0.88));
    g.prepare_startup_atlas();
    assert_eq!(g.datafile.sdf_extra_files, before - 2);
    g.sine_table_setup();
    assert!(g.random_setup(5) && g.load_definitions());
    g.sdf_decode(SDF_ALL, true);
    assert_eq!(g.sdf_find_filetype("=ASCII", SDF_FILE_IS_RGB), ascii);
    assert_eq!(g.datafile.sdf_extra_files, before - count);
    g.display_load_startup_textures();
    assert_eq!(g.mem.u32(data + 2), texture);
}

#[test]
#[ignore = "native offscreen menu art review, isolated QA home only"]
fn ui_r1_stage2_native_menu_route_captures() {
    assert!(cfg!(debug_assertions), "no visible window");
    let project=std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let qa=project.join("qa-home");
    for env in ["HOME","USERPROFILE","APPDATA","LOCALAPPDATA"] {
        assert_eq!(std::path::PathBuf::from(std::env::var_os(env).unwrap()),qa);
    }
    let out=project.join("target/ui-r1-stage2-menus");
    std::fs::create_dir_all(&out).unwrap();
    for (name, steps, item, script, expected, size) in [
        ("settings-169",3,3,"WSETTING",1,(1280,720)),
        ("controls-169",4,4,"WCONTROL",4,(1280,720)),
        ("characters-169",0,0,"WSPAWN",1,(1280,720)),
        ("load-169",1,1,"WLOADER",1,(1280,720)),
        ("scores-169",5,6,"WHISCORE",1,(1280,720)),
        ("settings-43",3,3,"WSETTING",1,(1024,768)),
        ("settings-219",3,3,"WSETTING",1,(1680,720)),
    ] {
        let mut r=TestRoom::new();
        let input=out.join(format!("{name}.inputs.txt")); let frames=out.join(format!("{name}.frames.txt"));
        std::fs::write(&input,"seed 11\n999 end\n").unwrap();
        crate::playtest::start(input.to_str().unwrap(),frames.to_str().unwrap()).unwrap();
        assert!(r.display_setup(size,false));
        assert!(!r.platform.uses_gpu_renderer());
        r.display_load_all_textures();
        crate::playtest::stop_recording_for_benchmark();
        let config=spawn_startup(&mut r,1,false,false);
        r.mem[config+67]=0;
        r.set_language(0);
        r.input.mouse_is_elsewhere=true;
        menu_frame(&mut r); menu_frame(&mut r);
        let menu=windows(&r,"WMAIN")[0];
        startup_key(&mut r,SCANCODE_RETURN);
        for _ in 0..steps {startup_key(&mut r,SCANCODE_DOWN);}
        assert_eq!(r.focused_item_for_test(MAX_LOCAL_PLAYER as usize,menu.ptr()),Some(item),"{name}");
        startup_key(&mut r,SCANCODE_RETURN);
        for _ in 0..8 {menu_frame(&mut r);}
        assert_eq!(windows(&r,script).len(),expected,"native menu route {name}");
        assert!(windows(&r,"WMAIN").is_empty());
        gl::skip(false); display_zbuffer_write_on();
        r.display_clear_buffers();
        r.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();display_texture_on();display_blend_trans();display_cull_on();
        if r.menu.has_backdrop {r.backdrop_draw();}
        r.hints_draw();r.windows_update();
        gl::show::<()>(|_,_|Ok(())).unwrap();
        crate::playtest::drawing::save_picture(out.join(format!("{name}.bmp")).to_str().unwrap()).unwrap();
        if script == "WSETTING" {
            let settings=windows(&r,"WSETTING")[0];
            let audience=MAX_LOCAL_PLAYER as usize;
            let areas:Vec<_>=(0..18).map(|id| {
                let rect=r.widget_area_for_test(audience,settings.ptr(),id).expect("real settings control");
                assert!(rect[0]>=-0.2 && rect[1]>=-0.2 && rect[2]<=r.display.virtual_x+0.2 && rect[3]<=r.display.virtual_y+0.2,"{name} widget {id} out of bounds: {rect:?}");
                assert!(rect[2]>rect[0] && rect[3]>rect[1],"{name} widget {id} empty");
                rect
            }).collect();
            for i in 0..areas.len() {
                for j in i+1..areas.len() {
                    let a=areas[i];let b=areas[j];
                    let dx=a[2].min(b[2])-a[0].max(b[0]);
                    let dy=a[3].min(b[3])-a[1].max(b[1]);
                    assert!(dx<=0.2 || dy<=0.2,"{name} controls {i}/{j} overlap: {a:?}, {b:?}");
                }
            }
            let flags=[r.mem[config+98],r.mem[config+99],r.mem[config+100],r.mem[config+103]];
            startup_key(&mut r,SCANCODE_ESCAPE);
            for _ in 0..8 {menu_frame(&mut r);}
            assert_eq!(windows(&r,"WMAIN").len(),1,"{name} native Back returns to main");
            assert_eq!([r.mem[config+98],r.mem[config+99],r.mem[config+100],r.mem[config+103]],flags,"cancel preserves isolated config");
            println!("{name}: 18 native controls inside viewport, no overlap, Back retained");
        }

        gl::skip(true);
    }
}


#[test]
#[ignore = "explicit native modal and forest shop visual QA with isolated profile"]
fn ui_r1_stage4_native_gameplay_modals() {
    use crate::graphics::camera::Camera;
    let project=std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let qa=project.join("qa-home");
    for var in ["HOME","USERPROFILE","APPDATA","LOCALAPPDATA"] {
        assert_eq!(std::path::PathBuf::from(std::env::var_os(var).unwrap()),qa);
    }
    assert!(cfg!(debug_assertions));
    let out=project.join("target/ui-r1-gameplay-modals");
    std::fs::create_dir_all(&out).unwrap();
    let (mut r,hero)=super::forest_tests::new_map();
    let status=r.open_status(hero);
    r.call("MAPGEN.SETUP",&[]);
    let city=super::forest_tests::forest_rooms(&mut r).into_iter().find(|n| {
        let srf=r.map_get(*n,MAP_ROOM_SRF).unwrap() as Ptr;
        r.forest_room_number(srf)==Some(0)
    }).unwrap();
    let from=super::forest_tests::neighbors(&r,city)[0];
    r.call("MAPGEN.SETCURRENTROOM",&[from]);
    r.call("CDOOR.CHANGEROOM",&[city,1]);
    let input=out.join("input.txt");let frames=out.join("frames.txt");
    std::fs::write(&input,"seed 22\n999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(),frames.to_str().unwrap()).unwrap();
    r.engine.play_game_active=true;
    assert!(r.display_setup((1280,720),false));
    assert!(!r.platform.uses_gpu_renderer());
    r.display_load_all_textures();
    let srf=r.map_get(city,MAP_ROOM_SRF).unwrap() as Ptr;
    r.call("MAPGEN.TEXTURESET",&[srf as i32,0,0]);
    crate::playtest::stop_recording_for_benchmark();
    r.input.mouse_is_elsewhere=true;
    let width=r.system_get(crate::script::system::SYS_SCREENPARAMS,0,2) as f32;
    r.mem.set(status.x(),width*0.5);
    for i in 0..32 {
        let wave=r.file(&format!("MPWAWA{i:02}"),SDF_FILE_IS_RGB);
        let shimmer=r.file(&format!("MPSHIM{i:02}"),SDF_FILE_IS_RGB);
        r.water.texture_water[i]=r.mem.u32(wave+2);
        r.water.texture_shimmer[i]=r.mem.u32(shimmer+2);
    }
    r.display.line_mode=3;
    r.display.volumetric_shadows_on=false;
    let picture=|r:&mut TestRoom,name:&str| {
        gl::skip(false);
        r.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[40,40,40]);
        display_zbuffer_write_on();
        r.display_clear_buffers();
        r.character_bone_frame_all();
        let [x,y]=r.place(hero); let z=r.mem.get(hero.z());
        r.display.drawing_world=true;
        let cam=Camera{turn:[27500,4500],turn_add:[0;2],distance:35.,wanted_distance:35.,target:[x,y,z+2.]};
        r.display_look_from(&cam);
        display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
        r.draw_world();
        r.display.drawing_world=false;
        r.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();display_texture_on();display_blend_trans();display_cull_on();
        r.encounter_draw();r.hints_draw();r.windows_update();
        gl::show::<()>(|_,_|Ok(())).unwrap();
        crate::playtest::drawing::save_picture(out.join(format!("{name}.bmp")).to_str().unwrap()).unwrap();
        gl::skip(true);
    };
    let shops=r.particles("PSHOP");
    assert_eq!(shops.len(),4);
    for (i,shop) in shops.iter().enumerate() {
        let [x,y,z]=[shop.x(),shop.y(),shop.z()].map(|p|r.mem.get(p));
        r.mem.set_floats(hero.ptr(),&[x+1.,y,z]);
        r.run(10);
        assert_eq!(r.call_as(status.ptr(),"WSTATUS.OPENPANELS",&[status.ptr() as i32,hero.ptr() as i32]),1);
        picture(&mut r,&format!("shop-{i}"));
        r.call_as(status.ptr(),"WSTATUS.CLOSEPANELS",&[status.ptr() as i32]);
        assert_ne!(r.mem[status.ptr()+140],0,"real shop stock at door {i}");
    }
    let floor=r.room_heightmap_height(r.common.roombuffer,0.,0.);
    r.mem.set_floats(hero.ptr(),&[0.,0.,floor]);
    r.call_as(status.ptr(),"WSTATUS.REFRESH",&[]);
    r.run(10);
    let pause_script=r.file("WPAUSE",SDF_FILE_IS_RUN);
    let pause=Window::from_ptr(r.obj_spawn(WINDOW,width*0.5,150.,1.,pause_script,65535)).unwrap();
    assert_eq!(r.engine.pause_active,1);
    picture(&mut r,"pause");
    // Capture actual registered pause child modes; no mock UI or data.
    r.mem[pause.ptr()+13]=1;
    r.call_as(pause.ptr(),"WAUTOMAP.OPENFORALL",&[]);
    assert_eq!(windows(&r,"WAUTOMAP").len(),1);
    for _ in 0..3 { r.windows_update(); }
    picture(&mut r,"automap");
    let map=windows(&r,"WAUTOMAP")[0];
    r.mem[map.ptr()+13]=255;
    r.windows_update();
    assert!(windows(&r,"WAUTOMAP").is_empty());
    r.mem.set_str(hero.name().ptr(),"Forest guide");
    r.message_add(hero.name().ptr(),NULL);
    r.mem[pause.ptr()+13]=2;
    picture(&mut r,"messages");
    r.mem[pause.ptr()+13]=3;
    picture(&mut r,"confirm-exit");
    r.mem[pause.ptr()+13]=0;
    r.call_as(pause.ptr(),"WPAUSE.RESUME",&[]);
    assert_eq!(r.engine.pause_active,0);
    assert!(windows(&r,"WPAUSE").is_empty());
    let message_script=r.file("WMESSAGE",SDF_FILE_IS_RUN);
    let message=Window::from_ptr(r.obj_spawn(WINDOW,0.,0.,0.,message_script,65535)).unwrap();
    r.mem.set(message.y(),0.0);
    picture(&mut r,"message-panel");
    assert_eq!(r.map_get(0,MAP_ROOM_CURRENT),Some(city));
}


#[test]
#[ignore = "native CPU loading animation capture with fixed progress and synthetic clock"]
fn startup_continuous_portal_native_at_fixed_progress() {
    use std::time::{Duration, Instant};
    let project=std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let qa=project.join("qa-home");
    for var in ["HOME","USERPROFILE","APPDATA","LOCALAPPDATA"] {
        assert_eq!(std::path::PathBuf::from(std::env::var_os(var).unwrap()),qa);
    }
    assert!(cfg!(debug_assertions));
    let out=project.join("target/continuous-loader-native");
    std::fs::create_dir_all(&out).unwrap();
    let input=out.join("input.txt");let frames=out.join("frames.txt");
    std::fs::write(&input,"seed 11\n999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(),frames.to_str().unwrap()).unwrap();
    let mut r=TestRoom::new();
    assert!(r.display_setup((1280,720),false));
    assert!(!r.platform.uses_gpu_renderer());
    r.display_load_all_textures();
    r.display_kanji_setup();
    crate::playtest::stop_recording_for_benchmark();
    gl::skip(false);
    let picture=|name:&str| {
        let path=out.join(format!("{name}.bmp"));
        let hash=crate::playtest::drawing::save_picture(path.to_str().unwrap()).unwrap();
        let bytes=std::fs::read(path).unwrap();
        let pixel=|x:usize,y:usize| {
            let i=54+(y*1280+x)*4;
            [bytes[i],bytes[i+1],bytes[i+2]]
        };
        (hash,pixel(400,480),pixel(680,480))
    };
    r.display_loadin(0.45);
    let initial=picture("45pct-0");
    let start=Instant::now();
    for (i,ms) in [1000,2000,3000,4000,5000].iter().enumerate() {
        assert!(r.startup_refresh_at(start+Duration::from_millis(*ms)));
        let frame=picture(&format!("45pct-{}",i+1));
        assert_ne!(initial.0,frame.0,"native frame must animate at unchanged progress");
        assert_eq!((initial.1,initial.2),(frame.1,frame.2),"bar fill and empty center must stay unchanged");
    }
    r.display_loadin(0.90);
    let more=picture("90pct");
    assert_ne!(initial.2,more.2,"a real progress callback fills more of the bar");
    r.display_loadin(1.0);
    picture("100pct");
    assert!(!r.startup_refresh_at(Instant::now()+Duration::from_secs(2)),"no redraw after load completed");
    gl::skip(true);
}


#[test]
fn startup_high_rate_selection_stable_without_simulation_ticks() {
    const EVERYONE: usize = MAX_LOCAL_PLAYER as usize;
    let mut r = TestRoom::new();
    spawn_startup(&mut r, 1, false, false);
    let menu = windows(&r, "WMAIN")[0];
    r.input.mouse_is_elsewhere = true;
    r.input.mouse_last_x = r.input.mouse_x;
    r.input.mouse_last_y = r.input.mouse_y;
    menu_frame(&mut r);
    menu_frame(&mut r);
    startup_key(&mut r, SCANCODE_RETURN);
    assert_eq!(r.focused_item_for_test(EVERYONE, menu.ptr()), Some(0));
    for skip in [1, 0, 0, 2, 0, 1, 0, 0] {
        r.engine.main_frame_skip = skip;
        r.windows_update();
        assert_ne!(r.mem.get(menu.stat(0)) >> 8, 0, "selected menu row flickered at frame_skip={skip}");
    }
    startup_key(&mut r, SCANCODE_DOWN);
    assert_eq!(r.focused_item_for_test(EVERYONE, menu.ptr()), Some(1));
    for skip in [0, 1, 0, 2, 0] {
        r.engine.main_frame_skip = skip;
        r.windows_update();
        assert_eq!(r.mem.get(menu.stat(0)) >> 8, 0, "old row stayed selected");
        assert_ne!(r.mem.get(menu.stat(18)) >> 8, 0, "new row flickered at frame_skip={skip}");
    }
    assert_eq!(windows(&r, "WMAIN").len(), 1, "no unsolicited activation");
}


#[test]
fn creature_preview_native_model_bindings_for_all_fifteen() {
    let mut r = TestRoom::new();
    let entries = [
        ("CRAT",0,"K3RAT",0),("CRAT",64,"K3LAB",0),("CRAT",128,"K3PLAG",0),
        ("CSLIMETT",0,"K3ETTE",0),("CSLIMETT",64,"K3OZET",0),
        ("CLUMPKIN",0,"K3LUMP",2),("CLUMPKIN",64,"K3GOB",2),
        ("CSLIME",0,"K3SLIM",0),("CSLIME",64,"K3OOZE",0),
        ("CTRANCH",0,"K3TRAN",0),("CROACHIE",0,"K3ROAC",0),("CWRAITHE",0,"K3GHST",0),
        ("CCARRION",192,"KRTENG",0),("CSNAKE",192,"KRVIPER",0),("CWARLOCK",0,"KREPLAY",0)
    ];
    for (i,(script, subtype, model, slot)) in entries.into_iter().enumerate() {
        let xy = [-20. + (i%4) as f32*10., -18. + (i/4) as f32*10.];
        let h=r.spawn(script,xy,TEAM_MONSTER,subtype);
        assert_eq!(r.model_slot_get_ptr(h.model(slot).ptr()), r.file(model,SDF_FILE_IS_RDY),"native {script} subtype {subtype}");
    }
    r.run(2);
}


#[test]
fn visual_polish_castle_recruitment_marker_and_sewer_source_height() {
    let mut r = TestRoom::new();
    let h = r.spawn_player([0.,0.], 0);
    let w = r.open_status(h);
    let enter = |r: &mut TestRoom, name: &str, area: u8| {
        r.map_clear();
        let file = r.file(name, SDF_FILE_IS_SRF);
        assert!(r.map_add_room(file, 0., 0., 0, 0, 0, 0, 0, 0, area, 65535, 0), "{name}");
        r.call("MAPGEN.SETCURRENTROOM", &[0]);
    };
    // A real marker authored in the indoor castle recruitment map, not a fake shop.
    enter(&mut r,"TOWN004",0);
    assert_eq!(r.call("PSHOP.ISDOORSHOP", &[14]),1);
    assert_eq!(r.call("PSHOP.ISDOORSHOP", &[15]),0);
    let marker=r.particles("PSHOP").into_iter().find(|p|r.mem[p.misc(7)]==14).expect("real recruitment sign");
    let xyz=[r.mem.get(marker.x()),r.mem.get(marker.y()),r.mem.get(marker.z())];
    r.mem.set_floats(h.ptr(),&xyz);
    r.mem.set(h.money(),1000);
    r.mem.set(w.stat(5),0);
    let script=r.file("PSHOP",SDF_FILE_IS_RUN);
    r.fast_run_script(script,FAST_FUNCTION_REFRESH,marker.ptr());
    let recruited=r.call_as(w.ptr(),"WSTATUS.BUYCOMPANION",&[w.ptr() as i32,h.ptr() as i32,0]);
    assert_ne!(recruited,0,"native marker allows purchase");
    assert_eq!(r.mem.get(h.money()),800);
    for name in ["SEWER006","SEWER012"] {
        let mut sewer=TestRoom::new();
        enter(&mut sewer,name,2);
        assert_eq!(sewer.call("PSHOP.ISDOORSHOP",&[14]),0);
        assert_eq!(sewer.call("PFALL.SOURCEHEIGHT",&[]),9, "native region-specific source height");
        // A native source spawned with the authored script, on an isolated
        // waterfall fixture (map object selection depends on the room seed).
        let pf=sewer.file("PFALL",SDF_FILE_IS_RUN);
        let emitter=Particle::from_ptr(sewer.obj_spawn(PARTICLE,0.,0.,25.,pf,65535)).unwrap();
        sewer.mem[emitter.event()]=EVENT_TIMER as u8;
        sewer.fast_run_script(pf,FAST_FUNCTION_EVENT,emitter.ptr());
        assert!(sewer.mem.get(emitter.z()) <= 10.0, "sewer source height");
    }
}

#[test]
fn portuguese_books_preserve_artwork_and_select_native_files() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("datadir");
    for (number, original, translated, pages) in [
        (40, "BKGUIDE", "PTGUIDE", 24),
        (41, "BKMAGIC1", "PTMAGIC", 15),
        (42, "BKBEAST", "PTBEAST", 19),
        (43, "BKARMS", "PTARMS", 12),
        (44, "BKROGUE", "PTROGUE", 7),
    ] {
        let src = std::fs::read(root.join(format!("{original}.DAT"))).unwrap();
        let pt = std::fs::read(root.join(format!("{translated}.DAT"))).unwrap();
        let mask = std::fs::read(root.join(format!("{translated}M.DAT"))).unwrap();
        assert_eq!(src.len(), pages * 375);
        assert_eq!(pt.len(), src.len());
        assert_eq!(mask.len(), src.len());
        if number != 44 {
            for (i, &glyph) in src.iter().enumerate() {
                if !(32..=126).contains(&glyph) {
                    assert_eq!(pt[i], glyph, "original art {translated} byte {i}");
                    assert_eq!(mask[i], 0, "art must use the legacy texture");
                }
            }
            assert!(mask.contains(&1));
        }
        for (&glyph, &mark) in pt.iter().zip(&mask) {
            assert!(mark <= 1);
            if mark == 1 {
                assert!((0x83..=0x8E).contains(&glyph)
                    || [224,225,226,227,231,233,234,237,243,244,245,250,252].contains(&glyph));
            }
        }
        for language in [0, 6] {
            let mut r = TestRoom::new();
            r.engine.language_file[6] = r.file("PTBR", SDF_FILE_IS_LAN);
            r.set_language(language);
            let hero = r.spawn_player([0., 0.], 0);
            r.item.global_item_index = number;
            r.call_for(hero, "IBOOK.EFFECT", &[hero.ptr() as i32]);
            let book = windows(&r, "WBOOK")[0];
            let expected = if language == 6 { translated } else { original };
            assert_eq!(r.mem.u32(book.ptr()+68), r.file(expected, SDF_FILE_IS_DAT));
            if number == 44 && language == 6 {
                let mark = r.file("PTROGUEM", SDF_FILE_IS_DAT);
                let ptr = r.file("PTROGUE", SDF_FILE_IS_DAT);
                let stack = r.mem.enter();
                let msg = r.mem.alloca(16);
                r.mem.set_str(msg, "Você");
                r.call_as(book.ptr(), "WBOOK.ROGMESSAGE", &[msg as i32]);
                assert_eq!(r.mem.slice(ptr+725,4), b"Voc\xEA");
                assert_eq!(r.mem.slice(mark+725,4), &[0,0,0,1]);
                r.mem.leave(stack);
            }
        }
    }
}

#[test]
fn book_bookmark_stable_at_zero_simulation_ticks() {
    let mut r=TestRoom::new();
    let h=r.spawn_player([0.,0.],0);
    let script=r.file("WBOOK",SDF_FILE_IS_RUN);
    let book=Window::from_ptr(r.obj_spawn(WINDOW,200.,150.,1.,script,65535)).unwrap();
    r.mem.set(book.binding(),h.number());
    let file=r.file("BKGUIDE",SDF_FILE_IS_DAT);
    r.mem.set_u32(book.ptr()+68,file);
    r.input.mouse_is_elsewhere=true;
    r.input.mouse_last_x=r.input.mouse_x;
    r.input.mouse_last_y=r.input.mouse_y;
    menu_frame(&mut r);
    menu_frame(&mut r);
    // Select the registered bookmark using native pad focus, rather than
    // asserting that an unfocused button is highlighted.
    use crate::ui::focus::Action;
    const EVERYONE: usize = MAX_LOCAL_PLAYER as usize;
    let player = if r.widget_area_for_test(EVERYONE,book.ptr(),0).is_some() { EVERYONE } else { 0 };
    assert!(r.action_at_widget_for_test(player,book.ptr(),0,Action::ButtonY), "bookmark selectable by controller");
    r.fast_run_script(script,FAST_FUNCTION_REFRESH,book.ptr());
    r.end_window_view();
    assert_eq!(r.focused_item_for_test(player,book.ptr()),Some(0));
    let area=r.widget_area_for_test(player,book.ptr(),0).unwrap();
    for skip in [1,0,0,2,0,1,0,0]{
        r.engine.main_frame_skip=skip;
        r.windows_update();
        assert_eq!(windows(&r,"WBOOK").len(),1,"book closed spontaneously");
        assert_eq!(r.focused_item_for_test(player,book.ptr()),Some(0),"bookmark lost controller focus");
        assert_eq!(r.widget_area_for_test(player,book.ptr(),0),Some(area),"bookmark size flickered");
        assert_ne!(r.mem[book.ptr()+20],0,"bookmark lost selected state at {skip}");
    }
    assert!(r.action_at_widget_for_test(player,book.ptr(),0,Action::Confirm));
    r.fast_run_script(script,FAST_FUNCTION_REFRESH,book.ptr());
    r.end_window_view();
    r.windows_update();
    assert!(windows(&r,"WBOOK").is_empty(),"confirm closes native book");
}

/// Native wall assembly uses the genuine CDOOR shutter/passage, never a
/// second painted grate on its trim. Close and reopen each actual authored
/// gate individually; unrelated decorative wall and water strips survive.
#[test]
fn sewer_native_gate_frames_keep_original_flags_without_painted_grate() {
    use crate::world::room::{ROOM_WALL_FLAG_LOW_PASSAGE, ROOM_WALL_FLAG_LOW_SHUTTER};
    fn strip_faces(r: &TestRoom, slot: u8) -> Vec<[u16; 3]> {
        let buf = r.common.roombuffer;
        let mut p = buf + r.mem.u32(buf + SRF_TRIANGLE_OFFSET);
        for i in 0..32u8 {
            let strips = r.mem.u16(p) as u32;
            p += 2;
            let mut faces = Vec::new();
            for _ in 0..strips {
                let count = r.mem.u16(p) as u32;
                p += 2;
                if i == slot {
                    for j in 2..count {
                        let mut face = [j-2,j-1,j].map(|v| r.mem.u16(p+v*4));
                        face.sort_unstable();
                        faces.push(face);
                    }
                }
                p += 4*count;
            }
            if i == slot {
                faces.sort_unstable();
                return faces;
            }
        }
        unreachable!()
    }
    let mut r = TestRoom::new();
    let wall_file = r.file("WALLSET0", SDF_FILE_IS_DDD);
    let door_script = r.file("CDOOR", SDF_FILE_IS_RUN);
    // TestRoom decodes RGB data without uploading textures to a graphics
    // device. Provide distinct stand-in handles at the exact native upload
    // field; MAPGEN.TEXTURESET still has to resolve both real RGB resources.
    let moss = r.file("MPZMOSS", SDF_FILE_IS_RGB);
    let grate = r.file("MPZDRAIN", SDF_FILE_IS_RGB);
    assert_ne!(moss, grate);
    let previous_moss = r.mem.u32(moss + 2);
    let previous_grate = r.mem.u32(grate + 2);
    let moss_handle = 0x1357u32;
    let grate_handle = 0x2468u32;
    r.mem.set_u32(moss + 2, moss_handle);
    r.mem.set_u32(grate + 2, grate_handle);
    let cases = [("SEWER006",4),("SEWER009",2),("SEWER012",3),
                 ("SEWER015",2),("SEWERBS0",1),("SEWERBS1",1)];
    let mut gates_seen=0;
    for (name, expected_count) in cases {
        r.obj_setup();
        r.map_clear();
        let file = r.file(name, SDF_FILE_IS_SRF);
        assert!(r.map_add_room(file,0.,0.,0,0,0,3,0,0,2,65535,0));
        r.map.map_current_room=0;
        let material = file+r.sdf_read_unsigned_int(file+SRF_TEXTURE_OFFSET);
        assert_eq!(r.mem.slice(material+40,8),b"MPZDRAIN");
        assert_eq!(r.mem.slice(material+32+26*8,8),b"MPZMOSS\0");
        assert_eq!(r.mem[material+26],r.mem[material+1]);
        assert_ne!(r.mem[material+26] & 2,0);
        let wall = file+r.sdf_read_unsigned_int(file+SRF_EXTERIOR_WALL_OFFSET);
        let vertices = file+r.sdf_read_unsigned_int(file+SRF_VERTEX_OFFSET)+2;
        let count = r.sdf_read_unsigned_short(wall) as u32;
        let point = |r:&TestRoom,i:u32| {
            let vertex = r.sdf_read_unsigned_short(wall+2+3*i) as u32;
            [0,2,4].map(|n| r.sdf_read_unsigned_short(vertices+6*vertex+n) as i16 as f32/256.)
        };
        let gates:Vec<_>=(0..count).filter(|i| matches!(r.mem[wall+4+3*i]&15,
            ROOM_WALL_FLAG_LOW_PASSAGE | ROOM_WALL_FLAG_LOW_SHUTTER)).collect();
        assert_eq!(gates.len(),expected_count,"{name}");
        r.mem.fill(MAP_ROOM_DATA+24,255,5);
        r.map_enter_room(file,wall_file,0);
        assert!(strip_faces(&r,26).is_empty(),"{name}: unused wall has gate alias");
        assert!(!strip_faces(&r,1).is_empty(),"{name}: decorative grating missing");
        let water=(strip_faces(&r,30),strip_faces(&r,31));
        assert!(!water.1.is_empty());
        let mut alias_faces=None;
        for gate in gates {
            r.obj_setup();
            r.mem.fill(MAP_ROOM_DATA+24,255,5);
            r.mem[MAP_ROOM_DATA+24]=gate as u8;
            r.map_enter_room(file,wall_file,0);
            r.call("MAPGEN.TEXTURESET",&[file as i32,0,0]);
            let buf=r.common.roombuffer;
            let tex=buf+r.mem.u32(buf+SRF_TEXTURE_OFFSET);
            assert_eq!(r.mem[tex+26*8+4],r.mem[tex+8+4],"{name} native gate flags");
            assert_eq!(r.mem.u32(tex+26*8),moss_handle,"{name} moss alias binding");
            assert_eq!(r.mem.u32(tex+4*8),moss_handle,"{name} original moss binding");
            assert_eq!(r.mem.u32(tex+8),grate_handle,"{name} retained decorative grate binding");
            let faces=strip_faces(&r,26);
            assert!(!faces.is_empty(),"{name} gate {gate} still uses painted grate");
            if let Some(n)=alias_faces { assert_eq!(faces.len(),n,"{name} gate {gate} duplicate trim"); }
            else { alias_faces=Some(faces.len()); }
            assert!(!strip_faces(&r,1).is_empty(),"{name}: unrelated grate was removed");
            assert_eq!((strip_faces(&r,30),strip_faces(&r,31)),water,"{name}: water geometry changed when gate opened");
            let a=point(&r,(gate+count-1)%count);
            let b=point(&r,gate);
            let dx=b[X]-a[X];let dy=b[Y]-a[Y];let l=dx.hypot(dy);
            let mid=[(a[X]+b[X])*0.5+dy/l*0.9,(a[Y]+b[Y])*0.5-dx/l*0.9];
            let door=(0..MAX_CHARACTER as u32).map(Character::nth).find(|&ch|
                r.is_alive(ch)&&r.object.main_character_script_start[ch.number() as usize]==door_script
                && (r.place(ch)[X]-mid[X]).hypot(r.place(ch)[Y]-mid[Y])<0.02)
                .unwrap_or_else(||panic!("{name} gate {gate}: no native door at {mid:?}"));
            assert_eq!(r.mem.get(door.box_size()),7.0);
            assert_eq!(r.mem[door.height()],12);
            let expected_subtype=if r.mem[wall+4+3*gate]&15==ROOM_WALL_FLAG_LOW_SHUTTER {2}else{0};
            assert_eq!(r.mem[door.equip_colors(0)]>>6,expected_subtype);
            let expected_spin=((f64::atan2(dy as f64,dx as f64)*10430.37835047) as i32 as u16).wrapping_add(16384);
            assert!((r.mem.get(door.spin()).wrapping_sub(expected_spin) as i16).unsigned_abs()<=1,
                "{name} gate {gate}: door orientation changed");
            gates_seen+=1;
        }
    }
    assert_eq!(gates_seen,13);
    r.mem.set_u32(moss + 2, previous_moss);
    r.mem.set_u32(grate + 2, previous_grate);
}

#[test]
fn cellar_pet_plaque_ground_marker_native_purchase_preserves_ownership_and_prices() {
    let mut r=TestRoom::new();
    let h=r.spawn_player([0.,0.],0);
    let w=r.open_status(h);
    let h2=r.spawn_player([0.,0.],0);
    let w2=r.open_status(h2);
    r.mem.set_u16(LOCAL_PLAYER_CHARACTER,h.number());
    r.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,h2.number());
    r.input.player_device_type[0]=PLAYER_DEVICE_KEYBOARD;
    r.input.player_device_type[1]=PLAYER_DEVICE_JOYSTICK_1;
    r.mem.set(w.binding(),h.number());
    r.mem.set(w2.binding(),h2.number());
    let player_word=r.mem.get(w2.stat(2));
    r.mem.set(w2.stat(2),(player_word&0xff00)|1);
    r.map_clear();
    let map=r.file("CELLR008",SDF_FILE_IS_SRF);
    assert!(r.map_add_room(map,0.,0.,0,0,0,0,0,0,2,65535,0));
    r.call("MAPGEN.SETCURRENTROOM",&[0]);
    assert_eq!(r.call("PSHOP.ISDOORSHOP",&[15]),1);
    assert_eq!(r.call("PSHOP.ISDOORSHOP",&[14]),0);
    let marker=r.particles("PSHOP").into_iter().find(|p|r.mem[p.misc(7)]==15).expect("real pet plaque");
    let [x,y,z]=[r.mem.get(marker.x()),r.mem.get(marker.y()),r.mem.get(marker.z())];
    assert!((z-76.0/256.0).abs()<0.02,"marker at native floor, not old roof height");
    let script=r.file("PSHOP",SDF_FILE_IS_RUN);
    r.mem.set_floats(h.ptr(),&[x,y-2.,0.]);
    r.mem.set_floats(h2.ptr(),&[x,y+2.,0.]);
    r.mem.set(h.money(),199);
    r.mem.set(h2.money(),200);
    r.mem.set(w.stat(5),0);
    r.mem.set(w2.stat(5),0);
    r.fast_run_script(script,FAST_FUNCTION_REFRESH,marker.ptr());
    assert_eq!(r.mem.get(marker.flags()),0,"no invisible roof collision at plaque");
    assert_eq!(r.mem.get(w.stat(5))>>8,1);
    assert_eq!(r.mem.get(w2.stat(5))>>8,1);
    assert_eq!(r.call_as(w.ptr(),"WSTATUS.BUYCOMPANION",&[w.ptr() as i32,h.ptr() as i32,0]),0,"insufficient gold");
    assert_eq!(r.mem.get(h.money()),199);
    // Opening or leaving the panel costs no gold and spawns no companion.
    r.mem.set(h.money(),200);
    r.mem.set_floats(h.ptr(),&[x+10.,y,0.]);
    let status=r.file("WSTATUS",SDF_FILE_IS_RUN);
    r.fast_run_script(status,FAST_FUNCTION_REFRESH,w.ptr());
    assert_eq!(r.mem.get(w.stat(5))>>8,0,"walking away cancels the pet panel");
    assert_eq!(r.call_as(w.ptr(),"WSTATUS.BUYCOMPANION",&[w.ptr() as i32,h.ptr() as i32,0]),0);
    assert_eq!(r.mem.get(h.money()),200,"closed panel cannot charge");
    r.mem.set_floats(h.ptr(),&[x,y-2.,0.]);
    r.fast_run_script(script,FAST_FUNCTION_REFRESH,marker.ptr());
    assert_eq!(r.mem.get(w.stat(5))>>8,1,"return to plaque reopens native stock");
    let child=r.call_as(w2.ptr(),"WSTATUS.BUYCOMPANION",&[w2.ptr() as i32,h2.ptr() as i32,1]);
    let puppy=Character::from_ptr(child as u32).expect("puppy purchase");
    assert_eq!(r.mem.get(h2.money()),0);
    assert_eq!(r.mem.get(puppy.owner()),h2.number());
    assert_eq!(r.model_slot_get_ptr(puppy.model(2).ptr()),r.file("PUPPY",SDF_FILE_IS_RDY));
    assert_eq!(r.call_as(w2.ptr(),"WSTATUS.BUYCOMPANION",&[w2.ptr() as i32,h2.ptr() as i32,1]),0,"repeat without gold");
    assert_eq!(r.mem.get(h2.money()),0);
    r.mem.set(h.money(),200);
    let child=r.call_as(w.ptr(),"WSTATUS.BUYCOMPANION",&[w.ptr() as i32,h.ptr() as i32,0]);
    let kitten=Character::from_ptr(child as u32).expect("kitten purchase");
    assert_eq!(r.mem.get(h.money()),0);
    assert_eq!(r.mem.get(kitten.owner()),h.number());
    assert_eq!(r.model_slot_get_ptr(kitten.model(2).ptr()),r.file("KITTEN",SDF_FILE_IS_RDY));
    let textures=map+r.sdf_read_unsigned_int(map+SRF_TEXTURE_OFFSET);
    assert_eq!(r.mem[textures+21],3,"plaque does not contribute lines or height");
    assert_eq!(r.mem.slice(textures+32+21*8,8),b"KCPETS\0\0");
    assert_ne!(r.file("KCPETS",SDF_FILE_IS_RGB),0);
}

#[test]
fn project_credits_use_shared_native_text_in_all_six_languages() {
    let mut r=TestRoom::new();
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for (i,language) in ["ENGLISH","FRENCH","GERMAN","ITALIAN","POLISH","SPANISH"].iter().enumerate() {
        let file=r.file(language,SDF_FILE_IS_LAN);
        r.engine.language_file[i]=file;
        r.set_language(i as i32);
        for (part,expected) in [
            (0,"Aaron | Kenzo | Rytix"),(1,"Kenzo - Kenzorn direction and development"),
            (2,"Rytix - Rust engine, graphics and split-screen performance"),
            (3,"Vulpes Corsac - technical collaboration"),(4,"Special thanks: onlynyuu"),
        ] {
            let text=r.call("WMAIN.PROJECTCREDIT",&[part]) as Ptr;
            assert_ne!(text,NULL);
            assert_eq!(r.mem.str(text),expected,"{language}, credit {part}");
        }
    }
    for (script,reference) in [("WMAIN.SRC","ProjectCredit(0)"),("WSPLASH.SRC","WMAIN.ProjectCredit(0)"),("WENDING.SRC","WMAIN.ProjectCredit(0)")] {
        let data=std::fs::read(root.join("datadir").join(script)).unwrap();
        assert!(data.windows(reference.len()).any(|x|x==reference.as_bytes()),"actual credit display {script}");
    }
    let main=std::fs::read(root.join("datadir/WMAIN.SRC")).unwrap();
    let line=b"WindowString(WHITE, -StringLength(ProjectCredit(0))*0.5, footer+3.15, ProjectCredit(0))";
    assert!(main.windows(line.len()).any(|x|x==line),"main lead attribution uses the same white native font and centering as copyright");
    let old=b"BookCenterSharp(YELLOW,0.0,footer+3.15";
    assert!(!main.windows(old.len()).any(|x|x==old),"no distinct serif/yellow credit footer");
    let ending=std::fs::read(root.join("datadir/WENDING.SRC")).unwrap();
    for text in ["TEXT_ENDING_ORIGINAL_CREATOR","TEXT_ENDING_COPYRIGHT","WMAIN.ProjectCredit(1)","WMAIN.ProjectCredit(2)","WMAIN.ProjectCredit(3)","WMAIN.ProjectCredit(4)"] {
        assert!(ending.windows(text.len()).any(|x|x==text.as_bytes()),"ending retains {text}");
    }
    let docs=std::fs::read_to_string(root.join("CREDITS.md")).unwrap();
    for name in ["Aaron Bishop","Kenzo","Rytix","Vulpes Corsac","onlynyuu","GNU General Public License"] { assert!(docs.contains(name)); }
}


#[test]
fn portuguese_signage_routes_native_materials_without_mutating_geometry_or_other_languages() {
    use crate::graphics::texture::PORTUGUESE_SIGNAGE;
    let mut r = TestRoom::new();
    gl::skip(true);
    r.display_load_all_textures();
    let source_maps = [
        "TOWN000", "CELLR008", "FORARTR1", "CAVESTN0", "DESTOWN0",
        "MINESTN0", "WIZTWN0", "WIZCITY0", "WIZBOSS1",
    ];
    let other_texture = r.file("=ASCII", SDF_FILE_IS_RGB);
    let other_id = r.mem.u32(other_texture + 2);
    for (slot, &(original, translated)) in PORTUGUESE_SIGNAGE.iter().enumerate() {
        let a = r.file(original, SDF_FILE_IS_RGB);
        let b = r.file(translated, SDF_FILE_IS_RGB);
        assert_ne!(a, b);
        assert_eq!(
            [r.sdf_read_unsigned_short(a + 6), r.sdf_read_unsigned_short(a + 8)],
            [r.sdf_read_unsigned_short(b + 6), r.sdf_read_unsigned_short(b + 8)],
            "{original}: translated atlas has identical dimensions",
        );
        assert_eq!(original.starts_with("MP"), translated.starts_with("MP"));
        let (raw, local) = (r.mem.u32(a + 2), r.mem.u32(b + 2));
        assert_ne!(raw, 0);
        assert_ne!(local, 0);
        assert_ne!(raw, local);
        assert_eq!(r.display.signage_textures_pt[slot], [raw, local]);
        for lang in 0..=6 {
            r.engine.user_language = lang;
            assert_eq!(r.localized_signage_texture(raw), if lang == 6 { local } else { raw });
            assert_eq!(r.localized_signage_texture(other_id), other_id);
            assert_eq!(r.localized_signage_texture(0), 0);
        }
        r.display.signage_textures_pt[slot][1] = 0;
        assert_eq!(r.localized_signage_texture(raw), raw, "missing localized art falls back");
        r.display.signage_textures_pt[slot][1] = local;
        // Verify the active source material references exactly match the allowlist.
        let source = r.sdf_find_filetype(source_maps[slot], if slot == 2 { SDF_FILE_IS_DAT } else { SDF_FILE_IS_SRF });
        assert_ne!(source, NULL);
        let mut padded = [0; 8];
        padded[..original.len()].copy_from_slice(original.as_bytes());
        if slot == 2 {
            assert!(r.sdf_file(source).windows(8).any(|bytes| bytes == padded), "forest mesh reference for {original}");
        } else {
            let source = r.sdf_index_get_data(source);
            let materials = source + r.sdf_read_unsigned_int(source + SRF_TEXTURE_OFFSET) + 32;
            assert!((0..MAX_ROOM_TEXTURE as u32).any(|i| r.mem.slice(materials + 8*i, 8) == padded), "native room reference for {original}");
        }
    }
    // The atlas is reused across the second tower's rooms without rewriting source materials.
    for name in ["WIZAPP0", "WIZARC00", "WIZAST00", "WIZAVY00", "WIZBOSS0", "WIZBOSS1", "WIZLAB00", "WIZREL00", "WIZRUN00", "WIZSCR00"] {
        let source = r.file(name, SDF_FILE_IS_SRF);
        let materials = source + r.sdf_read_unsigned_int(source + SRF_TEXTURE_OFFSET) + 32;
        assert!((0..MAX_ROOM_TEXTURE as u32).any(|i| r.mem.slice(materials + i*8, 8) == b"TWSIGN\0\0"), "{name}");
    }
    gl::skip(true);
}


#[test]
fn portuguese_legacy_bow_names_use_catalog_and_keep_english_fallback() {
    let mut r = TestRoom::new();
    r.engine.language_file[6] = r.file("PTBR", SDF_FILE_IS_LAN);
    for (id, original, portuguese) in [(56u16, "BOW", "ARCO"), (60, "LONG BOW", "ARCO LONGO")] {
        for (language, expected) in [(0, original), (6, portuguese)] {
            r.set_language(language);
            r.item.global_item_index = id;
            assert!(r.item_get_type_name(id));
            let name = String::from_utf8_lossy(r.mem.cstr(NAME_STRING));
            assert!(name.contains(expected), "item {id} language {language}: {name}");
        }
    }
}


// Native scripted tutorial stays outside save data and restores the pause state.
#[test]
fn class_tutorial_manual_all_nine_and_reopen() {
    gl::skip(true);
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    let hero = r.spawn_player([0.0, 0.0], 0);
    let pt = r.file("PTBR", SDF_FILE_IS_LAN);
    r.engine.language_file[6] = pt;
    for language in [0, 6] {
        r.set_language(language);
        for class in 0..9 {
            r.mem[hero.class()] = class;
            assert_eq!(r.call("WCLASSUI.OPEN", &[hero.ptr() as i32]), 1);
            assert_eq!(r.call("WCLASSUI.OPEN", &[hero.ptr() as i32]), 0);
            let panel = windows(&r, "WCLASSUI")[0];
            r.call_as(panel.ptr(), "WCLASSUI.REFRESH", &[]);
            assert_eq!(r.call("WCLASSUI.ISOPEN", &[]), 1);
            assert_eq!(r.mem.get(panel.binding()), hero.number());
            assert_eq!(r.engine.pause_active, 1);
            let pages = if [1,2,3,4,5,7,8].contains(&class) { 2 } else { 1 };
            assert_eq!(r.call("WCLASSUI.PAGECOUNT", &[class as i32]), pages);
            if pages == 2 {
                assert_eq!(r.call_as(panel.ptr(), "WCLASSUI.CHANGEPAGE", &[panel.ptr() as i32]), 1);
                assert_eq!(r.mem.get(panel.stat(4)) >> 8, 1);
                r.call_as(panel.ptr(), "WCLASSUI.REFRESH", &[]);
                assert_eq!(r.engine.pause_active, 1);
                assert_eq!(r.call_as(panel.ptr(), "WCLASSUI.CHANGEPAGE", &[panel.ptr() as i32]), 1);
                assert_eq!(r.mem.get(panel.stat(4)) >> 8, 0);
            } else {
                assert_eq!(r.call_as(panel.ptr(), "WCLASSUI.CHANGEPAGE", &[panel.ptr() as i32]), 0);
            }
            r.call_as(panel.ptr(), "WCLASSUI.CLOSE", &[panel.ptr() as i32]);
            assert!(windows(&r, "WCLASSUI").is_empty());
            assert_eq!(r.engine.pause_active, 0);
        }
    }
    r.engine.pause_active = 1;
    r.call("WCLASSUI.OPEN", &[hero.ptr() as i32]);
    let panel = windows(&r, "WCLASSUI")[0];
    r.call_as(panel.ptr(), "WCLASSUI.REFRESH", &[]);
    r.call_as(panel.ptr(), "WCLASSUI.CLOSE", &[panel.ptr() as i32]);
    assert_eq!(r.engine.pause_active, 1, "restore earlier pause");
}

#[test]
fn class_tutorial_first_entry_waits_for_fade_and_visits_four_players_once() {
    gl::skip(true);
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    let mut heroes = Vec::new();
    for player in 0..4u32 {
        r.object.global_spawn_class = (player + 3) as u8;
        let hero = r.spawn("CPLAYER", [player as f32 * 3.0, 0.0], TEAM_GOOD, 0);
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER + player * 2, hero.number());
        heroes.push(hero);
    }
    let fade_script = r.file("WFADER", SDF_FILE_IS_RUN);
    let fader = Window::from_ptr(r.obj_spawn(WINDOW, 200.0, 150.0, 1.0, fade_script, 65535)).unwrap();
    assert_eq!(r.call("WCLASSUI.QUEUE", &[]), 1);
    assert_eq!(r.call("WCLASSUI.QUEUE", &[]), 0);
    let panel = windows(&r, "WCLASSUI")[0];
    r.call_as(panel.ptr(), "WCLASSUI.REFRESH", &[]);
    assert_eq!(r.call("WCLASSUI.ISOPEN", &[]), 0);
    assert_eq!(r.engine.pause_active, 0);
    r.mem.set(fader.stat(0), 0);
    for hero in heroes {
        r.call_as(panel.ptr(), "WCLASSUI.REFRESH", &[]);
        assert_eq!(r.call("WCLASSUI.ISOPEN", &[]), 1);
        assert_eq!(r.mem.get(panel.binding()), hero.number());
        assert_eq!(r.engine.pause_active, 1);
        r.call_as(panel.ptr(), "WCLASSUI.CLOSE", &[panel.ptr() as i32]);
    }
    assert!(windows(&r, "WCLASSUI").is_empty());
    assert_eq!(r.engine.pause_active, 0);
    r.windows_update();
    assert!(windows(&r, "WCLASSUI").is_empty(), "no reappearance");
}


#[test]
#[ignore = "native offscreen tutorial preview in the isolated QA profile"]
fn class_tutorial_native_preview() {
    use crate::graphics::camera::Camera;
    let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = project.join("target/class-tutorial-final-preview");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("input.txt");
    let frames = out.join("frames.txt");
    std::fs::write(&input, "seed 22\n999 end\n").unwrap();
    let mut r = TestRoom::new();
    r.call("MAPGEN.SETUP", &[]);
    r.call("MAPGEN.SETCURRENTROOM", &[0]);
    let hero = r.spawn_player([0.0, 0.0], 5);
    let status = r.open_status(hero);
    crate::playtest::start(input.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active(), "offscreen renderer only");
    assert!(r.display_setup((1280,720), false));
    assert!(!r.platform.uses_gpu_renderer());
    r.display_load_all_textures();
    let srf = r.map_get(0, MAP_ROOM_SRF).unwrap() as Ptr;
    r.call("MAPGEN.TEXTURESET", &[srf as i32, 0, 0]);
    let width = r.system_get(crate::script::system::SYS_SCREENPARAMS,0,2) as f32;
    r.mem.set(status.x(), width*0.5);
    crate::playtest::stop_recording_for_benchmark();
    let pt = r.file("PTBR", SDF_FILE_IS_LAN);
    r.engine.language_file[6] = pt;
    r.set_language(6);
    r.engine.play_game_active = true;
    r.input.mouse_is_elsewhere = true;
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    for i in 0..32 {
        let wave = r.file(&format!("MPWAWA{i:02}"), SDF_FILE_IS_RGB);
        let shimmer = r.file(&format!("MPSHIM{i:02}"), SDF_FILE_IS_RGB);
        r.water.texture_water[i] = r.mem.u32(wave+2);
        r.water.texture_shimmer[i] = r.mem.u32(shimmer+2);
    }
    let picture = |r: &mut TestRoom, name: &str| {
        gl::skip(false);
        r.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[40,40,40]);
        display_zbuffer_write_on();
        r.display_clear_buffers();
        r.character_bone_frame_all();
        let [x,y] = r.place(hero);
        let z = r.mem.get(hero.z());
        r.display.drawing_world = true;
        let cam = Camera {turn:[27500,4500], turn_add:[0;2], distance:35., wanted_distance:35., target:[x,y,z+2.]};
        r.display_look_from(&cam);
        display_texture_off(); display_blend_off(); display_shade_off(); display_zbuffer_on(); display_cull_on();
        r.draw_world();
        r.display.drawing_world = false;
        r.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off(); display_texture_on(); display_blend_trans(); display_cull_on();
        r.windows_update();
        crate::playtest::drawing::save_picture(out.join(format!("{name}.bmp")).to_str().unwrap()).unwrap();
        gl::skip(true);
    };
    for (class, name) in [(0,"Soldier"),(1,"Wizard"),(2,"Priest"),(3,"Gnome"),(4,"Elf"),(5,"Mystic"),(6,"Dwarf"),(7,"Hubbin"),(8,"Druid")] {
        r.mem[hero.class()] = class;
        assert_eq!(r.call("WCLASSUI.OPEN",&[hero.ptr() as i32]),1);
        r.windows_update();
        picture(&mut r,name);
        let panel = windows(&r,"WCLASSUI")[0];
        assert_eq!(r.call("WCLASSUI.ISOPEN",&[]),1);
        assert!(r.widget_area_for_test(0,panel.ptr(),10).is_some(), "native continue button");
        if [1,2,3,4,5,8].contains(&class) {
            assert!(r.widget_area_for_test(0,panel.ptr(),11).is_some(),"native skip/continue");
            assert_eq!(r.call_as(panel.ptr(),"WCLASSUI.CHANGEPAGE",&[panel.ptr() as i32]),1);
            picture(&mut r,&format!("{name}-details"));
        }
        r.call_as(panel.ptr(),"WCLASSUI.CLOSE",&[panel.ptr() as i32]);
    }
    r.mem[hero.class()] = 5;
    r.call_as(status.ptr(),"WSTATUS.OPENPANELS",&[status.ptr() as i32,hero.ptr() as i32]);
    picture(&mut r,"Inventory");
    let [left,top,right,bottom] = r.widget_area_for_test(0,status.ptr(),199).expect("native tutorial shortcut");
    r.input.mouse_is_elsewhere = false;
    r.input.mouse_x = (left+right)*0.5;
    r.input.mouse_y = (top+bottom)*0.5;
    r.windows_update();
    r.input_update();
    r.windows_update();
    r.input_update();
    assert_eq!(r.input.mouse_last_item,199);
    r.input.mouse_pressed[BUTTON0] = true;
    r.input.mouse_down[BUTTON0] = 1;
    r.windows_update();
    r.input_update();
    r.input.mouse_down[BUTTON0] = 0;
    r.input.mouse_pressed[BUTTON0] = false;
    r.windows_update();
    assert_eq!(windows(&r,"WCLASSUI").len(),1,"real inventory mouse button opens tutorial");
    gl::skip(true);
}


#[test]
#[ignore = "real native wheel screenshots for the tutorial art, isolated profile"]
fn class_tutorial_wheel_capture() {
    use crate::graphics::camera::Camera;
    let rdir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = rdir.join("target/class-tutorial-wheels");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("input.txt");
    let frames = out.join("frames.txt");
    std::fs::write(&input, "seed 22\n999 end\n").unwrap();
    let mut r = TestRoom::new();
    r.call("MAPGEN.SETUP", &[]);
    r.call("MAPGEN.SETCURRENTROOM", &[0]);
    crate::playtest::start(input.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active());
    assert!(r.display_setup((1440,900),false));
    assert!(!r.platform.uses_gpu_renderer());
    r.display_load_all_textures();
    let srf = r.map_get(0,MAP_ROOM_SRF).unwrap() as Ptr;
    r.call("MAPGEN.TEXTURESET", &[srf as i32,0,0]);
    crate::playtest::stop_recording_for_benchmark();
    let pt = r.file("PTBR",SDF_FILE_IS_LAN);
    r.engine.language_file[6] = pt;
    r.engine.play_game_active = true;
    r.input.mouse_is_elsewhere = true;
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    for i in 0..32 {
        let wave=r.file(&format!("MPWAWA{i:02}"),SDF_FILE_IS_RGB);
        let shimmer=r.file(&format!("MPSHIM{i:02}"),SDF_FILE_IS_RGB);
        r.water.texture_water[i]=r.mem.u32(wave+2);
        r.water.texture_shimmer[i]=r.mem.u32(shimmer+2);
    }
    let mut manifest = String::new();
    for (class, name, count, selection) in [
        (1,"WIZ",5,1),(2,"PRI",6,2),(3,"GNO",16,1),(5,"MYS",5,1),(8,"DRU",5,1)
    ] {
        r.obj_setup();
        let hero=r.spawn_player([0.,0.],class);
        let idx=hero.number() as i32;
        r.input.player_device_type[0]=PLAYER_DEVICE_JOYSTICK_1;
        r.input.player_device_controls_active[0]=1;
        r.mem[hero.strength()]=50;
        r.mem[hero.dexterity()]=50;
        r.mem[hero.intelligence()]=50;
        r.mem[hero.level()]=8;
        r.mem[hero.mana()]=20;
        r.mem[hero.mana_max()]=20;
        if class==3 {r.equip(hero,3,7);}
        let status=r.open_status(hero);
        let width=r.system_get(crate::script::system::SYS_SCREENPARAMS,0,2) as f32;
        r.mem.set(status.x(),width*0.5);
        r.wheel_set(idx,0,count);
        r.wheel_set(idx,1,selection);
        assert_eq!(r.wheel_get(idx,0),count);
        for (language,code) in [(0,"EN"),(6,"PT")] {
            r.set_language(language);
            let x=r.wheel_get(idx,2) as f32/1000.0;
            let y=r.wheel_get(idx,3) as f32/1000.0;
            let scale=6.0+r.wheel_get(idx,4) as f32/600.0;
            manifest.push_str(&format!("{name}{code},{x},{y},{scale}\n"));
            gl::skip(false);
            r.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[40,40,40]);
            display_zbuffer_write_on();
            r.display_clear_buffers();
            r.character_bone_frame_all();
            let z=r.mem.get(hero.z());
            let cam=Camera{turn:[27500,4500],turn_add:[0;2],distance:35.,wanted_distance:35.,target:[0.,0.,z+2.]};
            r.display.drawing_world=true;
            r.display_look_from(&cam);
            display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
            r.draw_world();
            r.display.drawing_world=false;
            r.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();display_texture_on();display_blend_trans();display_cull_on();
            r.windows_update();
            crate::playtest::drawing::save_picture(out.join(format!("{name}{code}.bmp")).to_str().unwrap()).unwrap();
            gl::skip(true);
        }
        r.wheel_close(0);
    }
    std::fs::write(out.join("wheel-centers.csv"),manifest).unwrap();
}

#[test]
fn optional_mouse_keyboard_profile_restores_marker_without_replacing_original_keys() {
    let mut room = TestRoom::new();
    let config = room.file("CONFIG", SDF_FILE_IS_DAT);
    let offset = config + 256;
    room.mem[offset + 23] = PLAYER_DEVICE_KEYBOARD;
    room.mem[offset] = 0;
    room.mem[offset + 1] = 65;
    room.mem[offset + 29] = 165;
    room.call("WSTART.SETUPCONTROLS", &[0]);
    assert_eq!(room.player_device(0, PLAYER_DEVICE_MOUSE_PROFILE), Some(1));
    assert_eq!(room.player_device(0, PLAYER_DEVICE_BUTTON_LEFT), Some(65));
    assert!(room.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 0));
    assert_eq!(room.input.effective_bindings(0)[0], 65);
    room.mem[offset + 29] = 0;
    room.call("WSTART.SETUPCONTROLS", &[0]);
    assert_eq!(room.player_device(0, PLAYER_DEVICE_MOUSE_PROFILE), Some(0));
    assert_eq!(room.input.effective_bindings(0)[0], 65);
}

#[test]
fn optional_mouse_keyboard_profile_native_menu_preview_and_save() {
    let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = project.join("target/mouse-profile-native");
    std::fs::create_dir_all(&out).unwrap();
    let mut room = TestRoom::new();
    let input = out.join("input.txt");
    let frames = out.join("frames.txt");
    std::fs::write(&input, "seed 11\n999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(room.display_setup((1280, 720), false));
    assert!(!room.platform.uses_gpu_renderer());
    room.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    let config = spawn_startup(&mut room, 1, false, false);
    room.mem[config + 67] = 6;
    room.set_language(6);
    room.input.mouse_is_elsewhere = true;
    menu_frame(&mut room);
    menu_frame(&mut room);
    let menu = windows(&room, "WMAIN")[0];
    startup_key(&mut room, SCANCODE_RETURN);
    for _ in 0..4 { startup_key(&mut room, SCANCODE_DOWN); }
    assert_eq!(room.focused_item_for_test(MAX_LOCAL_PLAYER as usize, menu.ptr()), Some(4));
    startup_key(&mut room, SCANCODE_RETURN);
    for _ in 0..8 { menu_frame(&mut room); }
    assert_eq!(windows(&room, "WCONTROL").len(), 4);
    let before = room.mem.slice(config + 256, 18).to_vec();
    assert!(room.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 1));
    menu_frame(&mut room);
    assert_eq!(room.mem[config + 256 + 29], 165, "native control window writes profile marker");
    assert_eq!(room.mem.slice(config + 256, 18), before.as_slice());
    gl::skip(false);
    display_zbuffer_write_on();
    room.display_clear_buffers();
    room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
    display_zbuffer_off();
    display_texture_on();
    display_blend_trans();
    display_cull_on();
    if room.menu.has_backdrop { room.backdrop_draw(); }
    room.hints_draw();
    room.windows_update();
    gl::show::<()>(|_,_| Ok(())).unwrap();
    crate::playtest::drawing::save_picture(out.join("profile-ptbr.bmp").to_str().unwrap()).unwrap();
    assert!(room.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 0));
    menu_frame(&mut room);
    assert_eq!(room.mem[config + 256 + 29], 0);
    assert_eq!(room.mem.slice(config + 256, 18), before.as_slice());
}

#[test]
fn startup_native_coop_menu_route_and_controls(){
    const EVERYONE:usize=MAX_LOCAL_PLAYER as usize;
    let mut r=TestRoom::new();
    spawn_startup(&mut r,1,false,false);
    r.input.mouse_is_elsewhere=true;
    menu_frame(&mut r);menu_frame(&mut r);
    let main=windows(&r,"WMAIN")[0];
    startup_key(&mut r,SCANCODE_RETURN);
    startup_key(&mut r,SCANCODE_DOWN);startup_key(&mut r,SCANCODE_DOWN);
    assert_eq!(r.focused_item_for_test(EVERYONE,main.ptr()),Some(2));
    startup_key(&mut r,SCANCODE_RETURN);
    for _ in 0..8{menu_frame(&mut r);}
    assert!(windows(&r,"WMAIN").is_empty());
    let coop=windows(&r,"WCOOP")[0];
    let areas:Vec<_>=(0..6).map(|id|r.widget_area_for_test(EVERYONE,coop.ptr(),id).expect("native private co-op button")).collect();
    for rect in &areas{
        assert!(rect[0]>=-0.2&&rect[1]>=-0.2&&rect[2]<=r.display.virtual_x+0.2&&rect[3]<=r.display.virtual_y+0.2,"co-op menu target outside viewport: {rect:?}");
    }
    for i in 0..areas.len(){for j in i+1..areas.len(){
        let a=areas[i];let b=areas[j];let dx=a[2].min(b[2])-a[0].max(b[0]);let dy=a[3].min(b[3])-a[1].max(b[1]);
        assert!(dx<=0.2||dy<=0.2,"co-op targets overlap: {a:?} {b:?}");
    }}
    assert_eq!(r.network_coop_menu_get(100),0);
    // No clipboard click and no network activation in this navigation test.
    startup_key(&mut r,SCANCODE_ESCAPE);
    for _ in 0..8{menu_frame(&mut r);}
    assert!(windows(&r,"WCOOP").is_empty());
    assert_eq!(windows(&r,"WMAIN").len(),1);
    let mut languages=0;
    for lang in 0..LANGUAGE_MAX{
        if r.engine.language_file[lang as usize]==NULL{continue;}
        r.set_language(lang);languages+=1;
        for row in 0..6{
            let ptr=r.call("WCOOP.HUDLABEL",&[row])as Ptr;
            assert_ne!(ptr,BAD_STRING);assert!(!r.mem.cstr(ptr).is_empty(),"HUD label {row} language {lang}");
        }
    }
    assert!(languages>=7);println!("Online menu reachable; six nonoverlapping controls; Back safe; HUD labels in {languages} languages");
}