// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Headless native campaign proof. The room-fenced packet is only delivered by
//! a trusted simulator; the actual socket, authentication and client world
//! presentation are still disabled.
use super::online_offline_r4::{Client, Compatibility, Host, Input, Intent, LogicalControl, Player, Reject, Session, PROTOCOL};
use super::online_offline_r4::wire::{decode, encode, Message, MAX_MESSAGE_LEN};
use crate::prelude::*;
use crate::world::test_room::TestRoom;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp { room: u16, revision: u64 }

fn stamp(room: &TestRoom) -> Stamp {
    Stamp { room: room.map.map_current_room, revision: room.network.room_revision }
}

fn wrap(at: Stamp, message: Message) -> Vec<u8> {
    let wire = encode(message).unwrap();
    let mut bytes = Vec::with_capacity(14 + wire.len());
    bytes.extend_from_slice(b"SFR1");
    bytes.extend_from_slice(&at.room.to_le_bytes());
    bytes.extend_from_slice(&at.revision.to_le_bytes());
    bytes.extend_from_slice(&wire);
    bytes
}

fn unwrap(bytes: &[u8]) -> Option<(Stamp, Message)> {
    if bytes.len() > 14 + MAX_MESSAGE_LEN || bytes.get(..4)? != b"SFR1" { return None; }
    let at = Stamp {
        room: u16::from_le_bytes(bytes.get(4..6)?.try_into().ok()?),
        revision: u64::from_le_bytes(bytes.get(6..14)?.try_into().ok()?),
    };
    Some((at, decode(bytes.get(14..)?).ok()?))
}

fn receive(host: &mut Host, room: &TestRoom, sender: Session, bytes: &[u8]) -> Result<(), Reject> {
    let Some((at, Message::Input(input))) = unwrap(bytes) else { return Err(Reject::InvalidIntent); };
    if at != stamp(room) { return Err(Reject::Stale); }
    host.receive(sender, input)
}

fn step(host: &mut Host, room: &mut TestRoom, actors: [Character; 2]) {
    host.step_native(|controls: [Option<LogicalControl>; 2]| {
        if let Some(c) = controls[1] {
            let remote = room.network.remote_slots[1].as_mut().unwrap();
            remote.axes = c.axes;
            remote.held = c.held;
        }
        room.character_local_player_control();
        room.run(1);
        std::array::from_fn(|i| {
            let control = controls[i]?;
            assert!(room.is_alive(actors[i]));
            Some(Player {
                position: room.place(actors[i]).map(|v| (v * 10.).round() as i32),
                health: u16::from(room.mem[actors[i].hits()]),
                held_actions: control.held,
                equipment: room.mem.item(actors[i].weapon(0)),
            })
        })
    }).unwrap();
}

fn items(room: &TestRoom, hero: Character) -> [u16; 20] {
    std::array::from_fn(|i| room.mem.item(if i < 16 { hero.item(i as u32) } else { hero.weapon((i - 16) as u32) }))
}

#[test]
fn native_campaign_room_boundary_and_reconnect_keep_same_heroes() {
    let mut room = TestRoom::new();
    let local = room.spawn_player([0., -8.], 0);
    let remote = room.spawn_player([0., 8.], 5);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER, local.number());
    room.input.player_device_controls_active[0] = 1;
    room.reserve_remote_for_test(1, remote);
    room.call("MAPGEN.SETUP", &[]);
    let entrance = room.file("TOWNST0", SDF_FILE_IS_SRF) as i32;
    let cellar = room.file("CELLR000", SDF_FILE_IS_SRF) as i32;
    let from = (0..room.map.num_map_room as i32)
        .find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(entrance)).expect("native cellar stairs");
    let next = (0..5).find_map(|door| {
        let n = room.map_get(from | (door << 16), MAP_ROOM_NEXT_ROOM)?;
        (n >= 0 && n < room.map.num_map_room as i32 && room.map_get(n, MAP_ROOM_SRF) == Some(cellar)).then_some(n)
    }).expect("native adjacent cellar room");
    room.call("MAPGEN.SETCURRENTROOM", &[from]);
    assert_eq!(room.map.map_current_room as i32, from);
    room.mem.set(local.money(), 100);
    room.mem.set(remote.money(), 321);
    room.mem.set(remote.experience(), 32);
    let actors = [local, remote];
    let initial_items = items(&room, remote);
    let compatibility = Compatibility { protocol: PROTOCOL, content_hash: [0x72; 32] };
    let mut host = Host::new(compatibility.content_hash, 7);
    let local_session = host.join(compatibility).unwrap();
    let remote_session = host.join(compatibility).unwrap();
    let mut client = Client::new(compatibility, remote_session);
    let old_stamp = stamp(&room);
    let first = client.input(Intent { x: 1, y: 0, held_actions: 2 }).unwrap();
    receive(&mut host, &room, remote_session, &wrap(old_stamp, Message::Input(first))).unwrap();
    step(&mut host, &mut room, actors);
    let delayed: Input = client.input(Intent { x: 1, y: 0, held_actions: 2 }).unwrap();
    let delayed = wrap(old_stamp, Message::Input(delayed));
    assert!(room.input.player_character_holds[1][1]);
    // Use the actual native door transition, not a simulated room number.
    assert_eq!(room.call("CDOOR.CHANGEROOM", &[next, 0]), 1);
    assert_eq!(room.map.map_current_room as i32, next);
    assert_eq!(stamp(&room).revision, old_stamp.revision + 1);
    assert!(room.remote_actor_valid(1), "remote actor must cross the door");
    assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER + 2), remote.number());
    assert!(room.is_alive(local) && room.is_alive(remote));
    assert_eq!(room.mem.get(remote.money()), 321);
    assert_eq!(items(&room, remote), initial_items);
    assert!(room.mem.get(remote.experience()) >= 32);
    assert_eq!(room.input.player_character_holds[1], [false; 4]);
    assert_eq!(room.input.player_device_xy[1], [0.; 2]);
    host.reset_room_intents();
    assert_eq!(receive(&mut host, &room, remote_session, &delayed), Err(Reject::Stale));
    let fresh = client.input(Intent::default()).unwrap();
    receive(&mut host, &room, remote_session, &wrap(stamp(&room), Message::Input(fresh))).unwrap();
    step(&mut host, &mut room, actors);
    let snapshot = host.snapshot(remote_session).unwrap();
    let (at, Message::Snapshot(decoded)) = unwrap(&wrap(stamp(&room), Message::Snapshot(snapshot))).unwrap() else { panic!("bad snapshot") };
    assert_eq!(at.room as i32, next);
    client.accept(decoded).unwrap();
    // Disconnect is authenticated by the future transport. The proof retains
    // the host's existing hero, creates a new connection generation, not a new hero.
    host.disconnect(remote_session).unwrap();
    room.network_cancel_remote_control(1);
    let resumed = host.join(compatibility).unwrap();
    assert_ne!(resumed, remote_session);
    assert_eq!(receive(&mut host, &room, remote_session, &wrap(stamp(&room), Message::Input(fresh))), Err(Reject::InvalidSession));
    let mut resumed_client = Client::new(compatibility, resumed);
    let fresh = resumed_client.input(Intent::default()).unwrap();
    receive(&mut host, &room, resumed, &wrap(stamp(&room), Message::Input(fresh))).unwrap();
    step(&mut host, &mut room, actors);
    let local_frame = host.snapshot(local_session).unwrap();
    let remote_frame = host.snapshot(resumed).unwrap();
    resumed_client.accept(remote_frame).unwrap();
    assert_eq!(local_frame.players, remote_frame.players);
    assert_eq!(room.mem.get(remote.money()), 321);
    assert_eq!(items(&room, remote), initial_items);
    assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER + 2), remote.number());
    println!("Native room {} -> {}; same remote actor {}, gold {}, room revision {}",
        old_stamp.room, next, remote.number(), room.mem.get(remote.money()), stamp(&room).revision);
}

#[test]
fn room_stamped_packet_rejects_truncation_and_trailing_bytes() {
    let mut host = Host::new([0x72;32], 9);
    let compatibility = Compatibility { protocol: PROTOCOL, content_hash: [0x72;32] };
    let mut client = Client::new(compatibility, host.join(compatibility).unwrap());
    let at = Stamp { room: 17, revision: 3 };
    let message = Message::Input(client.input(Intent::default()).unwrap());
    let bytes = wrap(at, message);
    assert_eq!(unwrap(&bytes), Some((at, message)));
    for length in 0..bytes.len() { assert!(unwrap(&bytes[..length]).is_none()); }
    let mut extra = bytes;
    extra.push(0);
    assert!(unwrap(&extra).is_none());
}
