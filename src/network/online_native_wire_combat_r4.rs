// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Native combat proof, no socket or runtime integration.
use super::online_offline_r4::{Client, Compatibility, Host, Intent, LogicalControl, Player, Reject, PLAYERS, PROTOCOL};
use super::online_offline_r4::{Input, Session, Snapshot};
use super::online_offline_r4::wire::{encode, decode, Message};
use crate::prelude::*;
use crate::world::test_room::TestRoom;

const MYSTIC: u8 = 5;
const SWORD: u16 = 144;
const RIGHT: u8 = 1;
const ATTACK: u8 = 1 << RIGHT;

#[test]
fn online_native_wire_r4_two_mystics_combat() {
    native_combat(false);
}

#[test]
fn online_native_wire_r5_remote_mystic_combat() {
    native_combat(true);
}

fn native_combat(remote_slot: bool) {
    let compatibility = Compatibility { protocol: PROTOCOL, content_hash: [0x43; 32] };
    let mut host = Host::new(compatibility.content_hash, 2);
    let sessions = [host.join(compatibility).unwrap(), host.join(compatibility).unwrap()];
    let mut clients = sessions.map(|s| Client::new(compatibility, s));

    let mut room = TestRoom::new();
    let actors = [
        room.spawn_player([-12.0, 0.0], MYSTIC),
        room.spawn_player([12.0, 0.0], MYSTIC),
    ];
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER, actors[0].number());
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, actors[1].number());
    room.display.map_side_xy = [1.0, 0.0];
    if remote_slot {
        room.reserve_remote_for_test(1, actors[1]);
    } else {
        room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
    }
    let enemies = std::array::from_fn::<_, PLAYERS, _>(|i| {
        let h = actors[i];
        let [x, y] = room.place(h);
        room.input.player_device_controls_active[i] = 1;
        // Same native short sword fixture as mystic_native_melee_* tests:
        // no overlapping hulls, no artificial damage, no direct impact call.
        room.mem[h.strength()] = 10;
        room.mem[h.dexterity()] = 20;
        room.mem[h.mana_max()] = 20;
        room.mem[h.mana()] = 1;
        room.mem[h.action()] = ACTION_STAND;
        room.mem[h.default_action()] = ACTION_STAND;
        room.mem.set(h.position(), [x, y, 0.0]);
        room.mem.set(h.spin(), 16384);
        room.mem.set(h.velocity(), [0.; 3]);
        room.mem.set(h.goto(), [x, y]);
        room.mem.set(h.frame(), 1);
        room.mem.set(h.reload_right_timer(), 0);
        room.mystic.forget(h.number());
        room.equip(h, RIGHT, SWORD);
        let f = room.spawn("CPORC", [x, y + 4.0], TEAM_MONSTER, 0);
        room.mem[f.hits()] = 100;
        room.mem[f.hits_max()] = 100;
        room.mem.set(f.owner(), MAX_CHARACTER);
        for kind in 0..7 { room.mem[f.defense(kind)] = 0; }
        let distance = room.mem.get(h.box_size()) + room.mem.get(f.box_size()) + 0.15;
        assert!(distance > 2.4 && distance <= 3.2);
        room.mem.set(f.position(), [x, y + distance, 0.0]);
        room.mem.set(f.velocity(), [0.; 3]);
        room.mem.set(f.goto(), [x, y + distance]);
        room.mem.set(f.ai_timer(), 500);
        f
    });
    room.character_bone_frame_all();

    let inventory = |r: &TestRoom, h: Character| -> Vec<u16> {
        (0..16).map(|i| h.item(i)).chain((0..4).map(|i| h.weapon(i)))
            .map(|slot| r.mem.item(slot)).collect()
    };
    let before_inventory = actors.map(|h| inventory(&room, h));

    let mut press = [0; PLAYERS];
    let mut release = [0; PLAYERS];
    let mut first_packet = None;
    for tick in 0..100 {
        let held = if tick < 2 { ATTACK } else { 0 };
        for i in 0..PLAYERS {
            let packet = clients[i].input(Intent { held_actions: held, ..Intent::default() }).unwrap();
            if i == 0 && tick == 0 { first_packet = Some(packet); }
            wire_receive(&mut host, sessions[i], packet).unwrap();
            // P1 receives multiple same-intention duplicates on every tick,
            // including a stale original attack when release was already accepted.
            if i == 0 {
                for _ in 0..3 {
                    assert_eq!(wire_receive(&mut host, sessions[i], packet), Err(Reject::Stale));
                }
                if tick > 1 {
                    assert_eq!(wire_receive(&mut host, sessions[i], first_packet.unwrap()), Err(Reject::Stale));
                }
                // P1 also cannot deliver a command for P2's authenticated handle.
                assert_eq!(wire_receive(&mut host, sessions[1], packet), Err(Reject::InvalidSession));
            }
        }
        host.step_native(|controls| {
            for i in 0..PLAYERS {
                let c = controls[i].unwrap();
                press[i] += u32::from(c.pressed & ATTACK != 0);
                release[i] += u32::from(c.released & ATTACK != 0);
            }
            tick_native(&mut room, actors, controls)
        }).unwrap();
        for i in 0..PLAYERS {
            wire_accept(&mut clients[i], host.snapshot(sessions[i]).unwrap()).unwrap();
        }
    }
    assert_eq!(press, [1, 1]);
    assert_eq!(release, [1, 1]);
    let frame = clients[0].latest().unwrap();
    assert_eq!(frame.players, clients[1].latest().unwrap().players);
    for i in 0..PLAYERS {
        let enemy_hp = room.mem[enemies[i].hits()];
        let count = room.mystic_get(actors[i].number() as i32, 1);
        println!("P{} edges {}/{}; target HP 100 -> {}; actual attached hits {}",
            i+1, press[i], release[i], enemy_hp, count);
        assert!(enemy_hp < 100, "player {i} native sword missed its target");
        assert_eq!(count, 1, "player {i} repeated the actual native strike");
        assert_eq!(inventory(&room, actors[i]), before_inventory[i], "inventory changed from attack packet");
        let p = frame.players[i].unwrap();
        assert_eq!(p.player.equipment, SWORD);
        assert_eq!(p.player.health, u16::from(room.mem[actors[i].hits()]));
        assert_eq!(p.player.held_actions, 0);
        assert_eq!(p.acknowledged_sequence, 100);
    }
}

fn tick_native(room: &mut TestRoom, actors: [Character; PLAYERS], controls: [Option<LogicalControl>; PLAYERS])
    -> [Option<Player>; PLAYERS] {
    for i in 0..PLAYERS {
        let c = controls[i].expect("test clients stay connected");
        if let Some(slot) = room.network.remote_slots[i].as_mut() {
            slot.axes = c.axes;
            slot.held = c.held;
            continue;
        }
        room.input.player_device_xy[i] = c.axes.map(f32::from);
        for j in 0..4 {
            room.input.player_device_button_pressed[i][j] = c.pressed & (1 << j) != 0;
            room.input.player_device_button_unpressed[i][j] = c.released & (1 << j) != 0;
            room.input.player_device_button_pressed_copy[i][j] = c.pressed & (1 << j) != 0;
        }
    }
    room.character_local_player_control();
    room.run(1);
    std::array::from_fn(|i| {
        let c = controls[i]?;
        if !room.is_alive(actors[i]) { return None; }
        Some(Player {
            position: room.place(actors[i]).map(|v| (v * 10.0).round() as i32),
            health: u16::from(room.mem[actors[i].hits()]),
            held_actions: c.held,
            // The one-weapon R2 snapshot field is the observed right hand in this
            // combat test. Future real snapshots must transmit all four action slots.
            equipment: room.mem.item(actors[i].weapon(RIGHT as u32)),
        })
    })
}

fn wire_receive(host: &mut Host, sender: Session, intent: Input) -> Result<(), Reject> {
    let bytes = encode(Message::Input(intent)).expect("valid typed input encodes");
    let Message::Input(decoded) = decode(&bytes).expect("native transport input decodes") else {
        panic!("unexpected wire message type");
    };
    host.receive(sender, decoded)
}

fn wire_accept(client: &mut Client, snapshot: Snapshot) -> Result<(), Reject> {
    let bytes = encode(Message::Snapshot(snapshot)).expect("valid host snapshot encodes");
    let Message::Snapshot(decoded) = decode(&bytes).expect("native transport snapshot decodes") else {
        panic!("unexpected wire message type");
    };
    client.accept(decoded)
}
