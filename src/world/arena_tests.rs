// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Tests of the two dragons at the end of the Abyss (`BOSS000.SRF`, `PTWINS.SRC` and `MAPGEN.SRC`).

use super::test_room::TestRoom;
use crate::prelude::*;

const TWINS: [i32; 2] = [7, 8];

fn room_data(number: u32) -> Ptr {
    MAP_ROOM_DATA + number * 40
}

fn neighbors(room: &TestRoom, number: u32) -> Vec<u16> {
    let next = (0..5).map(|door| room.mem.u16(room_data(number) + 14 + door * 2));
    next.filter(|other| *other < room.map.num_map_room).collect()
}

/// A new map, and a player who just came into the arena at its end.
struct Arena {
    room: TestRoom,
    player: Character,
    number: u16,
    /// The only room next to it
    outside: u16,
    /// Where the player came in, far from the switch
    entrance: [f32; 2],
}

fn new_arena() -> Arena {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let file=room.file("BOSS000",SDF_FILE_IS_SRF);
    let number=(0..room.map.num_map_room).find(|&n|room.model_slot_get_ptr(room_data(u32::from(n)))==file).unwrap();
    let outside = neighbors(&room, number as u32).into_iter().find(|&n|n<number).unwrap();
    room.call("MAPGEN.SETCURRENTROOM", &[outside as i32]);
    let player = room.spawn_player([0.0, 0.0], 0);
    let mut arena = Arena { room, player, number, outside, entrance: [0.0; 2] };
    arena.enter(number);
    arena
}

impl Arena {
    fn enter(&mut self, number: u16) {
        self.room.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
        // Some steps from the gate
        self.room.run(1);
        let [x, y] = self.room.place(self.player);
        self.entrance = [x * 0.8, y * 0.8];
        self.wait(80);
    }

    fn stay_away(&mut self) {
        self.stand(self.entrance);
        self.room.mem[self.player.hits()] = 200;
    }

    /// The player would walk through the gate as soon as it opens.
    fn wait(&mut self, frames: u32) {
        for _ in 0..frames {
            self.stay_away();
            self.room.run(1);
        }
    }

    fn stand(&mut self, [x, y]: [f32; 2]) {
        self.room.mem.set(self.player.x(), x);
        self.room.mem.set(self.player.y(), y);
    }

    fn step_on_the_switch(&mut self) {
        let trap = self.room.particles("PTRAP")[0];
        self.stand([self.room.mem.get(trap.x()), self.room.mem.get(trap.y())]);
        self.room.run(60);
        self.stay_away();
    }

    fn characters(&self, script: &str) -> Vec<Character> {
        let file = self.room.file(script, SDF_FILE_IS_RUN);
        let scripts = &self.room.object.main_character_script_start;
        let all = (0..MAX_CHARACTER as u32).map(Character::nth);
        all.filter(|ch| self.room.is_alive(*ch) && scripts[ch.number() as usize] == file).collect()
    }

    fn dragons(&self) -> Vec<Character> {
        self.characters("CDRAGON")
    }

    fn gate_is_open(&self) -> bool {
        let doors = self.characters("CDOOR");
        assert_eq!(doors.len(), 1, "the arena has one way in");
        self.room.mem[doors[0].default_action()] == ACTION_KNOCK_OUT
    }

    /// Which of the two dragons the map takes for defeated.
    fn defeated(&mut self) -> [i32; 2] {
        let number = self.number as i32;
        TWINS.map(|object| self.room.map_get(number | object << 16, MAP_ROOM_DEFEATED_CHARACTER).unwrap())
    }

    fn defeat(&mut self, dragon: Character) {
        self.room.damage_character(dragon.number(), 0, 32000, 0, TEAM_GOOD);
        self.wait(60);
    }

    fn said(&self, text: &str) -> bool {
        (0..16).any(|line| self.room.mem.str(self.room.message_line(line)).contains(text))
    }
}

#[test]
fn the_dragons_wait_until_somebody_finds_the_switch() {
    let mut arena = new_arena();
    assert!(arena.dragons().is_empty());
    assert!(arena.room.encounter_boss_health().is_empty());
    assert!(!arena.gate_is_open());
    assert_eq!(arena.defeated(), [0, 0]);
    assert!(arena.said("Cross the bridge"));

    arena.step_on_the_switch();
    assert_eq!(arena.dragons().len(), 2);
    assert_eq!(arena.defeated(), [0, 0]);
    let bars = arena.room.encounter_boss_health();
    assert_eq!(bars.len(), 2, "actual PTRAP enrolls two independent dragons");
    assert_eq!((bars[0].0, bars[1].0), (3, 4));
    let damaged = arena.dragons()[0];
    arena.room.mem[damaged.hits()] /= 2;
    arena.room.encounter_sync();
    let after = arena.room.encounter_boss_health();
    assert!(after.iter().any(|(_, h)| h.hp < h.max));
    assert!(after.iter().any(|(_, h)| h.hp == h.max));
}

#[test]
fn the_gate_opens_when_both_are_defeated() {
    let mut arena = new_arena();
    arena.step_on_the_switch();
    let dragons = arena.dragons();
    arena.defeat(dragons[0]);
    assert_eq!(arena.defeated().iter().sum::<i32>(), 1);
    assert_eq!(arena.room.encounter_boss_health().len(), 1);
    assert!(arena.said("One dragon is left"));
    arena.wait(120);
    assert!(!arena.gate_is_open());

    arena.defeat(dragons[1]);
    assert_eq!(arena.defeated(), [1, 1]);
    assert!(arena.room.encounter_boss_health().is_empty());
    assert!(arena.said("The Abyss is clear"));
    arena.wait(120);
    assert!(arena.gate_is_open());
}

#[test]
fn defeated_dragons_do_not_come_back() {
    let mut arena = new_arena();
    let [inside, outside] = [arena.number, arena.outside];
    arena.step_on_the_switch();
    arena.defeat(arena.dragons()[0]);
    let before = arena.defeated();
    arena.enter(outside);
    assert!(arena.room.encounter_boss_health().is_empty());
    assert_eq!(arena.defeated(), before, "the map remembers");
    arena.enter(inside);
    assert_eq!(arena.defeated(), before);
    arena.step_on_the_switch();
    assert_eq!(arena.dragons().len(), 1);

    arena.defeat(arena.dragons()[0]);
    arena.enter(outside);
    arena.room.message_reset();
    arena.enter(inside);
    arena.wait(120);
    assert_eq!(arena.defeated(), [1, 1]);
    assert!(arena.dragons().is_empty() && arena.gate_is_open());
    assert!(!arena.said("Cross the bridge"));
}

#[test]
fn leaving_before_the_switch_keeps_both() {
    let mut arena = new_arena();
    let [inside, outside] = [arena.number, arena.outside];
    arena.enter(outside);
    assert_eq!(arena.defeated(), [0, 0]);
    arena.enter(inside);
    arena.step_on_the_switch();
    assert_eq!(arena.dragons().len(), 2);
}

#[test]
fn every_map_ends_with_the_arena() {
    let mut room = TestRoom::new();
    let arena = room.file("BOSS000", SDF_FILE_IS_SRF);
    let stairs = room.file("ABYSS000", SDF_FILE_IS_SRF);
    for seed in 0..6 {
        // It's where MAPGEN gets its seed from
        room.engine.main_video_frame = 1000 + seed * 77;
        room.call("MAPGEN.SETUP", &[]);
        let last = room.map.num_map_room as u32 - 1;
        let is = |room: &TestRoom, number: u32, file: Ptr| room.model_slot_get_ptr(room_data(number)) == file;
        let arenas: Vec<u32> = (0..=last).filter(|number| is(&room, *number, arena)).collect();
        assert_eq!(arenas, [last-2]);
        let twins=last-2;
        let shrine=room.file("ABYSSH0",SDF_FILE_IS_SRF);
        let throne=room.file("ABYSSF0",SDF_FILE_IS_SRF);
        assert!(is(&room,last-1,shrine)&&is(&room,last,throne));
        assert_eq!(room.abyss_twin_mask(twins as u16),Some(0));
        assert!(neighbors(&room,last-1).contains(&(twins as u16))&&neighbors(&room,last-1).contains(&(last as u16)));
        assert_ne!(room.mem[room_data(last) + 13] & MAP_ROOM_FLAG_BOSS, 0);
        let next = neighbors(&room, twins);
        assert_eq!(next.len(), 2);
        assert!(next.contains(&((last-1) as u16)));
        let previous=next.into_iter().find(|&n|n<twins as u16).unwrap();
        assert_eq!(room.mem[room_data(previous as u32) + 12], room.mem[room_data(last) + 12], "same level");
        assert!(!is(&room, previous as u32, stairs));
    }
}
#[test]
fn abyss_final_rewards_require_both_real_deaths_and_portal_routes() {
    for count in [1u32,2,4] {
        let mut arena=new_arena();
        let twins=arena.number;
        let shrine=twins+1;
        let throne=twins+2;
        let mut players=vec![arena.player];
        for _ in 1..count {
            // obj_spawn resets the global class after every spawn.
            arena.room.object.global_spawn_class=0;
            let ch=arena.room.spawn("CPLAYER",arena.entrance,TEAM_GOOD,0);
            players.push(ch);
        }
        for (slot,&ch) in players.iter().enumerate() {
            // Native IndexIsLocalPlayer requires both local character and
            // an active input device. Otherwise CDOOR correctly removes
            // non-player characters when moving the party.
            arena.room.mem.set_u16(LOCAL_PLAYER_CHARACTER+slot as u32*2,ch.number());
            arena.room.input.player_device_type[slot]=PLAYER_DEVICE_KEYBOARD;
            arena.room.object.main_character_reserve_on[ch.number() as usize]=1;
            arena.room.mem[ch.hits_max()]=200;
            arena.room.mem[ch.hits()]=200;
            arena.room.mem.set(ch.invincible_timer(),65535);
            assert!(arena.room.is_local_player(ch.number() as i32),"party {count}, slot {slot}");
            assert_eq!(arena.room.call("ABYFINAL.SLOT",&[ch.number() as i32]),slot as i32);
        }
        assert!(arena.characters("CCHEST").is_empty());
        assert!(arena.characters("CABYPORT").is_empty());
        assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[shrine as i32,0]),0);
        arena.step_on_the_switch();
        let mut dragons=arena.dragons();
        assert_eq!(dragons.len(),2);
        if count==2{dragons.reverse();}
        arena.defeat(dragons[0]);
        assert_eq!(arena.room.abyss_twin_mask(twins).unwrap().count_ones(),1);
        assert!(arena.characters("CCHEST").is_empty()&&arena.characters("CABYPORT").is_empty());
        arena.defeat(dragons[1]);
        arena.wait(15);
        assert_eq!(arena.room.abyss_twin_mask(twins),Some(3));
        let chest=arena.characters("CCHEST");
        assert_eq!(chest.len(),8);
        let mut ids:Vec<_>=chest.iter().map(|&c|arena.room.mem[c.room_object()]).collect();
        ids.sort();
        assert_eq!(ids,[3,4,5,6,9,10,11,12]);
        let claimed=chest.iter().copied().find(|&c|arena.room.mem[c.room_object()]==3).unwrap();
        arena.room.mem.set(arena.player.ai_timer(),0);
        assert_eq!(arena.room.call_for(claimed,"CCHEST.UNLOCKEFFECT",&[claimed.ptr() as i32,arena.player.ptr() as i32,0]),1);
        assert_eq!(arena.room.mem[claimed.room_object()],255);
        let portals=arena.characters("CABYPORT");
        assert_eq!(portals.len(),1);
        let pos=arena.room.place(portals[0]);
        let z=arena.room.room_heightmap_height(arena.room.common.roombuffer,pos[X],pos[Y]);
        arena.room.mem.set_floats(arena.player.ptr(),&[pos[X],pos[Y],z,pos[X],pos[Y]]);
        arena.room.mem.set(arena.player.floor_z(),z);
        arena.room.run(12);
        assert_eq!(arena.room.map.map_current_room,shrine);
        assert_eq!(arena.room.map_get(0,MAP_ROOM_LAST_TOWN),Some(shrine as i32));
        for (n,&ch) in players.iter().enumerate(){
            assert!(arena.room.is_alive(ch) && arena.room.is_local_player(ch.number() as i32),"arrival: party {count}, slot {n}, actor {}",ch.number());
            assert_eq!(arena.room.call("ABYFINAL.SLOT",&[ch.number() as i32]),n as i32);
            let p=arena.room.place(ch);
            assert!(p[X].abs()>=5.0 && p[Y].abs()>=5.0,"safe sanctuary spawn {n}: {p:?}");
            for &other in players.iter().take(n){
                let q=arena.room.place(other);
                assert!((p[X]-q[X]).hypot(p[Y]-q[Y])>3.0,"party {count}, sanctuary slot {n} actor {} at {p:?}, other actor {} at {q:?}",ch.number(),other.number());
            }
        }
        assert_eq!(arena.characters("CABYPORT").len(),1,"return portal exists");
        arena.room.run(20);
        assert_eq!(arena.room.map.map_current_room,shrine,"safe arrivals must not trigger return portal");
        assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[throne as i32,0]),1);
        assert_eq!(arena.room.map.map_current_room,throne);
        assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[shrine as i32,0]),0,"no healing mid-boss");
        assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[shrine as i32,1]),1,"wipe checkpoint");
        assert_eq!(arena.room.map.map_current_room,shrine);
        assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[twins as i32,0]),1);
        assert_eq!(arena.room.abyss_twin_mask(twins),Some(3));
        assert!(arena.dragons().is_empty());
        assert_eq!(arena.characters("CCHEST").len(),7,"claimed chest cannot respawn");
        assert!(arena.characters("CCHEST").iter().all(|&c|arena.room.mem[c.room_object()]!=3));
        // Save the actual current campaign, not a synthetic mask, then
        // load native records and actors back; no format extension.
        let path=std::env::temp_dir().join(format!("soulfu-abyss-final-{}-{count}.dat",std::process::id()));
        let name=path.to_str().unwrap();
        let file=arena.room.fopen(name,"wb");
        assert_ne!(file,NULL);
        arena.room.save_campaign_data(file,0);
        arena.room.files.close(file);
        let file=arena.room.fopen(name,"rb");
        arena.room.load_campaign_data(file,0);
        arena.room.files.close(file);
        std::fs::remove_file(path).unwrap();
        assert_eq!(arena.room.abyss_twin_mask(twins),Some(3));
        assert_eq!(arena.room.map_get(0,MAP_ROOM_LAST_TOWN),Some(shrine as i32));
        assert_eq!(arena.characters("CCHEST").len(),7);
    }
}

#[test]
#[ignore = "native screenshot evidence for real Abyss encounter"]
fn encounter_hud_native_twin_capture() {
    let mut arena = new_arena();
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/encounter-native");
    std::fs::create_dir_all(&output).unwrap();
    let input = output.join("controls.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&input, "seed 17\n999 end\n").unwrap();
    playtest::start(input.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    arena.room.engine.play_game_active = true;
    assert!(arena.room.display_setup((1280, 720), false));
    arena.room.display_load_all_textures();
    arena.room.display.line_mode = 3;
    arena.room.display.volumetric_shadows_on = true;
    let srf = arena.room.file("BOSS000", SDF_FILE_IS_SRF);
    arena.room.call("MAPGEN.TEXTURESET", &[srf as i32, 0, 0]);
    playtest::stop_recording_for_benchmark();
    let trap = arena.room.particles("PTRAP")[0];
    let [cx, cy] = [arena.room.mem.get(trap.x()), arena.room.mem.get(trap.y())];
    arena.step_on_the_switch();
    let floor = arena.room.room_heightmap_height(arena.room.common.roombuffer, cx, cy);
    for _ in 0..120 {
        arena.room.mem.set_floats(arena.player.ptr(), &[cx, cy, floor, cx, cy]);
        arena.room.mem.set(arena.player.floor_z(), floor);
        arena.room.mem.set(arena.player.invincible_timer(), 600);
        arena.room.run(1);
    }
    let status = arena.room.file("WSTATUS", SDF_FILE_IS_RUN);
    let width = arena.room.display.virtual_x;
    let ypos = 300.0 - 3.0 * arena.room.script.script_window_scale;
    arena.room.obj_spawn(WINDOW, width * 0.5, ypos, 0.0, status, 65535);
    let dragons = arena.dragons();
    assert_eq!(dragons.len(), 2);
    let [x1, y1] = arena.room.place(dragons[0]);
    let [x2, y2] = arena.room.place(dragons[1]);
    let [x, y] = [(cx + x1 + x2) / 3.0, (cy + y1 + y2) / 3.0];
    let z = floor - 3.0;
    arena.room.mem[dragons[0].hits()] /= 2;
    arena.room.encounter_sync();
    println!("dragon positions {x1},{y1} / {x2},{y2}, altitude {z}");
    let picture = |arena: &mut Arena, name: &str, turn: u16| {
        use crate::graphics::camera::Camera;
        let max = arena.room.mem[arena.player.hits_max()];
        arena.room.mem[arena.player.hits()] = max;
        for _ in 0..2 {
            arena.room.character_bone_frame_all();
            gl::skip(false);
            arena.room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[35, 35, 45]);
            display_zbuffer_write_on();
            arena.room.display_clear_buffers();
            arena.room.display_look_from(&Camera {
                turn: [turn, 13500],
                turn_add: [0; 2],
                distance: 78.0,
                wanted_distance: 78.0,
                target: [x, y, z + 1.0],
            });
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            arena.room.draw_world();
            arena.room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();
            display_texture_on();
            display_blend_trans();
            display_cull_on();
            arena.room.encounter_draw();
            arena.room.windows_update();
        }
        playtest::drawing::save_picture(output.join(name).to_str().unwrap()).unwrap();
    };
    for (i, turn) in [0u16, 16384, 32768, 49152].into_iter().enumerate() {
        picture(&mut arena, &format!("twins-active-{i}.bmp"), turn);
    }
    arena.defeat(dragons[0]);
    picture(&mut arena, "twins-one-defeated.bmp", 16384);
}

#[test]
fn abyss_native_ending_requires_real_victory_preserves_party_and_returns_to_castle() {
    use crate::ui::focus::Action;
    gl::skip(true);
    for count in [1usize,2,4] {
    let mut arena = new_arena();
    arena.room.engine.play_game_active = true;
    arena.room.engine.main_frame_skip = 1;
    arena.room.display.virtual_x = 1600.0/3.0;
    arena.room.display.virtual_y = 300.0;
    arena.room.input.mouse_is_elsewhere = true;
    const AUDIENCE:usize = MAX_LOCAL_PLAYER as usize;
    let ending_run = arena.room.file("WENDING",SDF_FILE_IS_RUN);
    let victory = arena.room.file("HKVICTRY",SDF_FILE_IS_MUS as u8);
    let battle = arena.room.file("HKBATTLE",SDF_FILE_IS_MUS as u8);
    let twins = arena.number;
    let shrine = twins + 1;
    let throne = twins + 2;
    let first = arena.player;
    let mut heroes=vec![first];
    arena.room.input.player_device_type = [PLAYER_DEVICE_KEYBOARD,0,0,0];
    for i in 1..count {
        arena.room.object.global_spawn_class = 0;
        let hero=arena.room.spawn("CPLAYER",arena.entrance,TEAM_GOOD,0);
        arena.room.mem.set_u16(LOCAL_PLAYER_CHARACTER+i as u32*2,hero.number());
        arena.room.input.player_device_type[i]=PLAYER_DEVICE_JOYSTICK_1+(i as u8-1);
        heroes.push(hero);
    }
    for hero in heroes.iter().copied() {
        arena.room.object.main_character_reserve_on[hero.number() as usize] = 1;
        arena.room.mem[hero.hits_max()] = 200;
        arena.room.mem[hero.hits()] = 200;
        arena.room.mem.set(hero.invincible_timer(),65535);
    }
    arena.step_on_the_switch();
    for dragon in arena.dragons() { arena.defeat(dragon); }
    assert_eq!(arena.room.abyss_twin_mask(twins),Some(3));
    assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[shrine as i32,0]),1);
    assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[throne as i32,0]),1);
    assert_eq!(arena.room.call("ENDGAME.ENSURE",&[]),0);
    assert!(arena.characters("CENDPORT").is_empty());
    assert_eq!(arena.room.call("ENDGAME.CANRETURN",&[throne as i32,0]),0);

    // Kill the actual three native banks; no direct writes to the victory flag.
    let boss = arena.characters("CHOLLOW")[0];
    let z = arena.room.room_heightmap_height(arena.room.common.roombuffer,0.0,0.0);
    arena.room.mem.set_floats(first.ptr(),&[0.0,0.0,z,0.0,0.0]);
    arena.room.mem.set(first.floor_z(),z);
    for phase in 1..=3u8 {
        let mut reached = false;
        for _ in 0..400 {
            if arena.room.mem[boss.ai_state()] == 3 && arena.room.mem[boss.chosen()] == phase {
                reached = true;
                break;
            }
            arena.room.run(1);
        }
        assert!(reached,"real phase {phase} must become damageable");
        assert_eq!(arena.room.sound.test_music_selection().map(|s|s.0),Some(battle));
        arena.room.mem.set(boss.ai_timer(),60000);
        arena.room.mem.set(boss.invincible_timer(),0);
        arena.room.damage_character(boss.number(),0,32000,0,TEAM_GOOD);
        if phase<3 {
            assert!(arena.characters("CENDPORT").is_empty(),"no portal between phases");
            assert_eq!(arena.room.find_window(ending_run,MAX_CHARACTER as i32),NULL,"no fake ending at an intermediate phase");
            assert_ne!(arena.room.sound.test_music_selection().map(|s|s.0),Some(victory));
        }
    }
    // Real lethal cue immediately, no arena screen at any time.
    assert_eq!(arena.room.sound.test_music_selection().map(|s|s.0),Some(victory));
    assert_eq!(arena.room.find_window(ending_run,MAX_CHARACTER as i32),NULL);
    assert_eq!(arena.room.call("HOLLOW.GUARDED",&[throne as i32]),1);
    assert!(arena.characters("CENDPORT").is_empty());
    arena.room.run(320);
    assert_eq!(arena.room.call("HOLLOW.GUARDED",&[throne as i32]),0);
    assert_eq!(arena.characters("CENDPORT").len(),1);
    assert_eq!(arena.room.call("ENDGAME.ENSURE",&[]),0,"idempotent portal");
    assert_eq!(arena.room.call("ENDGAME.CANRETURN",&[throne as i32,0]),1);
    assert_eq!(arena.room.call("ABYFINAL.ROUTE",&[throne as i32,0]),6);
    let portal = arena.characters("CENDPORT")[0];
    assert_eq!(arena.room.map_get(throne as i32,MAP_ROOM_ENDING_SHOWN),Some(0));
    assert_eq!(arena.room.find_window(ending_run,MAX_CHARACTER as i32),NULL);
    assert_eq!(arena.room.call("ENDGAME.ARRIVE",&[throne as i32]),0,"campaign arena cannot open ending");
    assert_eq!(arena.room.engine.pause_active,0,"player can explore and collect loot");
    assert_eq!(arena.room.map.map_current_room,throne,"no automatic warp");
    assert_eq!(arena.room.sound.test_music_selection().map(|s|s.0),Some(victory));
    assert_eq!(arena.room.call("WPAUSE.CANSAVE",&[]),0,"arena cannot save");

    // A real owned creature and different hero equipment/EXP survive the
    // non-respawn transition. User saves are never opened by this test.
    let companion = arena.room.spawn("CRAT",[5.0,0.0],TEAM_GOOD,0);
    arena.room.mem[companion.team()] = TEAM_GOOD;
    arena.room.mem.set(companion.owner(),first.number());
    let exp:Vec<_> = heroes.iter().map(|h| arena.room.mem.get(h.experience())).collect();
    let ids:Vec<_> = heroes.iter().map(|h|h.number()).collect();
    // The portal must observe an empty entry before a physical crossing.
    for _ in 0..80 {
        if arena.room.mem[portal.charge()] == 1 { break; }
        arena.room.run(1);
        assert_eq!(arena.room.map.map_current_room,throne,"optional portal must not auto-warp");
    }
    assert_eq!(arena.room.mem[portal.charge()],1,"native portal armed on empty entry");
    let [x,y] = arena.room.place(portal);
    let z = arena.room.room_heightmap_height(arena.room.common.roombuffer,x,y);
    arena.room.mem.set_floats(first.ptr(),&[x,y,z,x,y]);
    arena.room.mem.set(first.floor_z(),z);
    arena.room.run(15);
    assert_eq!(arena.room.map.map_current_room,0,"native optional portal returns to actual castle");
    assert_eq!(arena.room.map_get(0,MAP_ROOM_LAST_TOWN),Some(0));
    assert_eq!(arena.room.call("WPAUSE.CANSAVE",&[]),MAP_ROOM_FLAG_TOWN as i32);
    assert_eq!(arena.room.call("ENDGAME.CASTLE",&[]),1);
    for (i,id) in ids.iter().enumerate() {
        assert_eq!(arena.room.mem.u16(LOCAL_PLAYER_CHARACTER+i as u32*2),*id);
    }
    assert!(arena.room.is_alive(companion));
    assert_eq!(arena.room.mem.get(companion.owner()),ids[0]);
    assert_eq!(heroes.iter().map(|h|arena.room.mem.get(h.experience())).collect::<Vec<_>>(),exp);
    assert_eq!(arena.room.abyss_twin_mask(twins),Some(3));
    assert_eq!(arena.room.call("HOLLOW.GUARDED",&[throne as i32]),0);
    assert_eq!(arena.room.map_get(throne as i32,MAP_ROOM_ENDING_SHOWN),Some(1));
    let window=Window::from_ptr(arena.room.find_window(ending_run,MAX_CHARACTER as i32)).expect("actual arrival automatically opens Kat ending");
    assert_eq!(arena.room.sound.test_music_selection().map(|s|s.0),Some(victory));
    for _ in 0..181 { arena.room.windows_update(); }
    assert_ne!(arena.room.engine.pause_active,0);
    assert_eq!(arena.room.call("ENDGAME.ARRIVE",&[throne as i32]),0,"unrelated callers cannot replay ending");
    for item in [0,2] { assert!(arena.room.widget_area_for_test(AUDIENCE,window.ptr(),item).is_some()); }
    assert!(arena.room.widget_area_for_test(AUDIENCE,window.ptr(),1).is_none(),"exactly two choices");
    assert!(arena.room.action_at_widget_for_test(AUDIENCE,window.ptr(),0,Action::Confirm));
    arena.room.fast_run_script(ending_run,FAST_FUNCTION_REFRESH,window.ptr());
    arena.room.end_window_view();
    assert_eq!(arena.room.mem[window.ptr()+17],255,"actual Continue widget activated");
    for _ in 0..5 { arena.room.windows_update(); }
    assert_eq!(arena.room.find_window(ending_run,MAX_CHARACTER as i32),NULL);
    assert_eq!(arena.room.engine.pause_active,0);
    assert!(arena.room.engine.play_game_active);
    assert_eq!(arena.room.map.map_current_room,0,"Continue explores Castle");
    assert_eq!(arena.room.call("ENDGAME.ARRIVE",&[throne as i32]),0,"normal Castle cannot replay ending");
    assert_eq!(arena.room.sound.test_music_selection().map(|s|s.0),Some(arena.room.file("CUTSCENE",SDF_FILE_IS_MUS as u8)));
    // Reconstruct a later trip from the completed twins arena through
    // the actual two native links; use a respawn-style fixture transition
    // to the arena rather than pretend Castle is adjacent to the shrine.
    assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[twins as i32,1]),1);
    assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[shrine as i32,0]),1);
    assert_eq!(arena.room.call("CDOOR.CHANGEROOM",&[throne as i32,0]),1);
    let again=arena.characters("CENDPORT")[0];
    for _ in 0..80 { if arena.room.mem[again.charge()]==1 {break;} arena.room.run(1); }
    assert_eq!(arena.room.mem[again.charge()],1);
    let [x,y]=arena.room.place(again);
    let z=arena.room.room_heightmap_height(arena.room.common.roombuffer,x,y);
    arena.room.mem.set_floats(first.ptr(),&[x,y,z,x,y]);
    arena.room.mem.set(first.floor_z(),z);
    arena.room.run(15);
    assert_eq!(arena.room.map.map_current_room,0);
    assert_eq!(arena.room.find_window(ending_run,MAX_CHARACTER as i32),NULL);

    // Persist the already completed campaign through an isolated temporary file.
    let path = std::env::temp_dir().join(format!("soulfu-native-ending-{}.dat",std::process::id()));
    let file = arena.room.fopen(path.to_str().unwrap(),"wb");
    assert_ne!(file,NULL);
    arena.room.save_campaign_data(file,0);
    arena.room.files.close(file);
    let file = arena.room.fopen(path.to_str().unwrap(),"rb");
    arena.room.load_campaign_data(file,0);
    arena.room.files.close(file);
    std::fs::remove_file(path).unwrap();
    assert_eq!(arena.room.map.map_current_room,0);
    assert_eq!(arena.room.abyss_twin_mask(twins),Some(3));
    assert_eq!(arena.room.call("HOLLOW.GUARDED",&[throne as i32]),0);
    assert_eq!(arena.room.map_get(throne as i32,MAP_ROOM_ENDING_SHOWN),Some(1),"saved one-time arrival survives reload");
    assert_eq!(arena.room.find_window(ending_run,MAX_CHARACTER as i32),NULL);
    // A Test Game window never acquires a save option, even in the final castle.
    let wtest = arena.room.file("WTEST",SDF_FILE_IS_RUN);
    let _test = arena.room.obj_spawn(WINDOW,6.,48.,1.,wtest,65535);
    assert_eq!(arena.room.call("WPAUSE.CANSAVE",&[]),0);
    }
}

#[test]
fn ending_victory_art_native_texture_decode_and_responsive_controls() {
    // Independent presentation fixture: the preceding full campaign test
    // exercises the real victory, optional portal, party and save integrity.
    gl::skip(true);
    const AUDIENCE: usize = MAX_LOCAL_PLAYER as usize;
    for count in [1usize, 2, 4] {
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP", &[]);
        room.call("MAPGEN.SETCURRENTROOM", &[0]);
        for name in ["=KEFEST", "LITEKEPT", "KEVISTA0", "KEVISTA1", "KEVISTA2", "KEVISTA3", "KEVISTA4", "KEVISTA5"] {
            let tex = room.file(name, SDF_FILE_IS_RGB);
            assert_eq!(room.sdf_read_unsigned_short(tex + 6), 512, "{name} width");
            assert_eq!(room.sdf_read_unsigned_short(tex + 8), 512, "{name} height");
        }
        room.input.player_device_type = [PLAYER_DEVICE_NONE; 4];
        for i in 0..count {
            room.object.global_spawn_class = 0;
            let h = room.spawn("CPLAYER", [-6.0 + i as f32 * 4.0, 0.0], TEAM_GOOD, 0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, h.number());
            room.input.player_device_type[i] = if i == 0 { PLAYER_DEVICE_KEYBOARD } else { PLAYER_DEVICE_JOYSTICK_1 + (i as u8 - 1) };
        }
        room.engine.play_game_active = true;
        room.engine.main_frame_skip = 1;
        room.display.virtual_y = 300.0;
        room.display.virtual_x = 400.0;
        room.input.mouse_is_elsewhere = true;
        let config = room.file("CONFIG", SDF_FILE_IS_DAT);
        let ending = room.file("WENDING", SDF_FILE_IS_RUN);
        for sandbox in [false,true] {
            if sandbox {
                // Fresh WTEST.Start deliberately destroys every other window
                // and rebuilds the map/party. Start the real sandbox first,
                // in its native initial Castle Town, not over an open ending.
                let test = room.file("WTEST", SDF_FILE_IS_RUN);
                let controller = Window::from_ptr(room.obj_spawn(WINDOW,6.0,48.0,1.0,test,65535)).unwrap();
                room.fast_run_script(test, FAST_FUNCTION_REFRESH, controller.ptr());
                assert_eq!(room.call("WTEST.ISON", &[]),1);
                assert_eq!(room.call("WTEST.ISFITTING", &[0,6]),1,"native Test Game begins in Castle Town");
            }
            assert_eq!(room.call("ENDGAME.CASTLE", &[]),1);
            assert_eq!(room.call("WPAUSE.CANSAVE", &[]),if sandbox {0} else {MAP_ROOM_FLAG_TOWN as i32});
            for i in 0..count {
                let n = room.mem.u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2);
                assert!(n < MAX_CHARACTER && room.is_alive(Character::nth(n as u32)),"real local hero {i}, {count} players, sandbox={sandbox}");
            }
            let window = Window::from_ptr(room.obj_spawn(WINDOW,200.0,150.0,1.0,ending,65535)).unwrap();
            for _ in 0..180 { room.windows_update(); }
            assert_eq!(room.engine.pause_active,0,"celebration does not pause early");
            room.windows_update();
            assert_ne!(room.engine.pause_active,0,"existing epilogue begins after 180 ticks");
            for width in [400.0, 1600.0/3.0, 700.0] {
                room.display.virtual_x = width;
                // WFADER restores the real CONFIG.DAT UI-scale selection in
                // Test Game. Drive all four supported settings in the process-
                // local archive, plus the oversized stress setting in campaign.
                let scales: &[(u8,f32)] = if sandbox {
                    &[(0,6.0),(1,6.0+1024.0/600.0),(2,6.0+2048.0/600.0),(3,6.0+3072.0/600.0)]
                } else {
                    &[(0,6.0),(1,6.0+1024.0/600.0),(2,6.0+2048.0/600.0),(3,6.0+3072.0/600.0),(3,12.8)]
                };
                for &(setting,scale) in scales {
                    room.mem[config+64] = (room.mem[config+64] & !3) | setting;
                    for _ in 0..2 {
                        room.script.script_window_scale = scale;
                        room.windows_update();
                    }
                    assert_eq!(room.find_window(ending,MAX_CHARACTER as i32),window.ptr(),"ending must remain open: sandbox={sandbox}, {count} players, width {width}, scale {scale}");
                    let ids: &[u16] = &[0,2];
                    let mut last_bottom = -1.0;
                    for &id in ids {
                        let [l,t,r,b] = room.widget_area_for_test(AUDIENCE,window.ptr(),id).unwrap_or_else(|| panic!("missing native ending action {id}: sandbox={sandbox}, {count} players, width {width}, scale {scale}"));
                        assert!(l >= 0.0 && r <= width && t >= 0.0 && b <= 300.0 && r > l && b > t,
                            "{count} players, width {width}, scale {scale}, action {id}: {:?}",[l,t,r,b]);
                        assert!(t + 0.02 >= last_bottom,"ending controls overlap");
                        let expected = scale.min((width.floor()-16.0)/34.0).min(11.5);
                        assert!(((b-t)*0.5-expected).abs()<0.025,"native action scale differs: sandbox={sandbox}, width {width}, expected {expected}, actual {}",(b-t)*0.5);
                        last_bottom=b;
                    }
                    assert!(room.widget_area_for_test(AUDIENCE,window.ptr(),1).is_none(),
                        "victory always has exactly two choices");
                    assert!(room.widget_area_for_test(AUDIENCE,window.ptr(),3).is_none(),"art adds no fourth action");
                }
            }
            assert_eq!(room.call_as(window.ptr(),"WENDING.RESUME",&[]),0);
            assert_eq!(room.engine.pause_active,0);
            assert_eq!(room.find_window(ending,MAX_CHARACTER as i32),NULL);
            assert_eq!(room.call("ENDGAME.CASTLE",&[]),1);
        }
    }
}

#[test]
fn hollow_test_game_genuine_defeat_previews_ending_after_city_portal_and_exit_confirms() {
    use crate::ui::focus::Action;
    gl::skip(true);
    let mut room=TestRoom::new();
    room.call("MAPGEN.SETUP",&[]);
    room.engine.play_game_active=true;
    room.engine.main_frame_skip=1;
    room.display.virtual_x=1600.0/3.0;
    room.display.virtual_y=300.0;
    room.input.mouse_is_elsewhere=true;
    room.input.player_device_type=[PLAYER_DEVICE_KEYBOARD,0,0,0];
    let test=room.file("WTEST",SDF_FILE_IS_RUN);
    let controller=Window::from_ptr(room.obj_spawn(WINDOW,6.0,48.0,1.0,test,65535)).unwrap();
    room.fast_run_script(test,FAST_FUNCTION_REFRESH,controller.ptr());
    assert_ne!(room.call_as(controller.ptr(),"WTEST.GO",&[61]),0);
    let throne=room.call("MAPGEN.GETCURRENTROOM",&[]);
    let twins=room.call("ABYFINAL.TWINS",&[throne]);
    assert!(twins>=0);
    assert_ne!(room.abyss_twin_mask(twins as u16),Some(3));
    assert_eq!(room.call("HOLLOW.GUARDED",&[throne]),1);
    let bossscript=room.file("CHOLLOW",SDF_FILE_IS_RUN);
    let boss=(0..MAX_CHARACTER as u32).map(Character::nth).find(|ch|room.is_alive(*ch)&&room.object.main_character_script_start[ch.number() as usize]==bossscript).unwrap();
    let hero=Character::nth(room.mem.u16(LOCAL_PLAYER_CHARACTER) as u32);
    let z=room.room_heightmap_height(room.common.roombuffer,0.0,0.0);
    room.mem.set_floats(hero.ptr(),&[0.0,0.0,z,0.0,0.0]);
    room.mem.set(hero.floor_z(),z);
    room.mem.set(hero.invincible_timer(),65535);
    let ending=room.file("WENDING",SDF_FILE_IS_RUN);
    let victory=room.file("HKVICTRY",SDF_FILE_IS_MUS as u8);
    let battle=room.file("HKBATTLE",SDF_FILE_IS_MUS as u8);
    for phase in 1..=3u8 {
        assert!(room.frames_until(400,|r|r.mem[boss.ai_state()]==3 && r.mem[boss.chosen()]==phase).is_some());
        assert_eq!(room.sound.test_music_selection().map(|s|s.0),Some(battle));
        room.mem.set(boss.ai_timer(),60000);
        room.mem.set(boss.invincible_timer(),0);
        room.damage_character(boss.number(),0,32000,0,TEAM_GOOD);
        if phase<3 { assert_eq!(room.find_window(ending,MAX_CHARACTER as i32),NULL); }
    }
    assert_eq!(room.sound.test_music_selection().map(|s|s.0),Some(victory));
    assert_eq!(room.find_window(ending,MAX_CHARACTER as i32),NULL,"no sandbox window during collapse");
    room.run(320);
    assert_eq!(room.find_window(ending,MAX_CHARACTER as i32),NULL,"no sandbox arena ending");
    assert_eq!(room.engine.pause_active,0);
    assert_eq!(room.call("HOLLOW.GUARDED",&[throne]),0,"sandbox encounter actually ended");
    assert_ne!(room.abyss_twin_mask(twins as u16),Some(3),"no fake campaign Twin victory");
    assert_eq!(room.map_get(throne,MAP_ROOM_ENDING_SHOWN),Some(0),"sandbox never consumes campaign ending");
    assert_eq!(room.call("WPAUSE.CANSAVE",&[]),0);
    assert_eq!(room.call("ENDGAME.CANRETURN",&[throne,0]),1,"sandbox physical return enabled only after true collapse");
    assert_eq!(room.call("ENDGAME.ENSURE",&[]),0);
    assert_eq!(room.call("WTEST.ENDINGPREVIEWSTATE",&[0]),0);
    let portal_run=room.file("CENDPORT",SDF_FILE_IS_RUN);
    let portals:Vec<_>=(0..MAX_CHARACTER as u32).map(Character::nth).filter(|ch|room.is_alive(*ch)&&room.object.main_character_script_start[ch.number() as usize]==portal_run).collect();
    assert_eq!(portals.len(),1);
    let portal=portals[0];
    for _ in 0..80 { if room.mem[portal.charge()]==1 {break;} room.run(1); assert_eq!(room.map.map_current_room,throne as u16); }
    assert_eq!(room.mem[portal.charge()],1);
    let [x,y]=room.place(portal);
    let z=room.room_heightmap_height(room.common.roombuffer,x,y);
    room.mem.set_floats(hero.ptr(),&[x,y,z,x,y]);
    room.mem.set(hero.floor_z(),z);
    room.run(15);
    assert_eq!(room.map.map_current_room,0,"real sandbox portal returns to Castle");
    assert_eq!(room.call("ENDGAME.CASTLE",&[]),1);
    assert_eq!(room.call("WTEST.ISON",&[]),1);
    assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER),hero.number(),"preview carries same hero");
    assert_eq!(room.call("WPAUSE.CANSAVE",&[]),0);
    assert_eq!(room.call("WTEST.ENDINGPREVIEWSTATE",&[0]),1);
    assert_ne!(room.abyss_twin_mask(twins as u16),Some(3));
    assert_eq!(room.map_get(throne,MAP_ROOM_ENDING_SHOWN),Some(0),"no persistent marker written");
    assert_eq!(room.call("WTEST.STEPSCENARIO",&[61,1]),6,"F3 still wraps to first scene");
    assert_eq!(room.call("WTEST.STEPSCENARIO",&[61,0]),60,"F2 still goes to sanctuary");
    assert_eq!(room.sound.test_music_selection().map(|s|s.0),Some(victory));
    let win=Window::from_ptr(room.find_window(ending,MAX_CHARACTER as i32)).expect("sandbox Castle arrival previews Kat ending");
    for _ in 0..181 { room.windows_update(); }
    assert_eq!(room.find_window(ending,MAX_CHARACTER as i32),win.ptr());
    let audience=MAX_LOCAL_PLAYER as usize;
    assert!(room.widget_area_for_test(audience,win.ptr(),0).is_some());
    assert!(room.widget_area_for_test(audience,win.ptr(),1).is_none());
    assert!(room.action_at_widget_for_test(audience,win.ptr(),2,Action::Confirm));
    room.fast_run_script(ending,FAST_FUNCTION_REFRESH,win.ptr());
    room.end_window_view();
    assert_eq!(room.mem[win.ptr()+19],255,"actual Return widget activated");
    for _ in 0..5 { room.windows_update(); }
    assert!(room.engine.play_game_active,"first return choice only requests confirmation");
    assert_eq!(room.find_window(ending,MAX_CHARACTER as i32),win.ptr());
    assert_eq!(room.mem[win.ptr()+15],2,"actual native confirmation page");
    room.windows_update(); // register the fresh confirmation widget
    assert!(room.action_at_widget_for_test(audience,win.ptr(),2,Action::Confirm));
    room.fast_run_script(ending,FAST_FUNCTION_REFRESH,win.ptr());
    room.end_window_view();
    assert_eq!(room.mem[win.ptr()+19],255,"actual confirmation widget activated");
    for _ in 0..5 { room.windows_update(); }
    assert!(!room.engine.play_game_active,"confirmed return leaves sandbox");
    assert_eq!(room.find_window(ending,MAX_CHARACTER as i32),NULL);
    assert_eq!(room.engine.pause_active,0);
    let main=room.file("WMAIN",SDF_FILE_IS_RUN);
    assert_ne!(room.find_window(main,MAX_CHARACTER as i32),NULL,"actual main menu opened");
    let title=room.file("GOODNITE",SDF_FILE_IS_MUS as u8);
    assert_eq!(room.sound.test_music_selection().map(|s|s.0),Some(title),"victory replaced by actual native main-menu cue");
}
