// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Offline authority contract. No sockets, serialization, game state mutation or dependencies.
//! This tiny simulated arena tests host/client semantics before integrating native gameplay.
#![forbid(unsafe_code)]

pub const PLAYERS: usize = 2;
pub const PROTOCOL: u16 = 1;
const LIMIT: i32 = 1000;
const STEP: i32 = 10;
const MAX_SEQUENCE_JUMP: u64 = 64;
const INPUT_TIMEOUT_TICKS: u64 = 12;
const ACTION_MASK: u8 = 0b1111;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compatibility {
    pub protocol: u16,
    pub content_hash: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Session {
    server_epoch: u64,
    slot: usize,
    generation: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Intent {
    pub x: i8,
    pub y: i8,
    pub held_actions: u8,
}
impl Intent {
    fn valid(self) -> bool {
        (-1..=1).contains(&self.x) && (-1..=1).contains(&self.y)
            && self.held_actions & !ACTION_MASK == 0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    pub compatibility: Compatibility,
    pub session: Session,
    pub sequence: u64,
    pub intent: Intent,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Player {
    pub position: [i32; 2],
    pub held_actions: u8,
    pub health: u16,
    pub equipment: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramePlayer {
    pub generation: u64,
    pub player: Player,
    pub acknowledged_sequence: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub compatibility: Compatibility,
    pub server_epoch: u64,
    pub recipient: Session,
    pub tick: u64,
    pub players: [Option<FramePlayer>; PLAYERS],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    Incompatible,
    InvalidSession,
    Full,
    InvalidIntent,
    Stale,
    SequenceJump,
    Exhausted,
    InvalidSnapshot,
}
#[derive(Clone, Copy, Debug)]
struct Connection {
    session: Session,
    player: Player,
    sequence: u64,
    last_input_tick: u64,
    intent: Intent,
    delivered_held: u8,
}
pub struct Host {
    compatibility: Compatibility,
    epoch: u64,
    tick: u64,
    generation: [u64; PLAYERS],
    slots: [Option<Connection>; PLAYERS],
}
impl Host {
    pub fn new(content_hash: [u8; 32], epoch: u64) -> Self {
        Self {
            compatibility: Compatibility { protocol: PROTOCOL, content_hash },
            epoch,
            tick: 0,
            generation: [0; PLAYERS],
            slots: [None; PLAYERS],
        }
    }

    pub fn join(&mut self, offered: Compatibility) -> Result<Session, Reject> {
        if offered != self.compatibility {
            return Err(Reject::Incompatible);
        }
        let slot = self.slots.iter().position(Option::is_none).ok_or(Reject::Full)?;
        let generation = self.generation[slot].checked_add(1).ok_or(Reject::Exhausted)?;
        self.generation[slot] = generation;
        let session = Session { server_epoch: self.epoch, slot, generation };
        self.slots[slot] = Some(Connection {
            session,
            player: Player { health: 20, ..Player::default() },
            sequence: 0,
            last_input_tick: self.tick,
            intent: Intent::default(),
            delivered_held: 0,
        });
        Ok(session)
    }

    fn connected(&self, session: Session) -> Result<&Connection, Reject> {
        self.slots.get(session.slot).and_then(Option::as_ref)
            .filter(|c| c.session == session).ok_or(Reject::InvalidSession)
    }

    // Identity of the delivery endpoint is supplied by the transport, not by the packet.
    // Here it is a trusted in-memory handle. This is NOT network authentication.
    pub fn receive(&mut self, sender: Session, input: Input) -> Result<(), Reject> {
        if self.compatibility != input.compatibility {
            return Err(Reject::Incompatible);
        }
        if sender != input.session {
            return Err(Reject::InvalidSession);
        }
        let connection = self.connected(sender)?;
        if !input.intent.valid() {
            return Err(Reject::InvalidIntent);
        }
        if input.sequence <= connection.sequence {
            return Err(Reject::Stale);
        }
        if input.sequence - connection.sequence > MAX_SEQUENCE_JUMP {
            return Err(Reject::SequenceJump);
        }
        let c = self.slots[sender.slot].as_mut().ok_or(Reject::InvalidSession)?;
        c.sequence = input.sequence;
        c.intent = input.intent;
        c.last_input_tick = self.tick;
        Ok(())
    }

    // Host only. No client packet can set these values.
    pub fn set_equipment(&mut self, session: Session, item: u16) -> Result<(), Reject> {
        if item > 4095 {
            return Err(Reject::InvalidIntent);
        }
        self.connected(session)?;
        self.slots[session.slot].as_mut().ok_or(Reject::InvalidSession)?.player.equipment = item;
        Ok(())
    }

    pub fn reset_room_intents(&mut self) {
        for connection in self.slots.iter_mut().flatten() {
            connection.intent = Intent::default();
            connection.delivered_held = 0;
        }
    }

    pub fn disconnect(&mut self, session: Session) -> Result<(), Reject> {
        self.connected(session)?;
        self.slots[session.slot] = None;
        Ok(())
    }

    pub fn step(&mut self) -> Result<(), Reject> {
        self.tick = self.tick.checked_add(1).ok_or(Reject::Exhausted)?;
        for c in self.slots.iter_mut().flatten() {
            if self.tick - c.last_input_tick > INPUT_TIMEOUT_TICKS {
                c.intent = Intent::default();
            }
            // A deliberately fictional, bounded test arena. One authoritative update per tick,
            // not per incoming packet. Actual SoulFu movement/collision replaces this logic.
            let distance = if c.intent.x != 0 && c.intent.y != 0 { 7 } else { STEP };
            c.player.position[0] = (c.player.position[0] + i32::from(c.intent.x) * distance).clamp(-LIMIT, LIMIT);
            c.player.position[1] = (c.player.position[1] + i32::from(c.intent.y) * distance).clamp(-LIMIT, LIMIT);
            c.player.held_actions = c.intent.held_actions;
            c.delivered_held = c.intent.held_actions;
        }
        Ok(())
    }

    pub fn snapshot(&self, recipient: Session) -> Result<Snapshot, Reject> {
        self.connected(recipient)?;
        Ok(Snapshot {
            compatibility: self.compatibility,
            server_epoch: self.epoch,
            recipient,
            tick: self.tick,
            players: self.slots.map(|slot| slot.map(|c| FramePlayer {
                generation: c.session.generation,
                player: c.player,
                acknowledged_sequence: c.sequence,
            })),
        })
    }
}

pub struct Client {
    compatibility: Compatibility,
    session: Session,
    sequence: u64,
    latest: Option<Snapshot>,
}
impl Client {
    pub fn new(compatibility: Compatibility, session: Session) -> Self {
        Self { compatibility, session, sequence: 0, latest: None }
    }
    pub fn input(&mut self, intent: Intent) -> Result<Input, Reject> {
        if !intent.valid() { return Err(Reject::InvalidIntent); }
        self.sequence = self.sequence.checked_add(1).ok_or(Reject::Exhausted)?;
        Ok(Input { compatibility: self.compatibility, session: self.session, sequence: self.sequence, intent })
    }
    pub fn accept(&mut self, snapshot: Snapshot) -> Result<(), Reject> {
        if self.compatibility != snapshot.compatibility { return Err(Reject::Incompatible); }
        if self.session != snapshot.recipient || self.session.server_epoch != snapshot.server_epoch {
            return Err(Reject::InvalidSession);
        }
        let own = snapshot.players.get(self.session.slot).and_then(|p| *p)
            .ok_or(Reject::InvalidSnapshot)?;
        if own.generation != self.session.generation || own.acknowledged_sequence > self.sequence {
            return Err(Reject::InvalidSnapshot);
        }
        if let Some(previous) = self.latest {
            if snapshot.tick <= previous.tick { return Err(Reject::Stale); }
            let previous_own = previous.players[self.session.slot].ok_or(Reject::InvalidSnapshot)?;
            if own.acknowledged_sequence < previous_own.acknowledged_sequence {
                return Err(Reject::InvalidSnapshot);
            }
        }
        for frame in snapshot.players.iter().flatten() {
            if frame.generation == 0 || frame.player.equipment > 4095
                || frame.player.position.iter().any(|p| !(-LIMIT..=LIMIT).contains(p))
                || frame.player.held_actions & !ACTION_MASK != 0 {
                return Err(Reject::InvalidSnapshot);
            }
        }
        self.latest = Some(snapshot);
        Ok(())
    }
    pub fn latest(&self) -> Option<&Snapshot> { self.latest.as_ref() }
}

#[cfg(test)]
mod tests {
    use super::*;
    const VERSION: Compatibility = Compatibility { protocol: PROTOCOL, content_hash: [32; 32] };
    fn setup() -> (Host, Session, Session, Client, Client) {
        let mut h = Host::new(VERSION.content_hash, 7);
        let a = h.join(VERSION).unwrap();
        let b = h.join(VERSION).unwrap();
        (h, a, b, Client::new(VERSION, a), Client::new(VERSION, b))
    }
    fn right() -> Intent { Intent { x: 1, y: 0, held_actions: 1 } }

    #[test]
    fn two_players_converge_and_keep_full_item_ids() {
        let (mut host, a, b, mut ca, mut cb) = setup();
        host.set_equipment(b, 4095).unwrap();
        for _ in 0..10 {
            host.receive(a, ca.input(right()).unwrap()).unwrap();
            host.receive(b, cb.input(Intent { x: 0, y: -1, held_actions: 8 }).unwrap()).unwrap();
            host.step().unwrap();
        }
        ca.accept(host.snapshot(a).unwrap()).unwrap();
        cb.accept(host.snapshot(b).unwrap()).unwrap();
        let players = ca.latest().unwrap().players;
        assert_eq!(players, cb.latest().unwrap().players);
        assert_eq!(players[0].unwrap().player.position, [100, 0]);
        assert_eq!(players[1].unwrap().player.position, [0, -100]);
        assert_eq!(players[1].unwrap().player.equipment, 4095);
        assert_eq!(players[1].unwrap().acknowledged_sequence, 10);
    }
    #[test]
    fn rejects_incompatible_clients_and_capacity() {
        let (mut host, _, _, _, _) = setup();
        assert_eq!(host.join(VERSION), Err(Reject::Full));
        assert_eq!(host.join(Compatibility { protocol: 9, ..VERSION }), Err(Reject::Incompatible));
        assert_eq!(host.join(Compatibility { content_hash: [0; 32], ..VERSION }), Err(Reject::Incompatible));
    }
    #[test]
    fn duplicate_out_of_order_and_spam_do_not_move_more() {
        let (mut host, a, _, mut ca, _) = setup();
        let first = ca.input(right()).unwrap();
        let second = ca.input(right()).unwrap();
        host.receive(a, second).unwrap();
        assert_eq!(host.receive(a, first), Err(Reject::Stale));
        assert_eq!(host.receive(a, second), Err(Reject::Stale));
        for _ in 0..20 { host.receive(a, ca.input(right()).unwrap()).unwrap(); }
        assert_eq!(host.receive(a, Input { sequence: 1000, ..second }), Err(Reject::SequenceJump));
        host.step().unwrap();
        assert_eq!(host.snapshot(a).unwrap().players[0].unwrap().player.position, [10, 0]);
    }
    #[test]
    fn session_and_intent_checks() {
        let (mut host, a, b, mut ca, _) = setup();
        let i = ca.input(right()).unwrap();
        assert_eq!(host.receive(b, i), Err(Reject::InvalidSession));
        assert_eq!(host.receive(a, Input { intent: Intent { x: 127, ..right() }, ..i }), Err(Reject::InvalidIntent));
        assert_eq!(host.receive(a, Input { intent: Intent { held_actions: 16, ..right() }, ..i }), Err(Reject::InvalidIntent));
        assert_eq!(host.set_equipment(a, 4096), Err(Reject::InvalidIntent));
        assert_eq!(host.receive(a, Input { compatibility: Compatibility { protocol: 2, ..VERSION }, ..i }), Err(Reject::Incompatible));
        host.receive(a, i).unwrap();
    }
    #[test]
    fn disconnect_and_rejoin_invalidates_old_generation() {
        let (mut host, a, b, mut ca, _) = setup();
        let stale = ca.input(right()).unwrap();
        host.disconnect(a).unwrap();
        assert_eq!(host.snapshot(b).unwrap().players[0], None);
        let replacement = host.join(VERSION).unwrap();
        assert_ne!(a, replacement);
        assert_eq!(host.receive(a, stale), Err(Reject::InvalidSession));
        assert_eq!(host.receive(replacement, stale), Err(Reject::InvalidSession));
        assert_eq!(host.disconnect(a), Err(Reject::InvalidSession));
    }
    #[test]
    fn loss_neutralizes_held_actions_and_stale_movement() {
        let (mut host, a, _, mut ca, _) = setup();
        host.receive(a, ca.input(right()).unwrap()).unwrap();
        for _ in 0..20 { host.step().unwrap(); }
        let p = host.snapshot(a).unwrap().players[0].unwrap().player;
        assert_eq!(p.position, [120, 0]);
        assert_eq!(p.held_actions, 0);
        host.receive(a, ca.input(right()).unwrap()).unwrap();
        host.step().unwrap();
        assert_eq!(host.snapshot(a).unwrap().players[0].unwrap().player.position, [130, 0]);
    }
    #[test]
    fn old_and_wrong_recipient_snapshots_never_replace_state() {
        let (mut host, a, b, mut ca, _) = setup();
        let old = host.snapshot(a).unwrap();
        host.receive(a, ca.input(right()).unwrap()).unwrap();
        host.step().unwrap();
        let now = host.snapshot(a).unwrap();
        ca.accept(now).unwrap();
        assert_eq!(ca.accept(old), Err(Reject::Stale));
        assert_eq!(ca.accept(now), Err(Reject::Stale));
        assert_eq!(ca.accept(host.snapshot(b).unwrap()), Err(Reject::InvalidSession));
        assert_eq!(ca.latest(), Some(&now));
    }
    #[test]
    fn bounded_position_and_malformed_snapshot_rejection() {
        let (mut host, a, _, mut ca, _) = setup();
        for _ in 0..150 {
            host.receive(a, ca.input(right()).unwrap()).unwrap();
            host.step().unwrap();
        }
        let good = host.snapshot(a).unwrap();
        assert_eq!(good.players[0].unwrap().player.position, [LIMIT, 0]);
        let mut bad = good;
        bad.players[0].as_mut().unwrap().player.position[0] = i32::MAX;
        assert_eq!(ca.accept(bad), Err(Reject::InvalidSnapshot));
        ca.accept(good).unwrap();
    }
}

// Logical input for one native simulation tick. The four actions are held-state;
// transitions are emitted only when the sampled state changes at a tick boundary.
// Multiple input samples received between ticks intentionally coalesce; a future
// reliable action event channel must preserve rapid taps that would otherwise vanish.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogicalControl {
    pub axes: [i8; 2],
    pub held: u8,
    pub pressed: u8,
    pub released: u8,
}

impl Host {
    // A single callback applies both logical slots, runs exactly one native tick, and
    // returns authoritative observations. Only the host invokes it. Never call step()
    // as well: that executes the fictional arena instead.
    pub fn step_native(&mut self, simulate: impl FnOnce([Option<LogicalControl>; PLAYERS])
        -> [Option<Player>; PLAYERS]) -> Result<(), Reject> {
        let next_tick = self.tick.checked_add(1).ok_or(Reject::Exhausted)?;
        let controls = self.slots.map(|slot| slot.map(|c| {
            let intent = if next_tick - c.last_input_tick > INPUT_TIMEOUT_TICKS {
                Intent::default()
            } else { c.intent };
            LogicalControl {
                axes: [intent.x, intent.y],
                held: intent.held_actions,
                pressed: intent.held_actions & !c.delivered_held,
                released: c.delivered_held & !intent.held_actions,
            }
        }));
        // The adapter must have installed both characters in the actual host sim.
        // If observation is invalid do not publish, and pause the prototype session.
        // The callback's simulation is not reversible. Its caller must abort on error.
        let observations = simulate(controls);
        for index in 0..PLAYERS {
            match (controls[index], observations[index]) {
                (None, None) => (),
                (Some(input), Some(player)) if player.equipment <= 4095
                    && player.held_actions == input.held
                    && player.position.iter().all(|p| (-LIMIT..=LIMIT).contains(p)) => (),
                _ => return Err(Reject::InvalidSnapshot),
            }
        }
        self.tick = next_tick;
        for index in 0..PLAYERS {
            if let (Some(c), Some(input), Some(player)) =
                (&mut self.slots[index], controls[index], observations[index]) {
                c.delivered_held = input.held;
                c.player = player;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod bridge_tests {
    use super::*;
    #[test]
    fn emits_once_and_neutralizes_remote_hold_on_timeout() {
        let compatibility = Compatibility { protocol: PROTOCOL, content_hash: [4; 32] };
        let mut host = Host::new(compatibility.content_hash, 3);
        let s = host.join(compatibility).unwrap();
        let mut client = Client::new(compatibility, s);
        host.receive(s, client.input(Intent { x:1, y:0, held_actions:2 }).unwrap()).unwrap();
        let mut presses = 0;
        let mut releases = 0;
        let mut callbacks = 0;
        for _ in 0..20 {
            host.step_native(|controls| {
                callbacks += 1;
                let input = controls[0].unwrap();
                presses += input.pressed.count_ones();
                releases += input.released.count_ones();
                [Some(Player { position: [callbacks, 0], health: 80, held_actions: input.held, equipment: 380 }), None]
            }).unwrap();
        }
        assert_eq!((presses, releases, callbacks), (1, 1, 20));
        let snapshot = host.snapshot(s).unwrap();
        client.accept(snapshot).unwrap();
        assert_eq!(client.latest().unwrap().players[0].unwrap().player.health, 80);
    }
}

#[path = "wire.rs"] pub mod wire;
