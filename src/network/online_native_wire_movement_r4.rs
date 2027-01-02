// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

use super::online_offline_r4::{Client, Compatibility, Host, Intent, LogicalControl, Player, Reject, PLAYERS, PROTOCOL};
use super::online_offline_r4::{Input, Session, Snapshot};
use super::online_offline_r4::wire::{encode, decode, Message};
use crate::prelude::*;
use crate::world::test_room::TestRoom;

#[test]
fn online_native_wire_r4_two_cplayers_movement() {
    let compatibility = Compatibility { protocol: PROTOCOL, content_hash: [0x42; 32] };
    let mut host = Host::new(compatibility.content_hash, 1);
    let sessions = [host.join(compatibility).unwrap(), host.join(compatibility).unwrap()];
    let mut clients = sessions.map(|s| Client::new(compatibility, s));

    let mut room = TestRoom::new();
    let a = room.spawn_player([-12.0, -8.0], 0);
    let b = room.spawn_player([12.0, 8.0], 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER, a.number());
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, b.number());
    let actors = [a, b];
    room.display.map_side_xy = [1.0, 0.0];
    // Both slots use the native local-control pipeline in this headless fixture,
    // not actual local device events. Real remote slots will need independent UI/camera.
    room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
    for i in 0..PLAYERS {
        room.input.player_device_controls_active[i] = 1;
    }
    let initial = actors.map(|c| room.place(c));
    for _ in 0..36 {
        for i in 0..PLAYERS {
            let x = if i == 0 { 1 } else { -1 };
            let packet = clients[i].input(Intent { x, y: 0, held_actions: 0 }).unwrap();
            wire_receive(&mut host, sessions[i], packet).unwrap();
        }
        host.step_native(|controls| native_step(&mut room, actors, controls)).unwrap();
        for i in 0..PLAYERS {
            wire_accept(&mut clients[i], host.snapshot(sessions[i]).unwrap()).unwrap();
        }
    }
    let positions = actors.map(|c| room.place(c));
    assert!(positions[0][0] > initial[0][0] + 0.2, "P1 did not move: {positions:?}");
    assert!(positions[1][0] < initial[1][0] - 0.2, "P2 did not move: {positions:?}");
    let p = clients[0].latest().unwrap().players;
    assert_eq!(p, clients[1].latest().unwrap().players);
    for i in 0..PLAYERS {
        assert_eq!(p[i].unwrap().player.position, positions[i].map(|v| (v * 10.0).round() as i32));
    }
    println!("Native start {initial:?}; end {positions:?}");
}

// Headless arena only: caller owns/spawns the two characters and never reassigns slots.
// The adapter reads actual memory only after one native physics tick.
fn native_step(room: &mut TestRoom, actors: [Character; PLAYERS], controls: [Option<LogicalControl>; PLAYERS])
    -> [Option<Player>; PLAYERS] {
    for i in 0..PLAYERS {
        let c = controls[i].expect("both test clients stay connected");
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
            equipment: room.mem.item(actors[i].weapon(0)),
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
