// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Health accounting for the shared special-encounter HUD. This has no effect on combat,
//! enemy spawning, rewards, doors or save files.

/// A spawn instance, not simply the actor slot that can be reused by another monster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombatantId {
    pub slot: u16,
    pub generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Member {
    id: CombatantId,
    hp: u16,
    max: u16,
    defeated: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaveHealth {
    pub hp: u32,
    pub max: u32,
    pub remaining: usize,
    pub count: usize,
}

impl WaveHealth {
    pub fn fraction(self) -> f32 {
        if self.max == 0 {
            0.0
        } else {
            self.hp as f32 / self.max as f32
        }
    }
}

/// The controller enrolls only the original encounter's combatants. It seals the roster after
/// the final scheduled spawn, so later summons and reused actor slots cannot refill the bar.
#[derive(Clone, Debug, Default)]
pub struct Wave {
    members: Vec<Member>,
    sealed: bool,
}

impl Wave {
    pub fn add(&mut self, id: CombatantId, hp: u16, max: u16) -> bool {
        if self.sealed || max == 0 || self.members.iter().any(|member| member.id == id) {
            return false;
        }
        self.members.push(Member { id, hp: hp.min(max), max, defeated: hp == 0 });
        true
    }

    pub fn seal(&mut self) {
        self.sealed = true;
    }

    pub fn set_hp(&mut self, id: CombatantId, hp: u16) {
        if let Some(member) = self.members.iter_mut().find(|member| member.id == id && !member.defeated) {
            member.hp = hp.min(member.max);
            member.defeated = hp == 0;
        }
    }

    pub fn defeat(&mut self, id: CombatantId) {
        self.set_hp(id, 0);
    }

    /// A HUD appears only once the roster is fixed. A kill contributes zero, never disappears
    /// from the original maximum. A genuine heal on a still-living member can raise its HP.
    pub fn health(&self) -> Option<WaveHealth> {
        if !self.sealed || self.members.is_empty() {
            return None;
        }
        let mut health = WaveHealth::default();
        for member in &self.members {
            health.hp += u32::from(member.hp);
            health.max += u32::from(member.max);
            health.remaining += usize::from(!member.defeated);
            health.count += 1;
        }
        Some(health)
    }

    pub fn ids(&self) -> impl Iterator<Item = CombatantId> + '_ {
        self.members.iter().filter(|member| !member.defeated).map(|member| member.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(slot: u16, generation: u32) -> CombatantId {
        CombatantId { slot, generation }
    }

    #[test]
    fn health_is_hidden_until_all_scheduled_spawns_enrolled() {
        let mut wave = Wave::default();
        assert!(wave.add(actor(1, 1), 10, 10));
        wave.defeat(actor(1, 1));
        assert!(wave.add(actor(2, 1), 30, 30));
        assert!(wave.health().is_none());
        wave.seal();
        assert_eq!(wave.health(), Some(WaveHealth { hp: 30, max: 40, remaining: 1, count: 2 }));
    }

    #[test]
    fn killing_one_never_reduces_denominator_or_enrolls_a_summon() {
        let mut wave = Wave::default();
        let first = actor(1, 1);
        let other = actor(2, 1);
        assert!(wave.add(first, 10, 10));
        assert!(wave.add(other, 30, 30));
        assert!(!wave.add(other, 30, 30));
        wave.seal();
        wave.defeat(first);
        wave.set_hp(other, 15);
        assert!(!wave.add(actor(1, 2), 100, 100));
        wave.set_hp(actor(1, 2), 100);
        wave.set_hp(first, 10);
        let health = wave.health().unwrap();
        assert_eq!(health, WaveHealth { hp: 15, max: 40, remaining: 1, count: 2 });
        assert_eq!(health.fraction(), 0.375);
        wave.set_hp(other, 40);
        assert_eq!(wave.health().unwrap().hp, 30);
        wave.defeat(other);
        assert_eq!(wave.health().unwrap(), WaveHealth { hp: 0, max: 40, remaining: 0, count: 2 });
    }
}

use crate::prelude::*;

/// Exact room contracts. No ordinary room can enroll an enemy merely by being hostile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum RoomKind {
    #[default]
    None,
    Horde,
    Twins,
    Dragon,
    Medusa,
    Warlock,
    Jaguar,
    Guardian,
    Mirage,
    Sarcophagus,
    Siege,
}

#[derive(Default)]
pub struct EncounterHud {
    room: RoomKind,
    generation: Vec<u32>,
    traps: Vec<Ptr>,
    wave: Wave,
    bosses: Vec<(usize, Wave)>,
    number: i32,
    total: i32,
    texts: i32,
}

impl EncounterHud {
    pub fn reset(&mut self) {
        self.room = RoomKind::None;
        self.clear_wave();
    }

    fn clear_wave(&mut self) {
        self.traps.clear();
        self.wave = Wave::default();
        self.bosses.clear();
        self.number = 0;
        self.total = 0;
    }

    fn id(&self, slot: u16) -> CombatantId {
        CombatantId { slot, generation: self.generation.get(slot as usize).copied().unwrap_or(0) }
    }

    pub fn spawned(&mut self, slot: u16) {
        self.destroyed(slot);
        self.generation.resize(MAX_CHARACTER as usize, 0);
        self.generation[slot as usize] = self.generation[slot as usize].wrapping_add(1);
    }

    pub fn destroyed(&mut self, slot: u16) {
        let id = self.id(slot);
        self.wave.defeat(id);
        for (_, boss) in &mut self.bosses {
            boss.defeat(id);
        }
    }

    pub fn swap_slots(&mut self, a: u16, b: u16) {
        self.generation.resize(MAX_CHARACTER as usize, 0);
        self.generation.swap(a as usize, b as usize);
        for member in
            self.wave.members.iter_mut().chain(self.bosses.iter_mut().flat_map(|(_, wave)| wave.members.iter_mut()))
        {
            if member.id.slot == a {
                member.id.slot = b;
            } else if member.id.slot == b {
                member.id.slot = a;
            }
        }
    }

    fn finish_trap(&mut self, ptr: Ptr) {
        if let Some(i) = self.traps.iter().position(|&p| p == ptr) {
            self.traps.swap_remove(i);
            if self.traps.is_empty() {
                self.wave.seal();
            }
        }
    }

    fn living_bosses(&self) -> impl Iterator<Item = (usize, WaveHealth)> + '_ {
        let waiting = self.room == RoomKind::Siege && !self.wave.sealed;
        self.bosses
            .iter()
            .filter_map(move |(label, wave)| wave.health().filter(|h| !waiting && h.remaining > 0).map(|h| (*label, h)))
    }

    // A two-part boss can be enrolled under one label, with both original parts in one roster.
    fn add_boss_group(&mut self, label: usize, members: &[(CombatantId, u16, u16)]) {
        if self.bosses.iter().any(|(name, _)| *name == label) {
            return;
        }
        let mut group = Wave::default();
        for &(id, hp, max) in members {
            group.add(id, hp, max);
        }
        group.seal();
        if group.health().is_some() {
            self.bosses.push((label, group));
            self.bosses.sort_by_key(|(label, _)| *label);
        }
    }
}

impl Game {
    pub fn encounter_enter(&mut self, srf: Ptr) {
        self.encounter.reset();
        for (name, kind) in [
            ("BOSS000", RoomKind::Twins),
            ("UPPERBS0", RoomKind::Dragon),
            ("UPPERBS1", RoomKind::Dragon),
            ("LOWERBS0", RoomKind::Dragon),
            ("MINESBS0", RoomKind::Dragon),
            ("LOWERBS1", RoomKind::Medusa),
            ("UPPERBS2", RoomKind::Warlock),
            ("JUNGBOS0", RoomKind::Jaguar),
            ("JUNGBOS1", RoomKind::Guardian),
            ("DESBOSS0", RoomKind::Mirage),
            ("DESBOSS1", RoomKind::Sarcophagus),
            ("MINESTN0", RoomKind::Siege),
            ("CELLRBS0", RoomKind::Horde),
            ("CELLRBS1", RoomKind::Horde),
            ("SEWERBS0", RoomKind::Horde),
            ("SEWERBS1", RoomKind::Horde),
            ("CAVESBS0", RoomKind::Horde),
            ("CAVESBS1", RoomKind::Horde),
            ("MINESBS1", RoomKind::Horde),
        ] {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
            if index != NULL && self.sdf_index_get_data(index) == srf {
                self.encounter.room = kind;
                break;
            }
        }
        if self.encounter.room == RoomKind::None || self.encounter.room == RoomKind::Siege {
            return;
        }
        let ptrap = self.sdf_find_filetype("PTRAP", SDF_FILE_IS_RUN);
        if ptrap != NULL {
            let run = self.sdf_index_get_data(ptrap);
            for n in 0..MAX_PARTICLE {
                let p = Particle::nth(n as u32);
                if self.object.main_particle_on[n as usize] != 0
                    && self.object.main_particle_script_start[n as usize] == run
                    && matches!(self.mem[p.misc(7)], 0 | 4 | 5 | 7 | 8)
                    && matches!(self.mem[p.team()], TEAM_MONSTER | TEAM_EVIL)
                {
                    self.encounter.traps.push(p.ptr());
                }
            }
        }
        // The trap's own callbacks enroll the released actors, not the dormant room actors.
        for n in 0..MAX_CHARACTER {
            let ch = Character::nth(n as u32);
            if self.mem[ch.room_object()] >= 64 || self.encounter.room == RoomKind::Twins {
                continue;
            }
            // An initial hostile actor is dormant only when an authored spawn trap will reserve it.
            let reserved = self.encounter.traps.iter().filter_map(|&ptr| Particle::from_ptr(ptr)).any(|p| {
                matches!(self.mem[p.misc(7)], 0 | 7 | 8)
                    && self.mem[p.team()] == self.mem[ch.team()]
                    && (self.mem.get(ch.ai_timer()) > 0 || self.mem.get(ch.rider()) < MAX_CHARACTER)
            });
            if !reserved {
                self.encounter_enroll(
                    ch,
                    matches!(self.encounter.room, RoomKind::Horde | RoomKind::Medusa | RoomKind::Warlock),
                );
            }
        }
        if self.encounter.traps.is_empty() {
            self.encounter.wave.seal();
        }
    }

    fn encounter_enroll(&mut self, ch: Character, allow_horde: bool) {
        let slot = ch.number() as u16;
        if self.object.main_character_on[slot as usize] == 0
            || !matches!(self.mem[ch.team()], TEAM_MONSTER | TEAM_EVIL)
            || self.mem.get(ch.owner()) < MAX_CHARACTER
        {
            return;
        }
        let hp = u16::from(self.mem[ch.hits()]);
        let max = u16::from(self.mem[ch.hits_max()]);
        let script = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + u32::from(slot) * 8, 8);
        let label = match (self.encounter.room, script) {
            (RoomKind::Twins, b"CDRAGON\0") => Some(if self.mem[ch.room_object()] == 7 { 3 } else { 4 }),
            (RoomKind::Dragon, b"CDRAGON\0") => Some(5),
            (RoomKind::Medusa, b"CMEDUSA\0") => Some(6),
            (RoomKind::Warlock, b"CWARLOCK") => Some(7),
            (RoomKind::Jaguar, b"CSOVJAG\0") => Some(8),
            (RoomKind::Guardian, b"CJROOTBS") => Some(9),
            (RoomKind::Mirage, b"CDWEAVE\0") => Some(10),
            (RoomKind::Sarcophagus, b"CDTOMB\0\0") => Some(11),
            (RoomKind::Siege, b"CDWBRUTE") => Some(12),
            _ => None,
        };
        let id = self.encounter.id(slot);
        if let Some(label) = label {
            self.encounter.add_boss_group(label, &[(id, hp, max)]);
        } else if allow_horde
            && !matches!(script, b"CBARREL\0" | b"CCRATE\0\0" | b"CSTATUE\0" | b"CCHEST\0\0" | b"CMINIGON")
        {
            self.encounter.wave.add(id, hp, max);
        }
    }

    // ---- what the scripts ask for
    pub fn encounter_set(&mut self, what: i32, number: i32, value: i32) {
        match what {
            0 => {
                if self.encounter.traps.contains(&(number as Ptr)) {
                    if let Some(ch) = Character::from_ptr(value as Ptr) {
                        self.encounter_enroll(
                            ch,
                            matches!(self.encounter.room, RoomKind::Horde | RoomKind::Medusa | RoomKind::Warlock),
                        );
                    }
                }
            }
            1 => self.encounter.finish_trap(number as Ptr),
            2 if self.encounter.room == RoomKind::Siege => {
                self.encounter.clear_wave();
                self.encounter.number = number;
                self.encounter.total = value;
            }
            3 if self.encounter.room == RoomKind::Siege => {
                if let Some(ch) = Character::from_ptr(value as Ptr) {
                    self.encounter_enroll(ch, true);
                }
            }
            4 if self.encounter.room == RoomKind::Siege => self.encounter.wave.seal(),
            5 if self.encounter.room == RoomKind::Siege => self.encounter.clear_wave(),
            6 if matches!(self.encounter.room, RoomKind::Jaguar | RoomKind::Guardian) => {
                if let Some(ch) = Character::from_ptr(value as Ptr) {
                    self.encounter_enroll(ch, false);
                }
            }
            7 => self.encounter.texts = value,
            _ => {}
        }
    }

    #[cfg(test)]
    pub(crate) fn encounter_wave_health(&self) -> Option<WaveHealth> {
        self.encounter.wave.health()
    }

    #[cfg(test)]
    pub(crate) fn encounter_boss_health(&self) -> Vec<(usize, WaveHealth)> {
        self.encounter.living_bosses().collect()
    }

    pub fn encounter_get(&self) -> i32 {
        i32::from(self.encounter.room == RoomKind::Twins && self.encounter.living_bosses().next().is_some())
    }

    pub fn encounter_sync(&mut self) {
        if self.encounter.room == RoomKind::None {
            return;
        }
        let active: Vec<_> =
            self.encounter.wave.ids().chain(self.encounter.bosses.iter().flat_map(|(_, group)| group.ids())).collect();
        for id in active {
            let hp = if self.encounter.id(id.slot) == id && self.object.main_character_on[id.slot as usize] != 0 {
                u16::from(self.mem[Character::nth(u32::from(id.slot)).hits()])
            } else {
                0
            };
            self.encounter.wave.set_hp(id, hp);
            for (_, group) in &mut self.encounter.bosses {
                group.set_hp(id, hp);
            }
        }
    }

    fn encounter_window(&mut self, name: &str) -> Option<Window> {
        let script = self.sdf_find_filetype(name, SDF_FILE_IS_RUN);
        if script == NULL {
            return None;
        }
        Window::from_ptr(self.find_window(self.sdf_index_get_data(script), MAX_CHARACTER as i32))
    }

    fn encounter_minimap_position(&mut self, window: Option<Window>, x: f32, y: f32) {
        if let Some(window) = window {
            self.mem.set(window.x(), x);
            self.mem.set(window.y(), y);
        }
    }

    pub fn encounter_draw(&mut self) {
        self.encounter_sync();
        self.enter_window_view(None);
        let width = self.display.virtual_x;
        let minimap = self.encounter_window("WMINIMAP");
        // The solo map stays at the corner even when no encounter is active.
        // Keep the original shared/split view layout for local co-op.
        let solo = !self.split.is_on()
            && (0..MAX_LOCAL_PLAYER as u32)
                .filter(|&player| self.mem.u16(LOCAL_PLAYER_CHARACTER + player * 2) < MAX_CHARACTER)
                .count()
                == 1;
        let scale = self.script.script_window_scale;
        let message_y = self.encounter_window("WMESSAGE").map(|w| self.mem.get(w.y()));
        let test_y = self.encounter_window("WTEST").map(|w| self.mem.get(w.y()));
        let (map_x, map_y) = if solo {
            solo_minimap_anchor(width, scale, message_y)
        } else {
            (width * 0.5, 0.0)
        };
        self.encounter_minimap_position(minimap, map_x, map_y);
        if !self.engine.play_game_active || self.menu.is_open() {
            return;
        }
        let tinker = self.sdf_find_filetype("WTINKER", SDF_FILE_IS_RUN);
        if tinker != NULL && self.find_window(self.sdf_index_get_data(tinker), MAX_CHARACTER as i32) != NULL {
            return;
        }
        let horde = self.encounter.wave.health().filter(|h| h.remaining > 0);
        let bosses: Vec<_> = self.encounter.living_bosses().collect();
        if horde.is_none() && bosses.is_empty() {
            return;
        }
        if self.encounter.texts == 0 {
            let index = self.sdf_find_filetype("ENCHUD", SDF_FILE_IS_RUN);
            if index == NULL {
                return;
            }
            self.fast_run_script(self.sdf_index_get_data(index), FAST_FUNCTION_REFRESH, NULL);
        }
        let unit = self.display.virtual_y / 720.0;
        let (offset, map_x, map_y) = if solo {
            (
                solo_encounter_offset(width, unit, scale, message_y, test_y, minimap.is_some(), bosses.len() == 2),
                map_x,
                map_y,
            )
        } else {
            encounter_layout(width, unit, scale, message_y, test_y, minimap.is_some(), bosses.len() == 2)
        };
        self.encounter_minimap_position(minimap, map_x, map_y);
        let text = |game: &Game, i: usize| game.mem.cstr(game.language_text(game.encounter.texts + i as i32)).to_vec();
        if let Some(health) = horde {
            let mut title = text(self, 0);
            if self.encounter.total > 0 {
                title.extend_from_slice(b" - ");
                title.extend(text(self, 1));
                title.extend(format!(" {}/{}", self.encounter.number, self.encounter.total).into_bytes());
            }
            let mut subtitle = format!("{} ", health.remaining).into_bytes();
            subtitle.extend(text(self, 2));
            self.encounter_bar(width * 0.5, unit, offset, 460.0, &title, &subtitle, health, true);
        } else {
            let twin = bosses.len() == 2;
            for (i, (label, health)) in bosses.into_iter().enumerate() {
                let center = width * 0.5 + if twin { (i as f32 - 0.5) * 340.0 * unit } else { 0.0 };
                self.encounter_bar(
                    center,
                    unit,
                    offset,
                    if twin { 303.0 } else { 460.0 },
                    &text(self, label),
                    &[],
                    health,
                    false,
                );
            }
        }
    }

    fn encounter_bar(
        &mut self,
        center: f32,
        u: f32,
        offset: f32,
        width: f32,
        title: &[u8],
        subtitle: &[u8],
        health: WaveHealth,
        horde: bool,
    ) {
        let half = width * u * 0.5;
        let top = 13.0 * u + offset;
        let bottom = if horde { 85.0 * u } else { 65.0 * u } + offset;
        let index = self.sdf_find_filetype("=WHLBAND", SDF_FILE_IS_RGB);
        if index != NULL {
            display_texture_on();
            self.display_color(WHITE);
            display_pick_texture(self.mem.u32(self.sdf_index_get_data(index) + 2));
            let cap = 47.0 * u;
            let frame_half = half + 9.0 * u;
            let xs = [center - frame_half, center - frame_half + cap, center + frame_half - cap, center + frame_half];
            let us = [0.0, 0.12, 0.88, 1.0];
            for i in 0..3 {
                display_start_fan();
                for (x, y, s, t) in [
                    (xs[i], top, us[i], 0.0),
                    (xs[i + 1], top, us[i + 1], 0.0),
                    (xs[i + 1], bottom, us[i + 1], 1.0),
                    (xs[i], bottom, us[i], 1.0),
                ] {
                    display_texpos_xy(s, t);
                    display_vertex_xy(x, y);
                }
                display_end();
            }
        }
        let pad = if horde { 65.0 * u } else { 47.0 * u };
        let l = center - half + pad;
        let r = center + half - pad;
        let y = 41.0 * u + offset;
        let b = 58.0 * u + offset;
        let statbar = self.sdf_find_filetype("STATBAR", SDF_FILE_IS_RGB);
        if statbar != NULL {
            self.display_color(WHITE);
            display_pick_texture(self.mem.u32(self.sdf_index_get_data(statbar) + 2));
            display_start_fan();
            for (x, y, s, t) in [(l, y, 0.0, 0.0), (r, y, 1.0, 0.0), (r, b, 1.0, 1.0), (l, b, 0.0, 1.0)] {
                display_texpos_xy(s, t);
                display_vertex_xy(x, y);
            }
            display_end();
        }
        display_texture_off();
        if statbar == NULL {
            self.display_rectangle([205, 190, 156, 255], [l, y, r, b]);
        }
        self.display_rectangle([46, 27, 20, 255], [l + u, y + u, r - u, b - u]);
        let fill = l + u + (r - l - 2.0 * u) * health.fraction();
        if fill > l + u {
            self.display_rectangle(
                if horde { [232, 168, 26, 255] } else { [224, 0, 0, 255] },
                [l + u, y + u, fill, b - u],
            );
        }
        if horde {
            // Divisions mark the original roster; the separate count is the live enemy count.
            let segments = health.count.min(24);
            for i in 1..segments {
                let x = l + (r - l) * i as f32 / segments as f32;
                if x < fill {
                    self.display_rectangle([65, 42, 18, 255], [x - 0.5 * u, y + u, x + 0.5 * u, b - u]);
                }
            }
        }
        display_texture_on();
        display_pick_texture(self.display.texture_ascii);
        self.display_color(WHITE);
        let scale = 15.0 * u;
        let title_scale = scale.min((r - l) / title.len().max(1) as f32);
        self.display_string(title, center - title.len() as f32 * title_scale * 0.5, 20.0 * u + offset, title_scale);
        if !subtitle.is_empty() {
            let scale = 12.0 * u;
            self.display_string(subtitle, center - subtitle.len() as f32 * scale * 0.5, 64.0 * u + offset, scale);
        }
    }
}
/// WMINIMAP's atlas frame extends +/-4.9 letters horizontally and -0.4/+9.4
/// vertically from its native window anchor. WMESSAGE's expanded map tool
/// (WindowImage at 5.75, height 3.0) is to its right and must remain clickable.
/// Keep the panel just inside the right edge and immediately below that icon.
fn solo_minimap_anchor(width: f32, scale: f32, message_y: Option<f32>) -> (f32, f32) {
    let icon_bottom = message_y.map_or(0.0, |y| (y + 8.75 * scale).max(0.0));
    (width - 5.65 * scale, icon_bottom + 1.15 * scale)
}

/// Avoid the actual atlas footprint, including its decorative edges, without
/// moving the minimap when a boss appears. Only the shared encounter bar moves
/// down a row at narrow resolutions or unusually large interface scales.
fn solo_encounter_offset(
    width: f32,
    unit: f32,
    scale: f32,
    message_y: Option<f32>,
    test_y: Option<f32>,
    map: bool,
    twin: bool,
) -> f32 {
    let gap = scale * 0.5;
    let message_bottom = message_y.map_or(0.0, |y| (y + scale * 7.3).max(0.0));
    let test_bottom = test_y.map_or(0.0, |y| (y + scale * 1.5).max(0.0));
    let mut top = (13.0 * unit).max(message_bottom.max(test_bottom) + gap);
    let (map_x, map_y) = solo_minimap_anchor(width, scale, message_y);
    let bar_right = width * 0.5 + if twin { 330.5 * unit } else { 239.0 * unit };
    let bar_height = if twin { 52.0 * unit } else { 72.0 * unit };
    if map
        && map_x - 4.9 * scale < bar_right + gap
        && top < map_y + 9.4 * scale + gap
        && top + bar_height + gap > map_y - 0.4 * scale
    {
        top = map_y + 9.4 * scale + gap;
    }
    (top - 13.0 * unit).max(0.0)
}
/// Place the encounter and the map in separate lanes below the animated message panel.
fn encounter_layout(
    width: f32,
    unit: f32,
    scale: f32,
    message_y: Option<f32>,
    test_y: Option<f32>,
    map: bool,
    twin: bool,
) -> (f32, f32, f32) {
    let gap = scale * 0.5;
    let message_bottom = message_y.map_or(0.0, |y| (y + scale * 7.3).max(0.0));
    let test_bottom = test_y.map_or(0.0, |y| (y + scale * 1.5).max(0.0));
    let reserved = message_bottom.max(test_bottom);
    let map_x = width - scale * 5.0;
    let map_y = reserved + gap;
    let bar_right = width * 0.5 + if twin { 330.5 * unit } else { 239.0 * unit };
    // At narrow resolutions or unusually large UI scales, use a second row.
    let bar_top = if map && map_x - 4.5 * scale < bar_right + gap {
        map_y + 9.0 * scale + gap
    } else {
        reserved + gap
    };
    ((bar_top - 13.0 * unit).max(0.0), map_x, map_y)
}

#[cfg(test)]
mod layout_tests {
    use super::{encounter_layout, solo_encounter_offset, solo_minimap_anchor};

    #[test]
    fn solo_minimap_corner_uses_native_virtual_resolution_and_full_atlas_bounds() {
        // Native display.rs fixes whole-screen virtual height at 300, scaling x by aspect.
        for (pixel_width, pixel_height) in [(1024, 768), (1280, 720), (1920, 1080), (2560, 1080), (3440, 1440)] {
            let width = pixel_width as f32 * 300.0 / pixel_height as f32;
            let u = 300.0 / 720.0;
            for scale in [4.0, 6.0, 8.0, 10.0] {
                for message_y in [None, Some(-999.0), Some(-33.75), Some(-16.0), Some(4.5)] {
                    let (x, y) = solo_minimap_anchor(width, scale, message_y);
                    let [left, top, right, bottom] =
                        [x - 4.9 * scale, y - 0.4 * scale, x + 4.9 * scale, y + 9.4 * scale];
                    let icon_bottom = message_y.map_or(0.0, |m| (m + 8.75 * scale).max(0.0));
                    assert!(left > width * 0.5 && right < width && bottom < 300.0);
                    assert!(top >= icon_bottom + 0.74 * scale);
                    assert!((width - right - 0.75 * scale).abs() < 0.001);
                    for twin in [false, true] {
                        for test_y in [None, Some(38.0)] {
                            let dy = solo_encounter_offset(width, u, scale, message_y, test_y, true, twin);
                            let bar_top = 13.0 * u + dy;
                            let bar_right = width * 0.5 + if twin { 330.5 * u } else { 239.0 * u };
                            let bar_bottom = bar_top + if twin { 52.0 * u } else { 72.0 * u };
                            let reserved = message_y.map_or(0.0, |m| (m + 7.3 * scale).max(0.0))
                                .max(test_y.map_or(0.0, |t| (t + 1.5 * scale).max(0.0)));
                            assert!(bar_top >= reserved);
                            assert!(left > bar_right || bar_top > bottom || bar_bottom < top);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn map_and_encounter_never_overlap_message_or_test_label() {
        for (width, scale) in [(533.0, 6.0), (400.0, 6.0), (400.0, 10.0), (300.0, 10.0)] {
            for twin in [false, true] {
                for y in [-999.0, -33.75, -16.0, 4.5] {
                    let u = 300.0 / 720.0;
                    let (dy, mx, my) = encounter_layout(width, u, scale, Some(y), Some(38.0), true, twin);
                    let bar_top = 13.0 * u + dy;
                    let bar_right = width * 0.5 + if twin { 330.5 * u } else { 239.0 * u };
                    let reserved = (y + 7.3 * scale).max(38.0 + 1.5 * scale);
                    assert!(bar_top >= reserved);
                    assert!(my >= reserved);
                    assert!(mx - 4.5 * scale >= bar_right || bar_top >= my + 9.0 * scale);
                    assert!(mx + 4.5 * scale <= width);
                }
            }
        }
    }
}

#[cfg(test)]
mod native {
    use super::*;
    use crate::world::test_room::TestRoom;

    #[test]
    fn actual_minimap_window_keeps_solo_corner_and_legacy_shared_anchor() {
        let mut room = TestRoom::new();
        room.engine.play_game_active = false; // layout still updates, without drawing GL encounter bars
        room.display.virtual_y = 300.0;
        room.script.script_window_scale = 6.0;
        let script = room.file("WMINIMAP", SDF_FILE_IS_RUN);
        let map = Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, 1.0, script, 65535)).unwrap();
        let message_script = room.file("WMESSAGE", SDF_FILE_IS_RUN);
        let message = Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, 1.0, message_script, 65535)).unwrap();
        room.mem.set(message.y(), -16.0);
        for count in [1, 2, 4, 1] {
            for player in 0..MAX_LOCAL_PLAYER as u32 {
                room.mem.set_u16(
                    LOCAL_PLAYER_CHARACTER + 2 * player,
                    if player < count { player as u16 } else { 65535 },
                );
            }
            for width in [400.0, 300.0 * 16.0 / 9.0, 300.0 * 21.0 / 9.0] {
                room.display.virtual_x = width;
                room.encounter_draw();
                let expected = if count == 1 {
                    solo_minimap_anchor(width, 6.0, Some(-16.0))
                } else {
                    (width * 0.5, 0.0)
                };
                assert_eq!((room.mem.get(map.x()), room.mem.get(map.y())), expected);
            }
        }
    }
    #[test]
    fn original_cellar_horde_denominator_survives_death_and_slot_reuse() {
        let mut room = TestRoom::new();
        let srf = room.file("CELLRBS0", SDF_FILE_IS_SRF);
        let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
        room.spawn_player([0.0, 0.0], 0);
        room.map_enter_room(srf, walls, -1);
        room.encounter_sync();
        let initial = room.encounter.wave.health().expect("actual Cellar rat horde");
        assert!(initial.count >= 2 && initial.max > 0);
        let id = room.encounter.wave.ids().next().unwrap();
        let rat = Character::nth(u32::from(id.slot));
        let hp = u32::from(room.mem[rat.hits()]);
        room.obj_destroy(rat.ptr());
        let reused = room.spawn("CRAT", [0.0, 0.0], TEAM_MONSTER, 0);
        room.encounter_sync();
        let updated = room.encounter.wave.health().unwrap();
        assert_eq!(updated.max, initial.max);
        assert_eq!(updated.remaining + 1, initial.remaining);
        assert_eq!(updated.hp + hp, initial.hp);
        assert!(room.encounter.wave.ids().all(|id| id.slot != reused.number()));
        let ordinary = room.file("ARENA000", SDF_FILE_IS_SRF);
        room.map_enter_room(ordinary, walls, -1);
        assert!(room.encounter.wave.health().is_none());
    }

    #[test]
    fn original_cellar_spawn_and_barrel_traps_release_the_roster() {
        let mut room = TestRoom::new();
        let srf = room.file("CELLRBS1", SDF_FILE_IS_SRF);
        let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
        let player = room.spawn_player([0.0, 0.0], 0);
        room.map_enter_room(srf, walls, -1);
        assert!(room.encounter.wave.health().is_none(), "roster not sealed before trap activation");
        let traps = room.particles("PTRAP");
        assert!(!traps.is_empty());
        for trap in traps {
            let x = room.mem.get(trap.x());
            let y = room.mem.get(trap.y());
            let z = room.room_heightmap_height(room.common.roombuffer, x, y);
            for _ in 0..240 {
                room.mem.set_floats(player.ptr(), &[x, y, z, x, y]);
                room.mem.set(player.floor_z(), z);
                room.mem.set(player.invincible_timer(), 600);
                room.run(1);
            }
        }
        room.encounter_sync();
        let health = room.encounter.wave.health().expect("original native PTRAP roster sealed");
        assert!(health.count >= 2 && health.max > 0);
    }

    #[test]
    fn desert_bosses_have_explicit_independent_contracts() {
        let mut room = TestRoom::new();
        let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
        room.spawn_player([0.0, 0.0], 0);
        for (arena, label) in [("DESBOSS0", 10), ("DESBOSS1", 11)] {
            let srf = room.file(arena, SDF_FILE_IS_SRF);
            room.map_enter_room(srf, walls, -1);
            room.encounter_sync();
            let bars = room.encounter_boss_health();
            assert_eq!(bars.len(), 1, "{arena}");
            assert_eq!(bars[0].0, label);
            assert!(bars[0].1.hp > 0);
        }
    }

    #[test]
    fn two_part_boss_counts_as_one_bar() {
        let mut hud = EncounterHud::default();
        hud.spawned(1);
        hud.spawned(2);
        hud.add_boss_group(13, &[(hud.id(1), 20, 20), (hud.id(2), 30, 30)]);
        hud.destroyed(1);
        let bars: Vec<_> = hud.living_bosses().collect();
        assert_eq!(bars, [(13, WaveHealth { hp: 30, max: 50, remaining: 1, count: 2 })]);
    }

    #[test]
    fn spawn_generation_and_slot_swap_do_not_reenroll() {
        let mut hud = EncounterHud::default();
        hud.spawned(1);
        let first = hud.id(1);
        hud.wave.add(first, 10, 10);
        hud.destroyed(1);
        hud.spawned(1);
        let replacement = hud.id(1);
        assert_ne!(first, replacement);
        hud.wave.add(replacement, 30, 30);
        hud.swap_slots(1, 2);
        hud.wave.seal();
        hud.wave.set_hp(hud.id(2), 15);
        assert_eq!(hud.wave.health().unwrap(), WaveHealth { hp: 15, max: 40, remaining: 1, count: 2 });
    }
}
#[cfg(test)]
#[test]
#[ignore = "native screenshot evidence of actual Cellar horde in shared and split views"]
fn encounter_native_horde_shared_and_split_capture() {
    use crate::graphics::camera::Camera;
    use crate::world::test_room::TestRoom;
    let mut room = TestRoom::new();
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/encounter-native");
    std::fs::create_dir_all(&output).unwrap();
    let inputs = output.join("horde-inputs.txt");
    let frames = output.join("horde-frames.txt");
    std::fs::write(&inputs, "seed 17\n999 end\n").unwrap();
    playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    room.engine.play_game_active = true;
    assert!(room.display_setup((1280, 720), false));
    room.display_load_all_textures();
    playtest::stop_recording_for_benchmark();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    let player = room.spawn_player([0.0, 0.0], 0);
    let srf = room.file("CELLRBS0", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.map_enter_room(srf, walls, -1);
    room.call("MAPGEN.TEXTURESET", &[srf as i32, 0, 0]);
    room.encounter_sync();
    let before = room.encounter.wave.health().unwrap();
    let members: Vec<_> = room.encounter.wave.ids().collect();
    let target = Character::nth(u32::from(members[4].slot));
    let [x, y] = room.place(target);
    let z = room.mem.get(target.z());
    for id in members.iter().take(3) {
        room.obj_destroy(Character::nth(u32::from(id.slot)).ptr());
    }
    let camera =
        Camera { turn: [12000, 12000], turn_add: [0; 2], distance: 30., wanted_distance: 30., target: [x, y, z + 2.] };
    let player_place = [x + 3.0, y];
    let floor = room.room_heightmap_height(room.common.roombuffer, player_place[0], player_place[1]);
    room.mem.set_floats(player.ptr(), &[player_place[0], player_place[1], floor, player_place[0], player_place[1]]);
    room.mem.set(player.floor_z(), floor);
    let status = room.file("WSTATUS", SDF_FILE_IS_RUN);
    let status_x = room.display.virtual_x * 0.5;
    let status_y = 300.0 - 3.0 * room.script.script_window_scale;
    let mut statuses = vec![Window::from_ptr(room.obj_spawn(WINDOW, status_x, status_y, 0.0, status, 65535)).unwrap()];
    for n in 1..=4 {
        if n > 1 {
            let c = room.spawn("CPLAYER", [player_place[0] + n as f32, player_place[1]], TEAM_GOOD, 0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * (n - 1) as u32, c.number());
            room.input.player_device_type[n - 1] = PLAYER_DEVICE_JOYSTICK_1;
            statuses
                .push(Window::from_ptr(room.obj_spawn(WINDOW, 0.0, status_y, (n - 1) as f32, status, 65535)).unwrap());
        }
        if n == 3 {
            continue;
        }
        for split in [false, true] {
            if split && n == 1 {
                continue;
            }
            room.split.is_wanted = split;
            room.set_shared_camera(&camera);
            room.split_update();
            assert_eq!(room.split.is_on(), split);
            let width = room.display.virtual_x;
            for (i, w) in statuses.iter().enumerate() {
                room.mem.set(w.x(), width * (i as f32 + 0.5) / n as f32);
            }
            for _ in 0..2 {
                room.character_bone_frame_all();
                gl::skip(false);
                room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 40, 35]);
                display_zbuffer_write_on();
                room.display_clear_buffers();
                if split {
                    room.draw_views();
                } else {
                    room.display_look_from(&camera);
                    display_texture_off();
                    display_blend_off();
                    display_shade_off();
                    display_zbuffer_on();
                    display_cull_on();
                    room.draw_world();
                }
                room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
                display_zbuffer_off();
                display_texture_on();
                display_blend_trans();
                display_cull_on();
                room.encounter_draw();
                room.windows_update();
            }
            assert_eq!(room.encounter.wave.health().unwrap().max, before.max);
            assert_eq!(room.encounter.wave.health().unwrap().remaining + 3, before.remaining);
            playtest::drawing::save_picture(
                output.join(format!("horde-{n}-{}.bmp", if split { "split" } else { "shared" })).to_str().unwrap(),
            )
            .unwrap();
        }
    }
}
