// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Native desert equipment, creatures, spell casts and sound assets.
use super::test_room::TestRoom;
use crate::prelude::*;
use crate::script::system::{SYS_ITEMREGISTRYICON, SYS_ITEMREGISTRYPRICE, SYS_ITEMREGISTRYSCRIPT};

#[test]
fn registry_art_and_actors_link() {
    crate::base::logfile::open_logfile();
    let mut room = TestRoom::new();
    let ids = [1664, 1668, 1672, 1680, 1688, 1696, 1704, 1712, 1720, 1728, 1736, 355, 356, 357];
    for (i, id) in ids.into_iter().enumerate() {
        let script = room.item_registry_get(SYS_ITEMREGISTRYSCRIPT, id);
        assert_ne!(script, 0, "{id}: no script");
        assert_eq!(
            room.item_registry_get(SYS_ITEMREGISTRYICON, id),
            room.file(&format!("=DV{i:02}"), SDF_FILE_IS_RGB) as i32
        );
        assert!(room.item_registry_get(SYS_ITEMREGISTRYPRICE, id) > 0);
        assert_eq!(room.call("DLOOT.REGIONITEM", &[i as i32]), id);
    }
    for n in ["CDSMOB", "CDWEAVE", "CDTOMB", "CDSCHEST", "CDSURN", "CDSCLAY", "CDSCRAT", "PDSTRAP", "PDVSPELL"] {
        room.file(n, SDF_FILE_IS_RUN);
    }
    for n in ["DESAMB", "DESOASIS", "DESMIRAG", "DESTOMB"] {
        let ptr = room.file(n, SDF_FILE_IS_RAW);
        assert_eq!(room.mem.u32(ptr), 1_984_500);
        room.file(n, SDF_FILE_IS_MUS as u8);
    }
    crate::base::logfile::close_logfile();
}

#[test]
fn creatures_acquire_nearby_only_and_preserve_approved_models() {
    let mut room = TestRoom::new();
    let player = room.spawn_player([0.0, 40.0], 0);
    let models = ["DSCORP", "DSCARAB", "DNAJA", "DFENNEC", "DVULTUR", "DANTLION", "DMUMMY", "DSPIRIT"];
    let mut creatures = vec![];
    for (kind, model) in models.into_iter().enumerate() {
        let ch = room.spawn("CDSMOB", [0.0, 0.0], TEAM_MONSTER, (kind as u8) * 32);
        assert_eq!(room.model_slot_get_ptr(ch.base_model().ptr()), room.file(model, SDF_FILE_IS_RDY), "{model}");
        room.think(ch);
        assert_ne!(room.mem.get(ch.target()), player.number(), "{model} acquired distant player");
        assert_eq!(room.mem[ch.hits()], [13, 16, 12, 11, 14, 16, 19, 15][kind]);
        room.mem.set(ch.ai_timer(), 0);
        creatures.push(ch);
    }
    room.mem.set(player.y(), 5.0);
    for ch in creatures {
        room.think(ch);
        assert_eq!(room.mem.get(ch.target()), player.number(), "creature {}", ch.number());
    }
}

#[test]
fn bosses_spawn_with_approved_scale_and_hp() {
    let mut room = TestRoom::new();
    room.spawn_player([0.0, 10.0], 0);
    for (name, model, hp) in [("CDWEAVE", "DWEAVER", 52), ("CDTOMB", "DTOMB", 60)] {
        let boss = room.spawn(name, [0.0, 0.0], TEAM_MONSTER, 0);
        assert_eq!(room.mem[boss.hits()], hp);
        assert_eq!(room.model_slot_get_ptr(boss.base_model().ptr()), room.file(model, SDF_FILE_IS_RDY), "{model}");
        assert_eq!(room.mem.get(boss.third_event_timer()), 78);
    }
}

#[test]
fn regional_nonwizard_spell_cost_once_and_no_held_model() {
    let mut room = TestRoom::new();
    // Soldier remains an eligible non-Wizard physical orb user. Mystic now
    // has only runic weapon arts and the three special enchantment orbs.
    let mage = room.spawn_player([0.0, 0.0], 0);
    room.mem[mage.intelligence()] = 50;
    room.mem[mage.mana_max()] = 40;
    room.mem[mage.mana()] = 40;
    assert_eq!(room.call_for(mage,"CLASSES.CANUSE",&[mage.ptr() as i32,356]),1);
    room.equip(mage, 0, 356);
    assert_eq!(room.model_slot_get_ptr(mage.left_model().ptr()), NULL);
    room.press(mage, 0);
    assert_eq!(room.mem[mage.mana()], 38);
    room.press(mage, 0);
    assert_eq!(room.mem[mage.mana()], 38);
    room.run(20);
    assert!(room.mem.get(mage.invincible_timer()) > 0);

    room.obj_setup();
    let mystic=room.spawn_player([0.0,0.0],5);
    room.mem[mystic.intelligence()]=50;
    room.mem[mystic.mana_max()]=40;
    room.mem[mystic.mana()]=40;
    assert_eq!(room.call_for(mystic,"CLASSES.CANUSE",&[mystic.ptr() as i32,356]),0);
    // A previously equipped legacy orb must also be refused on actual input,
    // not only in the inventory equip check.
    room.equip(mystic,0,356);
    room.press(mystic,0);
    room.release(mystic,0);
    room.run(20);
    assert_eq!(room.mem[mystic.mana()],40);
    assert!(room.particles("PDVSPELL").is_empty());
    assert_eq!(room.mem.get(mystic.invincible_timer()),0);
}

#[test]
fn all_desert_audio_is_decoded_and_not_clipped() {
    let room = TestRoom::new();
    let names = [
        "DESAMB", "DESMIRAG", "DESOASIS", "DESTOMB", "DS0CLAW", "DS0DEAD", "DS0HURT", "DS0STING", "DS0WALK",
        "DS1CHARG", "DS1DEAD", "DS1HURT", "DS1SHELL", "DS1WALK", "DS2BITE", "DS2DEAD", "DS2HISS", "DS2HURT", "DS2SPIT",
        "DS2WALK", "DS3BITE", "DS3DEAD", "DS3GROWL", "DS3HURT", "DS3WALK", "DS4DEAD", "DS4DIVE", "DS4FLY", "DS4HURT",
        "DS4PECK", "DS4WALK", "DS5AMB", "DS5DEAD", "DS5EMERG", "DS5HURT", "DS5SNAP", "DS6ATK", "DS6DEAD", "DS6HURT",
        "DS6MOAN", "DS6WALK", "DS7BLAST", "DS7DEAD", "DS7HURT", "DS7MAT", "DS7WIND", "DSCHOPEN", "DSCHUNLK", "DSCLBRK",
        "DSCRBRK", "DSGCLOSE", "DSGERUPT", "DSGOPEN", "DSGWARN", "DSQLOOP", "DSQSTART", "DSRIMPT", "DSRWARN",
        "DSTSOPEN", "DSTSUNLK", "DSURBRK", "DTAWAKE", "DTCHARGE", "DTDEATH", "DTGRASP", "DTHURT", "DTRELICS", "DTSLAM",
        "DWAWAKE", "DWBURST", "DWDEATH", "DWHURT", "DWMIRAGE", "DWSWEEP", "DWVORTEX",
    ];
    assert_eq!(names.len(), 75);
    for name in names {
        let ptr = room.file(name, SDF_FILE_IS_RAW);
        let count = room.mem.u32(ptr);
        assert!(count > 1000, "{name} has {count} samples");
        let samples = room.mem.slice(ptr + 4, count * 2);
        let peak = samples.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b).unsigned_abs()).max().unwrap();
        assert!(peak > 0 && peak < 32767, "{name} peak {peak}");
        println!("{name}: {count} samples peak {peak}");
    }
    let source = include_str!("../../datadir/CDSMOB.SRC");
    assert!(!source.contains("DS4FLY.RAW"));
}

// Observe actual generated campaign population and native spawn stats, not authored estimates.
#[test]
#[ignore = "balance population audit across the four neighboring regions"]
fn desert_campaign_balance_population_audit() {
    use std::io::Write;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/desert-balance");
    std::fs::create_dir_all(&dir).unwrap();
    let mut table = std::fs::File::create(dir.join("population.csv")).unwrap();
    writeln!(table, "players,area,level,room,flags,script,subtype,hp,xp,money,keys,str,dex,int,edge,bash,acid,fire,ice,volt,wound,loot").unwrap();
    for count in [1usize, 2, 4] {
        let mut room = TestRoom::new();
        room.input.player_device_type = std::array::from_fn(|i| if i < count { i as u8 + 1 } else { 0 });
        room.call("MAPGEN.SETUP", &[]);
        let map: Vec<_> = (0..room.map.num_map_room as i32)
            .filter_map(|n| {
                let area = room.call("MAPGEN.GETROOMAREA", &[n]);
                if ![3, 4, 11, 12].contains(&area) {
                    return None;
                }
                let ptr = room.map_get(n, MAP_ROOM_SRF).unwrap() as u32;
                let file = room.sdf_find_index_by_data(ptr);
                room.sdf_get_filename(file, FILE_NAME);
                let name = room.mem.str(FILE_NAME).to_owned();
                let flags = room.map_get(n, MAP_ROOM_FLAGS).unwrap();
                Some((n, area, name, flags))
            })
            .collect();
        for (n, area, name, flags) in map {
            room.obj_setup();
            let players: Vec<_> = (0..count).map(|p| room.spawn_player([p as f32 * 3., 0.], p as u8)).collect();
            for (p, ch) in players.iter().enumerate() {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, ch.number());
                room.input.player_device_type[p] = p as u8 + 1;
            }
            assert_ne!(room.call("CDOOR.CHANGEROOM", &[n, 1]), 0, "enter {name}");
            assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(n));
            let level = room.call("MAPGEN.GETROOMLEVEL", &[n]);
            let enemies: Vec<_> = (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .filter(|&ch| room.is_alive(ch) && room.mem[ch.team()] == TEAM_MONSTER)
                .collect();
            if enemies.is_empty() {
                writeln!(table, "{count},{area},{level},{name},{flags},NONE,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0").unwrap();
            }
            for ch in enemies {
                let script =
                    String::from_utf8_lossy(room.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8));
                let script = script.trim_matches('\0');
                let fields = [
                    room.mem[ch.equip_colors(0)] as u16,
                    room.mem[ch.hits_max()] as u16,
                    room.mem.get(ch.experience_given()),
                    room.mem.get(ch.money()),
                    room.mem[ch.keys()] as u16,
                    room.mem[ch.strength()] as u16,
                    room.mem[ch.dexterity()] as u16,
                    room.mem[ch.intelligence()] as u16,
                    room.mem[ch.defense(0)] as u16,
                    room.mem[ch.defense(1)] as u16,
                    room.mem[ch.defense(2)] as u16,
                    room.mem[ch.defense(3)] as u16,
                    room.mem[ch.defense(4)] as u16,
                    room.mem[ch.defense(5)] as u16,
                    room.mem[ch.defense(6)] as u16,
                    room.mem.item(ch.item(0)),
                ];
                write!(table, "{count},{area},{level},{name},{flags},{script}").unwrap();
                for f in fields {
                    write!(table, ",{f}").unwrap();
                }
                writeln!(table).unwrap();
            }
        }
    }
}

// Spend at most the twenty-five stat points of a level-six entrant. Use real native
// attacks against the balanced Scorpion, without artificially inflating target HP.
#[test]
fn nine_classes_can_fight_the_desert_at_plausible_level_six() {
    let distributions = [
        [10u8, 10, 0, 5, 0], // Soldier
        [0, 0, 15, 5, 5],    // Wizard
        [10, 0, 5, 5, 5],    // Healer
        [0, 2, 15, 8, 0],    // Gnome
        [0, 15, 2, 8, 0],    // Elf
        [0, 10, 10, 5, 0],   // Mystic
        [17, 0, 0, 8, 0],    // Dwarf
        [2, 15, 0, 8, 0],    // Hubbin
        [17, 0, 0, 8, 0],    // Druid
    ];
    let mut missed = Vec::new();
    for (class, points) in distributions.into_iter().enumerate() {
        assert_eq!(points.iter().sum::<u8>(), 25);
        let mut room = TestRoom::new();
        let hero = room.spawn_player([0., 0.], class as u8);
        room.mem[hero.level()] = 6;
        for (field, amount) in
            [hero.strength(), hero.dexterity(), hero.intelligence(), hero.hits_max()].into_iter().zip(points)
        {
            room.mem[field] += amount;
        }
        // Mana costs stat points in the real game; keep this conservative.
        if points[4] != 0 {
            room.mem[hero.mana_max()] += points[4] / 2;
        }
        room.mem[hero.hits()] = room.mem[hero.hits_max()];
        room.mem[hero.mana()] = room.mem[hero.mana_max()];
        room.mem.set(hero.spin(), 0);
        room.input.player_device_controls_active[0] = 1;
        let (item, button, distance) = match class {
            // Normal melee is calibrated just outside the real body overlap
            // (0.85 hero + 1.20 scorpion), still within the native blade
            // ranges. Starting interpenetrated now correctly causes contact
            // damage and stun before the test's first input.
            0 => (1688, 1, 2.30),
            1 => (355, 0, 4.0),
            2 => (1704, 1, 2.30),
            3 => (8, 1, 5.0),
            4 => (1720, 0, 5.0),
            5 => (1688, 1, 2.30),
            6 => (1728, 1, 6.0),
            7 => (1680, 1, 2.30),
            _ => (0, 0, 3.0), // Bear's authored 5.6ft swipe; approach/impact are native.
        };
        if class == 1 {
            room.equip(hero, 0, 368);
            room.equip(hero, 1, 363);
            let n = hero.number() as i32;
            assert!(room.arcane_set(n, 2, item));
            assert!(room.arcane_set(n, 15, item));
        } else if class == 8 {
            room.push(3);
            room.play(16);
            assert_eq!(room.wheel_get(hero.number() as i32, 0), 5);
            room.wheel_set(hero.number() as i32, 1, 3);
            room.let_go(3);
            room.play(16);
            assert_eq!(room.mem[hero.chosen()], 3);
        } else {
            assert_ne!(room.call_for(hero, "CLASSES.CANUSE", &[hero.ptr() as i32, item]), 0, "class {class}");
            assert_ne!(room.call_for(hero, "WBAG.ISSTRONGENOUGH", &[hero.ptr() as i32, item]), 0, "class {class}");
            room.equip(hero, button, item as u16);
        }
        room.mem.set(hero.spin(), 0);
        if class == 4 {
            room.mem.set_item(hero.item(0), 10);
        }
        let foe = room.spawn("CDSMOB", [distance, 0.], TEAM_MONSTER, 0);
        room.mem.set(foe.ai_timer(), 60000);
        room.mem.set(foe.invincible_timer(), 0);
        let hp = room.mem[foe.hits()];
        let hero_hp=room.mem[hero.hits()];
        let [hx,hy]=room.place(hero);
        let [fx,fy]=room.place(foe);
        let initial_range=(fx-hx).hypot(fy-hy);
        let body=room.mem.get(hero.box_size())+room.mem.get(foe.box_size());
        assert!(initial_range>body+0.10,"class {class}: fixture must start outside actual body collision, range {initial_range:.2}, hull sum {body:.2}");
        room.run(5);
        assert_eq!(room.mem[hero.hits()],hero_hp,"class {class}: must not be hurt before first native attack input");
        assert_eq!(room.mem[foe.hits()],hp,"class {class}: no pre-input damage");
        let before_action=room.mem[hero.action()];
        assert!(matches!(before_action,ACTION_STAND|ACTION_WALK),"class {class}: pre-input action {before_action}");
        room.hold_button(hero, button);
        room.run(3);
        let started=room.mem[hero.action()];
        room.let_go_of(hero, button);
        let mut first_hit=if room.mem[foe.hits()]<hp {Some(0)} else {None};
        let mut first_hurt=if room.mem[hero.hits()]<hero_hp {Some(0)} else {None};
        for tick in 1..=130 {
            room.run(1);
            if first_hit.is_none() && room.mem[foe.hits()]<hp {first_hit=Some(tick);}
            if first_hurt.is_none() && room.mem[hero.hits()]<hero_hp {first_hurt=Some(tick);}
        }
        println!("class {class}: native attack {before_action}->{started}, start range {initial_range:.2}, hull sum {body:.2}, first target hit={first_hit:?}, first hero hurt={first_hurt:?}, end hero {:?} foe {:?}",room.place(hero),room.place(foe));
        let remaining = room.mem[foe.hits()];
        println!(
            "class {class} STR/DEX/INT {}/{}/{} hp {} mana {} damage {}",
            room.mem[hero.strength()],
            room.mem[hero.dexterity()],
            room.mem[hero.intelligence()],
            room.mem[hero.hits()],
            room.mem[hero.mana()],
            hp.saturating_sub(remaining)
        );
        if remaining >= hp && room.is_alive(foe) {
            missed.push(class);
        }
        assert!(room.mem[hero.hits()] > 0, "class {class} survives");
    }
    assert!(missed.is_empty(), "classes missed: {missed:?}");
}

#[test]
fn six_living_desert_species_can_be_tamed_not_mummies_or_spirits() {
    for kind in 0..8u8 {
        let mut room = TestRoom::new();
        let elf = room.spawn_player([0., 0.], 4);
        room.mem[elf.level()] = 6;
        room.mem[elf.dexterity()] = 30;
        let animal = room.spawn("CDSMOB", [0., 3.], TEAM_MONSTER, kind * 32);
        // A flying Vulture and hidden Antlion cannot be tamed until exposed.
        if kind == 4 {
            room.mem.set(animal.z(), 0.);
            room.mem.set(animal.floor_z(), 0.);
            room.mem.set(animal.flags(), CHAR_GRAVITY_ON | CHAR_FINISH_ACTION);
            room.mem[animal.ai_state()] = 1;
            room.mem.set(animal.reload_right_timer(), 120);
        }
        if kind == 5 {
            room.mem[animal.alpha()] = 255;
            room.mem.set(animal.flags(), CHAR_GRAVITY_ON | CHAR_FINISH_ACTION);
            room.mem[animal.ai_state()] = 1;
        }
        assert_eq!(room.can_tame(elf.number() as i32, animal.number() as i32), kind < 6, "species {kind}");
        if kind < 6 {
            room.tame_set(elf.number() as i32, 1, animal.number() as i32);
            room.run(40);
            assert_eq!(room.tame_get(elf.number() as i32, 2), animal.number() as i32, "species {kind}");
            assert_eq!(room.mem[animal.team()], TEAM_GOOD);
            // Move its owner away and confirm the tame animal really follows, rather than wandering.
            let before = room.place(animal);
            room.mem.set(elf.y(), 10.);
            room.mem.set(animal.ai_timer(), 0);
            room.think(animal);
            room.run(45);
            assert!(room.place(animal)[1] > before[1] + 0.2, "species {kind} follows owner");
        }
    }
}

#[test]
fn test_game_can_collect_real_coin_drops_at_flat_and_uneven_floor() {
    for (name, drop_at, count) in [
        ("ARENA000", [0.0f32, 0.0f32], 1usize),
        ("DESERT15", [20.0, -20.0], 2usize),
        ("DESERT15", [16.0, 20.0], 4usize),
    ] {
        let mut room = TestRoom::new();
        let file = room.file(name, SDF_FILE_IS_SRF);
        let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
        room.map_enter_room(file, walls, -1);
        room.obj_setup();
        let floor = |room: &TestRoom, [x, y]: [f32; 2]| room.room_heightmap_height(room.common.roombuffer, x, y);
        let z = floor(&room, drop_at);
        assert!(z.abs() < 30.0, "real walkable floor: {name} {drop_at:?}: {z}");
        let heroes: Vec<_> = (0..count)
            .map(|i| {
                let pos = [drop_at[0], drop_at[1] + 12.0 + i as f32 * 2.0];
                let hero = if i == 0 { room.spawn_player(pos, 0) } else { room.spawn("CPLAYER", pos, TEAM_GOOD, 0) };
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, hero.number());
                let ground = floor(&room, pos);
                room.mem.set(hero.z(), ground);
                room.mem.set(hero.ai_timer(), 0);
                room.mem.set(hero.invincible_timer(), 0);
                room.call("WTEST.EQUIP", &[hero.ptr() as i32]);
                assert_eq!(room.mem.get(hero.money()), 500);
                hero
            })
            .collect();
        room.call_with_floats("PCOIN.EFFECT", &[1], &[drop_at[0], drop_at[1], z]);
        for _ in 0..6 {
            room.run(100);
            if room.particles("PCOIN").iter().all(|coin| room.mem.get(coin.flags()) & PART_CHAR_COLLISION_ON != 0) {
                break;
            }
        }
        let coins = room.particles("PCOIN");
        assert_eq!(coins.len(), 1, "one coin must still be available after falling");
        let coin = coins[0];
        let flags = room.mem.get(coin.flags());
        println!(
            "{name}: coin flags {flags}, velocity {:?}",
            [coin.velocity_x(), coin.velocity_y(), coin.velocity_z()].map(|f| room.mem.get(f))
        );
        assert_ne!(flags & PART_CHAR_COLLISION_ON, 0, "coin settled normally");
        let pos = [room.mem.get(coin.x()), room.mem.get(coin.y())];
        let ground = floor(&room, pos);
        let coin_z = room.mem.get(coin.z());
        println!("{name}: coin at {pos:?}, z={coin_z}, floor={ground}");
        for hero in &heroes {
            room.mem.set(hero.money(), 1000);
            room.mem.set(hero.x(), pos[0]);
            room.mem.set(hero.y(), pos[1]);
            room.mem.set(hero.z(), ground);
        }
        room.run(12);
        assert_eq!(room.particles("PCOIN").len(), 1, "full wallets do not consume coins");
        for hero in &heroes {
            room.mem.set(hero.money(), 500);
            room.mem.set(hero.x(), pos[0]);
            room.mem.set(hero.y(), pos[1]);
            room.mem.set(hero.z(), ground);
        }
        room.run(12);
        assert_eq!(room.particles("PCOIN").len(), 0, "coin is collectable on actual terrain below cap");
        let total: u16 = heroes.iter().map(|hero| room.mem.get(hero.money())).sum();
        assert_eq!(total, 500 * count as u16 + 1, "one coin credits the party exactly once");
        room.run(12);
        assert_eq!(heroes.iter().map(|hero| room.mem.get(hero.money())).sum::<u16>(), total);
    }
}
// Native collision probes sample around the player's feet, so the player's
// ground height can be above a smaller coin that is touching the same step.
#[test]
fn settled_coin_is_reachable_at_a_climbable_step_but_not_across_a_wall() {
    for (height, expected_coins) in [(1.0, 0usize), (3.0, 1)] {
        let mut room = TestRoom::new();
        room.set_floor(0.0, |_, _| true);
        room.set_floor(height, |x, _| x >= 0.0);
        let hero = room.spawn_player([5.0, 0.0], 0);
        room.mem.set(hero.z(), height);
        room.mem.set(hero.money(), 500);
        let script = room.file("PCOIN", SDF_FILE_IS_RUN);
        room.obj_spawn(PARTICLE, -0.5, 0.0, 1.0, script, MAX_PARTICLE);
        let coin = room.particles("PCOIN")[0];
        room.mem[coin.number_shown()] = 1;
        room.mem.set(coin.width(), 0.75);
        room.run(180);
        assert_ne!(room.mem.get(coin.flags()) & PART_CHAR_COLLISION_ON, 0);
        assert_eq!(room.particles("PCOIN").len(), 1);
        room.mem.set_floats(hero.ptr(), &[0.3, 0.0, height]);
        room.mem.set(hero.invincible_timer(), 0);
        room.mem.set(hero.ai_timer(), 0);
        room.run(24);
        let floor = room.mem.get(hero.floor_z());
        println!("step {height}, hero z {}, floor {floor}, coin z {}", room.mem.get(hero.z()), room.mem.get(coin.z()));
        assert_eq!(room.particles("PCOIN").len(), expected_coins);
        assert_eq!(room.mem.get(hero.money()), 501 - expected_coins as u16);
    }
}

#[test]
fn ordinary_desert_fauna_patrol_and_antlion_keeps_ambush() {
    let mut room = TestRoom::new();
    for kind in 0..8u8 {
        room.obj_setup();
        let mob = room.spawn("CDSMOB", [0.0, 0.0], TEAM_MONSTER, kind * 32);
        let mut moved: f32 = 0.0;
        for _ in 0..210 {
            room.run(1);
            let [x, y] = room.place(mob);
            moved = moved.max(x.hypot(y));
        }
        assert!(room.is_alive(mob), "desert kind {kind}");
        if kind == 5 {
            assert!(moved < 0.1, "hidden antlion moved");
            assert_eq!(room.mem[mob.alpha()], 0);
        } else {
            assert!(moved > 1.2, "kind {kind} did not patrol: {moved}");
        }
    }
}

#[test]
fn desert_new_hunt_distance_is_archetyped_and_antlion_retains_old_range() {
    let mut room = TestRoom::new();
    for kind in 0..8u8 {
        room.obj_setup();
        let player = room.victim([0.0, 19.0]);
        let mob = room.spawn("CDSMOB", [0.0, 0.0], TEAM_MONSTER, kind * 32);
        room.think(mob);
        if kind == 5 {
            assert_ne!(room.mem.get(mob.target()), player.number());
            assert_eq!(room.mem[mob.alpha()], 0);
        } else {
            assert_eq!(room.mem.get(mob.target()), player.number(), "kind {kind}");
            let [x, y] = room.mem.get(mob.goto());
            assert!(x.hypot(y) > 1.5, "kind {kind}");
        }
    }
}

#[test]
fn desert_cobra_uses_real_spit_range_and_fennec_has_shorter_recovery() {
    let mut room = TestRoom::new();
    let player = room.victim([0.0, 5.0]);
    let cobra = room.spawn("CDSMOB", [0.0, 0.0], TEAM_MONSTER, 64);
    room.think(cobra);
    assert_eq!(i32::from(room.mem[cobra.action()]), ACTION_BASH_RIGHT, "far target needs spit instead of whiffed bite");
    assert_eq!(room.mem.get(cobra.second_event_timer()), 72);
    assert_eq!(room.mem.get(cobra.target()), player.number());

    room.obj_setup();
    room.victim([0.0, 2.7]);
    let fennec = room.spawn("CDSMOB", [0.0, 0.0], TEAM_MONSTER, 96);
    room.think(fennec);
    assert!(room.mem[fennec.action()] == ACTION_BASH_LEFT || i32::from(room.mem[fennec.action()]) == ACTION_BASH_RIGHT);
    assert_eq!(room.mem.get(fennec.second_event_timer()), 60);
}
#[test]
fn classic_caves_upper_variant_pilot_only_changes_six_native_random_masks() {
    // Source archive is the original 16-area native table (3072 bytes).
    // Normalizing exactly six masks recovers its established FNV64; this
    // protects all other areas, families, names, slots, and variant masks.
    let bytes=include_bytes!("../../datadir/RANDMON.DAT");
    assert_eq!(bytes.len(),3072);
    let changes=[(3i32,0i32,"CBAT",3u8,7u8),(3,2,"CSNAKE",3,7),
        (3,3,"CSLIME",7,6),(3,5,"CLURKER",1,3),
        (4,2,"CLUMPKIN",3,7),(4,3,"CWUFF",1,3)];
    let mut original=bytes.to_vec();
    let mut room=TestRoom::new();
    for (area,slot,name,old,new) in changes {
        let offset=(area*192+32+slot*10+9) as usize;
        assert_eq!(bytes[offset],new);
        original[offset]=old;
        let actual=room.call("CRANDOM.GETSCRIPT",&[slot*16,area]) as u32;
        assert_eq!(actual,room.file(name,SDF_FILE_IS_RUN),"native family remains {name}");
        let mut observed=[0u8;4];
        // Native GetSubtype consumes all 16 low seed values; assert identity
        // and exact modulo selection, not fabricated sampled frequencies.
        let choices:Vec<_>=(0..4).filter(|&v|new&(1<<v)!=0).collect();
        for seed in 0..16 {
            let v=room.call("CRANDOM.GETSUBTYPE",&[slot*16+seed,area])>>6;
            assert_eq!(v,choices[seed as usize%choices.len()],"native area {area} slot {slot} seed {seed}");
            observed[v as usize]+=1;
        }
        for variant in 0..4 {assert_eq!(observed[variant]>0,new&(1<<variant)!=0);}
    }
    let fnv=original.iter().fold(0xcbf29ce484222325u64,|h,&b|(h^u64::from(b)).wrapping_mul(0x100000001b3));
    assert_eq!(fnv,0x1042414a9583f2d0,"all other original regional bytes must match");

    // Real native CRANDOM.GetSeed and GetSubtype on the original
    // MAPGEN difficulty bands. Fixed RNG seed; cover each difficulty 1..50
    // and preserve all selected type masks for solo and co-op.
    for area in [3,4] {
        for players in [1,2] {
            assert!(room.random_setup(5));
            let mut slots=[0u32;16];
            let mut variants=[0u32;4];
            let mut changed_slots=0u32;
            let mut new_variant=0u32;
            for round in 0..400 {
                let difficulty=(players-1)*42+(round%50)+1;
                let seed=room.call("CRANDOM.GETSEED",&[difficulty]);
                let slot=seed>>4;
                let variant=room.call("CRANDOM.GETSUBTYPE",&[seed,area])>>6;
                let mask=bytes[(area*192+32+slot*10+9) as usize];
                assert!((0..4).contains(&variant) && mask&(1<<variant)!=0,
                    "area {area} party {players} slot {slot} invalid variant {variant}");
                slots[slot as usize]+=1;
                variants[variant as usize]+=1;
                if let Some((_,_,_,old,_))=changes.iter().find(|(a,s,_,_,_)|(*a,*s)==(area,slot)) {
                    changed_slots+=1;
                    if old&(1<<variant)==0 {new_variant+=1;}
                }
            }
            assert_eq!(slots.iter().sum::<u32>(),400);
            assert_eq!(variants.iter().sum::<u32>(),400);
            if players==1 {assert!(changed_slots>0);}
            println!("CLASSIC_VARIANT_PILOT area={area} players={players} slots={slots:?} variants={variants:?} changed_slots={changed_slots} newly_allowed={new_variant}");
        }
    }
}
