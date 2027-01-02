// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Host-side native input boundary. Remote players receive world-relative
//! validated intent, never the host's keyboard, mouse or gamepad.
//! No listener, lobby or authentication is activated here.

use crate::prelude::*;
use crate::ui::encounter::CombatantId;

#[derive(Clone, Copy, Debug)]
pub(super) struct RemoteSlot {
    pub(super) actor: CombatantId,
    pub(super) axes: [i8; 2],pub(super) wheel_aim:[i8;2],pub(super) pointer_mode:u8,pub(super) pointer:[i16;2],
    pub(super) held: u8,
    pub(super) pulse:u8,
    delivered: u8,
    pub(super) invalidated: bool,
}

impl Game {
    /// Test-only assignment until the host lobby can authorize a slot.
    #[cfg(test)]
    pub(crate) fn reserve_remote_for_test(&mut self, player: usize, actor: Character) {self.network_reserve_actor(player,actor);}
    pub(super) fn network_reserve_actor(&mut self,player:usize,actor:Character){
        self.mem.set_u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2, actor.number());
        self.input.player_device_type[player] = PLAYER_DEVICE_NONE;
        self.input.player_device_controls_active[player] = 0;
        self.network.remote_slots[player] = Some(RemoteSlot {
            actor: self.encounter.id(actor.number()),
            axes: [0; 2],wheel_aim:[0;2],pointer_mode:0,pointer:[0;2],
            held: 0,
            pulse:0,
            delivered: 0,
            invalidated: false,
        });
    }

    /// A swap can replace an actor at the same index with another spawn of the
    /// same generation. Fail closed until the authority explicitly rebinds it.
    pub(crate) fn invalidate_remote_actor(&mut self, actor: u16) {
        for slot in self.network.remote_slots.iter_mut().flatten() {
            if slot.actor.slot == actor {
                slot.invalidated = true;
            }
        }
    }

    pub(crate) fn remote_actor_valid(&self, player: usize) -> bool {
        let Some(slot) = self.network.remote_slots.get(player).and_then(Option::as_ref) else {
            return false;
        };
        let actor = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
        !slot.invalidated && actor < MAX_CHARACTER
            && self.object.main_character_on[actor as usize] != 0
            && self.encounter.id(actor) == slot.actor
    }

    /// Cancel a remote hold without invoking release-triggered combat or crafting.
    pub(crate) fn network_cancel_remote_control(&mut self, player: usize) {
        if !self.network.has_remote_slot(player) { return; }
        if let Some(gate)=self.network.input_gates[player].as_mut(){gate.cancel();}
        let valid = self.remote_actor_valid(player);
        let held = std::mem::take(&mut self.input.player_character_holds[player]);
        if valid {
            let actor = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
            self.cancel_mouse_gesture(Character::nth(actor as u32), held);
        }
        let slot = self.network.remote_slots[player].as_mut().unwrap();
        slot.axes = [0; 2];slot.wheel_aim=[0;2];slot.pointer_mode=0;slot.pointer=[0;2];
        slot.held = 0;
        slot.pulse = 0;
        slot.delivered = 0;
        self.input.player_device_xy[player] = [0.; 2];
        self.input.player_device_button_pressed[player] = [false; 4];
        self.input.player_device_button_unpressed[player] = [false; 4];
        self.input.player_device_button_pressed_copy[player] = [false; 4];
    }

    /// Even reentering the same map establishes a new command boundary.
    /// No local-only session changes behavior.
    pub(crate) fn network_room_boundary(&mut self) {
        self.network.world_outbox = None;self.network.remote_shop=None;
        if self.network.entity_ids.is_none() && !self.network.remote_slots.iter().any(Option::is_some) { return; }
        for player in 0..MAX_LOCAL_PLAYER as usize {
            self.network_cancel_remote_control(player);
        }
        if let Some(next) = self.network.room_revision.checked_add(1) {
            self.network.room_revision = next;
        } else {
            for slot in self.network.remote_slots.iter_mut().flatten() { slot.invalidated = true; }
        }
    }

    /// None = local; Some(false) = stale actor; Some(true) = remote input ready.
    pub(crate) fn effective_mouse_profile(&self,player:usize)->bool{
        if let Some(slot)=self.network.remote_slots.get(player).and_then(Option::as_ref){
            return self.remote_actor_valid(player)&&slot.pointer_mode!=0;
        }
        self.input.mouse_keyboard_profile[player]
    }
    pub(crate) fn network_remote_pointer(&self,player:usize)->Option<[f32;2]>{
        use crate::world::room::{ROOM_HEIGHTMAP_SIZE,ROOM_HEIGHTMAP_PRECISION,ROOM_PIT_LOW_LEVEL};
        if !self.remote_actor_valid(player)||self.common.roombuffer==NULL{return None;}
        let slot=self.network.remote_slots[player].as_ref()?;
        if slot.pointer_mode!=1{return None;}
        let [x,y]=slot.pointer.map(|v|f32::from(v)/100.);
        let half=ROOM_HEIGHTMAP_SIZE as f32/(2.*ROOM_HEIGHTMAP_PRECISION);
        if x.abs()>=half-1.||y.abs()>=half-1.{return None;}
        let z=self.room_heightmap_height(self.common.roombuffer,x,y);
        (z.is_finite()&&(ROOM_PIT_LOW_LEVEL..79.9).contains(&z)).then_some([x,y])
    }
    pub(crate) fn network_remote_wheel_aim(&self,player:usize)->Option<[f32;2]>{
        if !self.remote_actor_valid(player){return None;}
        self.network.remote_slots[player].as_ref().map(|s|s.wheel_aim.map(|v|f32::from(v)/100.))
    }
    pub(crate) fn network_remote_control(&mut self, player: usize) -> Option<bool> {
        if self.network.input_gates.get(player).and_then(Option::as_ref).is_some_and(|g|g.expired(self.engine.main_game_frame)){
            self.network_cancel_remote_control(player);
        }
        let slot = self.network.remote_slots.get_mut(player)?.as_mut()?;
        let actor = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
        if slot.invalidated || actor >= MAX_CHARACTER || self.object.main_character_on[actor as usize] == 0
            || self.encounter.id(actor) != slot.actor {
            self.input.player_device_xy[player] = [0.; 2];
            self.input.player_device_button_pressed[player] = [false; 4];
            self.input.player_device_button_unpressed[player] = [false; 4];
            self.input.player_device_button_pressed_copy[player] = [false; 4];
            self.input.player_character_holds[player] = [false; 4];
            return Some(false);
        }
        let held=(slot.held|std::mem::take(&mut slot.pulse))&15;
        let pressed = held & !slot.delivered;
        let released = slot.delivered & !held;
        slot.delivered = held;
        self.input.player_device_xy[player] = slot.axes.map(|v| f32::from(v.clamp(-1, 1)));
        for button in 0..4 {
            self.input.player_device_button_pressed[player][button] = pressed & (1 << button) != 0;
            self.input.player_device_button_unpressed[player][button] = released & (1 << button) != 0;
            self.input.player_device_button_pressed_copy[player][button] = pressed & (1 << button) != 0;
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::online_offline_r4::{Client, Compatibility, Host, Intent, Player, Reject, PROTOCOL};
    use crate::network::online_offline_r4::wire::{decode, encode, Message};
    use crate::world::test_room::TestRoom;

    #[test]
    fn remote_native_input_is_independent_of_host_devices_and_camera() {
        let compatibility = Compatibility { protocol: PROTOCOL, content_hash: [0x51; 32] };
        let mut host = Host::new(compatibility.content_hash, 5);
        let local_session = host.join(compatibility).unwrap();
        let remote_session = host.join(compatibility).unwrap();
        let mut client = Client::new(compatibility, remote_session);
        let mut room = TestRoom::new();
        let local = room.spawn_player([-12., -8.], 0);
        let remote = room.spawn_player([12., 8.], 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER, local.number());
        room.reserve_remote_for_test(1, remote);
        room.display.map_side_xy = [0., 1.];
        room.input.player_device_controls_active[0] = 1;
        room.input.player_device_button[0][PLAYER_DEVICE_BUTTON_MOVE_RIGHT] = SCANCODE_D as u16;
        room.input.key_down[SCANCODE_D] = true;
        room.input.joystick_position_xy[0][0] = -1.;
        assert!(!room.set_player_device(1, PLAYER_DEVICE_TYPE, i32::from(PLAYER_DEVICE_KEYBOARD)));
        let start = [room.place(local), room.place(remote)];
        let mut original_packet = None;
        for tick in 0..36 {
            if tick < 20 {
                let packet = client.input(Intent { x: 1, y: 0, held_actions: 2 }).unwrap();
                if tick == 0 { original_packet = Some(packet); }
                let wire = encode(Message::Input(packet)).unwrap();
                let Message::Input(decoded) = decode(&wire).unwrap() else { panic!("wrong message") };
                host.receive(remote_session, decoded).unwrap();
                assert_eq!(host.receive(local_session, decoded), Err(Reject::InvalidSession));
            }
            room.input_update();
            host.step_native(|controls| {
                let c = controls[1].unwrap();
                let slot = room.network.remote_slots[1].as_mut().unwrap();
                slot.axes = c.axes;
                slot.held = c.held;
                room.character_local_player_control();
                room.run(1);
                [Some(Player {
                    position: room.place(local).map(|v| (v * 10.).round() as i32),
                    ..Player::default()
                }), Some(Player {
                    position: room.place(remote).map(|v| (v * 10.).round() as i32),
                    health: u16::from(room.mem[remote.hits()]),
                    equipment: room.mem.item(remote.weapon(0)),
                    held_actions: c.held,
                })]
            }).unwrap();
            assert_eq!(room.input.player_device_type[1], PLAYER_DEVICE_NONE);
            if tick == 2 { assert!(room.input.player_character_holds[1][1]); }
        }
        let end = [room.place(local), room.place(remote)];
        println!("Local/remote start {start:?}; end {end:?}");
        assert!(end[0][1] > start[0][1] + 0.5, "host keyboard must still work");
        assert!(end[1][0] > start[1][0] + 0.5, "remote world axis must work");
        assert_eq!(room.input.player_device_xy[1], [0.; 2]);
        assert!(!room.input.player_character_holds[1][1]);
        assert_eq!(host.receive(remote_session, original_packet.unwrap()), Err(Reject::Stale));
        client.accept(host.snapshot(remote_session).unwrap()).unwrap();
        assert_eq!(client.latest().unwrap().players[1].unwrap().player.held_actions, 0);
    }

    #[test]
    fn remote_native_input_never_controls_a_reused_actor_slot() {
        let mut room = TestRoom::new();
        let remote = room.spawn_player([8., 8.], 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER, MAX_CHARACTER);
        room.reserve_remote_for_test(1, remote);
        let slot = room.network.remote_slots[1].as_mut().unwrap();
        slot.axes = [1, 0];
        slot.held = 15;
        room.encounter.spawned(remote.number());
        let before = (room.mem.get(remote.goto_x()), room.mem.get(remote.goto_y()));
        room.character_local_player_control();
        assert_eq!((room.mem.get(remote.goto_x()), room.mem.get(remote.goto_y())), before);
        assert_eq!(room.input.player_character_holds[1], [false; 4]);
        assert_eq!(room.input.player_device_xy[1], [0.; 2]);
        assert_eq!(room.network_remote_control(1), Some(false));
    }

    #[test]
    fn remote_native_input_rejects_same_generation_actor_swap() {
        let mut room = TestRoom::new();
        let remote = room.spawn_player([8., 8.], 0);
        let other = room.spawn_player([-8., 8.], 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER, MAX_CHARACTER);
        room.reserve_remote_for_test(1, remote);
        room.network.remote_slots[1].as_mut().unwrap().held = 15;
        room.character_swap(remote.number() as i32, other.number() as i32);
        assert_eq!(room.network_remote_control(1), Some(false));
        assert_eq!(room.input.player_device_button_pressed[1], [false; 4]);
    }

    #[test]
    fn remote_campaign_slot_has_native_hero_experience_and_difficulty_count() {
        use crate::world::experience::{EXPERIENCE_GET_NEEDED, EXPERIENCE_GIVE};
        let mut room = TestRoom::new();
        let local = room.spawn_player([-12., -8.], 0);
        let remote = room.spawn_player([12., 8.], 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER, local.number());
        room.reserve_remote_for_test(1, remote);
        assert_eq!(room.input.player_device_type[1], PLAYER_DEVICE_NONE);
        assert!(room.is_local_player(remote.number() as i32));
        assert_eq!(room.call("GENERIC.NUMLOCALPLAYER", &[]), 2);
        for actor in [local, remote] {
            room.mem[actor.level()] = 1;
            room.mem[actor.intelligence()] = 10;
            room.mem.set(actor.experience(), 0);
            assert_eq!(room.give_experience(actor.number() as i32, EXPERIENCE_GET_NEEDED, 0, false), 200);
            room.give_experience(actor.number() as i32, EXPERIENCE_GIVE, 50, false);
            assert_eq!(room.mem.get(actor.experience()), 45);
        }
        room.invalidate_remote_actor(remote.number());
        assert!(!room.is_local_player(remote.number() as i32));
        assert_eq!(room.call("GENERIC.NUMLOCALPLAYER", &[]), 1);
    }

    #[test]
    fn remote_campaign_slot_collects_real_coin_exactly_once() {
        let mut room = TestRoom::new();
        room.set_water(WATER_TYPE_WATER, -50.);
        let local = room.spawn_player([0., -20.], 0);
        let remote = room.spawn_player([8., 0.], 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER, local.number());
        room.reserve_remote_for_test(1, remote);
        room.mem.set(local.money(), 100);
        room.mem.set(remote.money(), 500);
        let z = room.room_heightmap_height(room.common.roombuffer, 0., 0.);
        room.call_with_floats("PCOIN.EFFECT", &[1], &[0., 0., z]);
        for _ in 0..600 {
            room.play(1);
            if room.particles("PCOIN").iter().all(|p| room.mem.get(p.flags()) & PART_CHAR_COLLISION_ON != 0) { break; }
        }
        assert_eq!(room.particles("PCOIN").len(), 1);
        for _ in 0..300 {
            let Some(p) = room.particles("PCOIN").first().copied() else { break; };
            let [x, y] = room.place(remote);
            let delta = [room.mem.get(p.x()) - x, room.mem.get(p.y()) - y];
            room.network.remote_slots[1].as_mut().unwrap().axes =
                delta.map(|v| if v > 0.15 { 1 } else if v < -0.15 { -1 } else { 0 });
            room.play(1);
        }
        assert!(room.particles("PCOIN").is_empty(), "native collision must collect the coin");
        assert_eq!(room.mem.get(remote.money()), 501);
        assert_eq!(room.mem.get(local.money()), 100);
        room.network.remote_slots[1].as_mut().unwrap().axes = [0; 2];
        room.play(30);
        assert_eq!(room.mem.get(remote.money()), 501, "no second credit");
    }
}