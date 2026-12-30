// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! A campaign's completed waves of the siege of the dwarven fortress.
//!
//! Only a whole wave is committed. Retreating or losing the party starts the
//! unfinished wave again, without paying the rewards for completed waves twice.

pub const WAVES: u8 = 5;
pub const LIFT_READY: u8 = 84;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DwarfSiege {
    completed: u8,
    lift: u8,
    warning: u8,
    victory: Option<u8>,
}

impl DwarfSiege {
    pub fn stage(&self) -> i32 {
        i32::from(self.completed)
    }

    /// Only the next completed wave is accepted.
    pub fn advance(&mut self, completed: i32) -> bool {
        if self.completed < WAVES && completed == i32::from(self.completed) + 1 {
            self.completed += 1;
            self.warning = 2;
            true
        } else {
            false
        }
    }

    /// The lift only animates in the room where the final wave was won.
    pub fn lift(&self) -> i32 {
        i32::from(self.lift)
    }

    pub fn move_lift(&mut self, tick: i32) -> bool {
        if self.completed != WAVES {
            return false;
        }
        if tick == -1 {
            // A completed city loaded or re-entered has already raised its lift.
            self.lift = LIFT_READY;
            return true;
        }
        if self.lift < LIFT_READY && tick == i32::from(self.lift) + 1 {
            self.lift += 1;
            return true;
        }
        false
    }

    /// The victory presentation only exists in the room; no save bytes change.
    pub fn victory_clock(&self) -> i32 {
        self.victory.map_or(-1, i32::from)
    }

    pub fn move_victory(&mut self, tick: i32) -> bool {
        if tick == -1 {
            self.victory = None;
            return true;
        }
        if self.completed != WAVES || !(0..=100).contains(&tick) {
            return false;
        }
        if tick == self.victory_clock() + 1 {
            self.victory = Some(tick as u8);
            return true;
        }
        false
    }

    /// The warning and the guard's retreat happen only once per campaign.
    pub fn warning(&self) -> i32 {
        i32::from(self.warning)
    }

    pub fn advance_warning(&mut self, next: i32) -> bool {
        if self.completed == 0 && self.warning < 2 && next == i32::from(self.warning) + 1 {
            self.warning += 1;
            true
        } else {
            false
        }
    }

    // Keep the existing one-byte SIEG payload. Legacy completed waves already
    // imply that the guard is safe; only stage zero needs two new values.
    pub fn saved(&self) -> u8 {
        if self.completed == 0 {
            self.warning << 6
        } else {
            self.completed
        }
    }

    pub fn from_saved(value: u8) -> Self {
        match value {
            1..=WAVES => {
                Self { completed: value, lift: if value == WAVES { LIFT_READY } else { 0 }, warning: 2, victory: None }
            }
            64 | 128 => Self { completed: 0, lift: 0, warning: value >> 6, victory: None },
            _ => Self::default(),
        }
    }
}

impl crate::game::Game {
    /// The Hall has a shallow decorative entrance under a roof. The heightmap
    /// contains only its roof, not the walkable recess below. Only the retreating
    /// sentinel may use this actual doorway; it is not a passage for adventurers.
    pub fn dwarf_sentinel_hall_floor(&mut self, ch: crate::prelude::Character, x: f32, y: f32) -> Option<f32> {
        use crate::prelude::*;
        if self.map.dwarf_siege.warning() != 1
            || self.mem[ch.ai_state()] < 4
            || self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8) != b"CDWSENT\0"
        {
            return None;
        }
        let current = self.map_get(0, MAP_ROOM_CURRENT)?;
        let rotation = self.map_get(current, MAP_ROOM_ROTATION)? as u16;
        let angle = rotation as f32 * std::f32::consts::TAU / 65536.0;
        let (s, c) = angle.sin_cos();
        let local_x = x * c + y * s;
        let local_y = -x * s + y * c;
        if (33.0..=35.8).contains(&local_x) && local_y.abs() < 2.0 {
            Some(-14.27)
        } else {
            None
        }
    }

    /// Only an emerging resident may walk below the shop's shallow door roof.
    /// Four authored recesses are allowed, with the ordinary floor everywhere else.
    pub fn dwarf_resident_shop_floor(&mut self, ch: crate::prelude::Character, x: f32, y: f32) -> Option<f32> {
        use crate::prelude::*;
        if self.map.dwarf_siege.stage() != i32::from(WAVES)
            || self.mem[ch.ai_state()] != 21
            || self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8) != b"CDWFTOWN"
        {
            return None;
        }
        let current = self.map_get(0, MAP_ROOM_CURRENT)?;
        let rotation = self.map_get(current, MAP_ROOM_ROTATION)? as u16;
        let angle = rotation as f32 * std::f32::consts::TAU / 65536.0;
        let (s, c) = angle.sin_cos();
        let lx = x * c + y * s;
        let ly = -x * s + y * c;
        let left = (-18.4..=-14.7).contains(&lx) && ((ly - 27.8).abs() < 2.5 || (ly + 29.5).abs() < 2.5);
        let right = (24.7..=28.4).contains(&lx) && ((ly - 28.95).abs() < 2.5 || (ly + 29.5).abs() < 2.5);
        (left || right).then_some(-14.273)
    }

    /// A save made in the former town has the original CCHEST actors, but the
    /// new room mesh is already loaded. Upgrade only its unopened rewards and
    /// supply any absent lift parts. Existing player records are left alone.
    pub fn repair_dwarf_siege_loaded(&mut self) -> bool {
        use crate::prelude::*;
        let Some(current) = self.map_get(0, MAP_ROOM_CURRENT) else { return false };
        let city = self.sdf_find_filetype("MINESTN0", SDF_FILE_IS_SRF);
        if city == NULL || self.map_get(current, MAP_ROOM_SRF) != Some(self.sdf_index_get_data(city) as i32) {
            return false;
        }
        let chest_index = self.sdf_find_filetype("CDWCHST", SDF_FILE_IS_RUN);
        let lift_index = self.sdf_find_filetype("CDWLIFT", SDF_FILE_IS_RUN);
        if chest_index == NULL || lift_index == NULL {
            return false;
        }
        let chest_script = self.sdf_index_get_data(chest_index);
        let lift_script = self.sdf_index_get_data(lift_index);
        let old_object = self.script.current_object_data;
        let old_item = self.script.current_object_item;
        let old_team = self.object.global_spawn_team;
        let old_subtype = self.object.global_spawn_subtype;
        let mut parts = [false; 3];
        for i in 0..MAX_CHARACTER as u32 {
            if self.object.main_character_on[i as usize] == 0 {
                continue;
            }
            let ch = Character::nth(i);
            let script_name = MAIN_CHARACTER_SCRIPT_NAME + i * 8;
            let name = self.mem.slice(script_name, 8);
            if name == b"CDWLIFT\0" {
                let part = (self.mem[ch.equip_colors(0)] >> 6) as usize;
                if part < 3 {
                    parts[part] = true;
                }
            } else if name == b"CCHEST\0\0" && self.mem[ch.equip_colors(0)] >> 6 == 3 && self.mem[ch.hits()] > 0 {
                let color = self.mem[ch.equip_colors(0)];
                let object = self.mem[ch.room_object()];
                self.object.main_character_script_start[i as usize] = chest_script;
                self.mem.slice_mut(script_name, 8).copy_from_slice(b"CDWCHST\0");
                self.fast_run_script(chest_script, FAST_FUNCTION_SPAWN, ch.ptr());
                self.mem[ch.equip_colors(0)] = color;
                self.mem[ch.room_object()] = object;
            }
        }
        let rotation = self.map_get(current, MAP_ROOM_ROTATION).unwrap_or_default() as u16;
        let angle = rotation as f32 * std::f32::consts::TAU / 65536.0;
        let (s, c) = angle.sin_cos();
        let x = -0.421875 * c - 0.56640625 * s;
        let y = -0.421875 * s + 0.56640625 * c;
        let z = self.room_heightmap_height(self.common.roombuffer, x, y);
        for (part, exists) in parts.into_iter().enumerate() {
            if exists {
                continue;
            }
            self.object.global_spawn_team = TEAM_NEUTRAL;
            self.object.global_spawn_subtype = (part as u8) << 6;
            let child = self.obj_spawn(CHARACTER, x, y, z, lift_script, MAX_CHARACTER);
            if let Some(ch) = Character::from_ptr(child) {
                self.mem.set(ch.spin(), rotation.wrapping_add(16384));
            }
        }
        self.object.global_spawn_team = old_team;
        self.object.global_spawn_subtype = old_subtype;
        self.script.current_object_data = old_object;
        self.script.current_object_item = old_item;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warning_is_monotonic_and_uses_the_existing_save_byte() {
        let mut s = DwarfSiege::default();
        assert!(!s.advance_warning(2));
        assert!(s.advance_warning(1));
        assert_eq!(s.saved(), 64);
        assert!(!s.advance_warning(1));
        assert_eq!(DwarfSiege::from_saved(64), s);
        assert!(s.advance_warning(2));
        assert_eq!(s.saved(), 128);
        assert!(!s.advance_warning(2));
        assert_eq!(DwarfSiege::from_saved(128), s);
        assert!(s.advance(1));
        assert_eq!(s.saved(), 1);
        assert_eq!(DwarfSiege::from_saved(1).warning(), 2);
        assert_eq!(DwarfSiege::from_saved(255), DwarfSiege::default());
    }

    #[test]
    fn victory_is_transient_and_never_changes_the_saved_wave() {
        let mut siege = DwarfSiege::default();
        assert!(!siege.move_victory(0));
        for wave in 1..=i32::from(WAVES) {
            assert!(siege.advance(wave));
        }
        assert!(siege.move_victory(0));
        assert!(!siege.move_victory(2));
        assert!(siege.move_victory(1));
        assert_eq!(siege.saved(), WAVES);
        assert_eq!(DwarfSiege::from_saved(siege.saved()).victory_clock(), -1);
        assert!(siege.move_victory(-1));
        assert_eq!(siege.victory_clock(), -1);
    }

    #[test]
    fn waves_cannot_be_skipped_repeated_or_reversed() {
        let mut siege = DwarfSiege::default();
        assert!(!siege.advance(2));
        for wave in 1..=i32::from(WAVES) {
            assert!(siege.advance(wave));
            assert!(!siege.advance(wave));
            assert!(!siege.advance(wave - 1));
            assert_eq!(siege.stage(), wave);
            assert_eq!(DwarfSiege::from_saved(siege.saved()).stage(), siege.stage());
        }
        assert!(!siege.advance(6));
        assert_eq!(siege.lift(), 0);
        assert!(!siege.move_lift(2));
        for tick in 1..=i32::from(LIFT_READY) {
            assert!(siege.move_lift(tick));
        }
        assert!(!siege.move_lift(85));
        assert_eq!(DwarfSiege::from_saved(siege.saved()).lift(), i32::from(LIFT_READY));
        assert_eq!(DwarfSiege::from_saved(255), DwarfSiege::default());
    }
}

impl crate::game::Game {
    /// A siege actor must route around the three-foot prize-lift rim instead of
    /// relying on the native nearest-waypoint shortcut. Keep the original graph
    /// and test the room heightmap against the actual actor's width.
    pub(super) fn dwarf_siege_findpath(
        &mut self,
        data: crate::prelude::Ptr,
        from_xy: crate::prelude::Ptr,
        to_xy: crate::prelude::Ptr,
        write_xy: crate::prelude::Ptr,
        ch: crate::prelude::Character,
    ) -> Option<bool> {
        use crate::prelude::*;
        if data != self.common.roombuffer
            || self.map.dwarf_siege.stage() == i32::from(WAVES)
            || self.map.dwarf_siege.warning() != 2
            || self.mem[ch.team()] != TEAM_MONSTER
            || self.mem.get(ch.experience_given()) != 0
            || self.mem[ch.other_flags()] & OTHER_FLAG_NO_HEARTS as u8 == 0
        {
            return None;
        }
        let city = self.sdf_find_filetype("MINESTN0", SDF_FILE_IS_SRF);
        if city == NULL || self.map_get(0, MAP_ROOM_CURRENT).and_then(|room| {
            self.map_get(room, MAP_ROOM_SRF)
        }) != Some(self.sdf_index_get_data(city) as i32) {
            return None;
        }
        let from = self.mem.floats::<2>(from_xy);
        let target = self.mem.floats::<2>(to_xy);
        let radius = self.mem.get(ch.box_size()).clamp(1.0, 4.0);
        let distance = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let can_walk = |a: [f32; 2], b: [f32; 2]| self.dwarf_siege_clear_route(data, a, b, radius);
        if can_walk(from, target) {
            self.mem.set_floats(write_xy, &target);
            return Some(true);
        }

        let ways = data + self.mem.u32(data + SRF_WAYPOINT_OFFSET);
        let count = self.mem[ways] as usize;
        // The verified fortress has 21 waypoints. Do not allocate or index an
        // unexpected large/corrupt graph on a live combat frame.
        if count == 0 || count > 64 {
            return None;
        }
        let points: Vec<[f32; 2]> = (0..count)
            .map(|i| self.mem.floats(ways + 2 + 8 * i as u32))
            .collect();
        let table = ways + 2 + 8 * count as u32;
        let mut costs = vec![f32::INFINITY; count];
        let mut first = vec![None; count];
        let mut done = vec![false; count];
        for (i, &point) in points.iter().enumerate() {
            if can_walk(from, point) {
                costs[i] = distance(from, point);
                first[i] = (costs[i] > 1.25).then_some(point);
            }
        }

        // The existing next-hop table provides the authored links. Only use links
        // that are clear for this actor, not the center of a smaller player.
        for _ in 0..count {
            let Some(i) = (0..count).filter(|&i| !done[i] && costs[i].is_finite())
                .min_by(|&a, &b| costs[a].total_cmp(&costs[b])) else { break; };
            done[i] = true;
            for j in 0..count {
                if i == j || done[j] || self.mem[table + (i * count + j) as u32] as usize != j {
                    continue;
                }
                let cost = costs[i] + distance(points[i], points[j]);
                if cost < costs[j] && can_walk(points[i], points[j]) {
                    costs[j] = cost;
                    first[j] = first[i].or(Some(points[j]));
                }
            }
        }

        // If the target stands on an elevated surface, chase to a reachable side
        // rather than continue running into its wall. Exact reachable targets still
        // dominate the score. Offset alternatives are within ordinary melee range.
        let mut goals = vec![target];
        for r in [radius + 1.5, radius + 3.0] {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                goals.push([target[0] + r * a.cos(), target[1] + r * a.sin()]);
            }
        }
        let mut best = None;
        let mut score = f32::INFINITY;
        for goal in goals {
            let penalty = distance(goal, target) * 24.0;
            let direct = distance(from, goal) + penalty;
            if direct < score && can_walk(from, goal) {
                score = direct;
                best = Some(goal);
            }
            for i in 0..count {
                let value = costs[i] + distance(points[i], goal) + penalty;
                if value < score && can_walk(points[i], goal) {
                    score = value;
                    best = first[i].or(Some(goal));
                }
            }
        }
        // The party can deliberately retreat onto inaccessible architecture. In
        // that case stay at the closest reachable waypoint, never teleport past it.
        if best.is_none() {
            if let Some(i) = (0..count).filter(|&i| costs[i].is_finite())
                .min_by(|&a, &b| {
                    (costs[a] + distance(points[a], target) * 24.0)
                        .total_cmp(&(costs[b] + distance(points[b], target) * 24.0))
                }) {
                best = first[i].or(Some(points[i]));
            }
        }
        self.mem.set_floats(write_xy, &best.unwrap_or(from));
        Some(best.is_some())
    }

    /// No collision override; merely query the same quarter-foot native height
    /// map sampled by character movement. Rails (under 1 ft) remain traversable,
    /// but a 3 ft raised platform or a roof cannot be treated like flat floor.
    pub(super) fn dwarf_siege_clear_route(
        &self,
        data: crate::prelude::Ptr,
        a: [f32; 2],
        b: [f32; 2],
        radius: f32,
    ) -> bool {
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        if !length.is_finite() || length > 150.0 {
            return false;
        }
        // The center's original circular stone rim is a 3 ft climb, now
        // physically divided into a bevel and a one-foot riser. Evaluate its
        // actual supported footprint, not the center alone: native movement
        // climbs using the highest of the sixteen perimeter collision samples.
        let near_lift = |p: [f32; 2]| p[0].hypot(p[1]) <= 12.5;
        let segment_near_lift = {
            let d = [b[0] - a[0], b[1] - a[1]];
            let t = (-(a[0] * d[0] + a[1] * d[1]) / (length * length).max(0.001)).clamp(0.0, 1.0);
            near_lift([a[0] + t * d[0], a[1] + t * d[1]])
        };
        let spacing = if segment_near_lift { 0.25 } else { 0.65 };
        let steps = (length / spacing).ceil().max(1.0) as usize;
        let sample = |p: [f32; 2]| {
            let center = self.room_heightmap_height(data, p[0], p[1]);
            let mut high = center;
            let mut blocked = 0;
            for i in 0..16 {
                let t = i as f32 * std::f32::consts::TAU / 16.0;
                let floor = self.room_heightmap_height(data, p[0] + radius * t.cos(), p[1] + radius * t.sin());
                high = high.max(floor);
                blocked += usize::from(floor > center + 1.65);
            }
            (center, high, blocked)
        };
        let (mut previous, mut high, mut blocked) = sample(a);
        if !previous.is_finite() || previous.abs() > 39.0 || high.abs() > 39.0 {
            return false;
        }
        let mut last = a;
        for i in 1..=steps {
            let f = i as f32 / steps as f32;
            let p = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
            let (center, raised, touches) = sample(p);
            if !center.is_finite() || center.abs() > 39.0 || raised.abs() > 39.0 {
                return false;
            }
            if near_lift(last) && near_lift(p)
                && high - previous <= 3.20 && raised - center <= 3.20
            {
                // A continuous rim ascent is legal only if the supported
                // height advances by less than the actual native climb limit.
                // High walls/roofs cannot use this scoped support rule.
                if raised > high + super::character_update::CLIMB_HEIGHT - 0.05
                    || raised < high - 2.75 || center < previous - 2.75
                {
                    return false;
                }
            } else {
                if center > previous + 1.65 || center < previous - 2.75 {
                    return false;
                }
                if raised > previous + 1.65 {
                    // A unit already grazing a raised obstacle may still back out.
                    // Never accept a route onto it or deeper into the obstruction.
                    if blocked == 0 || touches > blocked || raised > high + 0.05 || center > previous + 0.5 {
                        return false;
                    }
                }
            }
            previous = center;
            high = raised;
            blocked = touches;
            last = p;
        }
        blocked == 0 || (near_lift(b) && high - previous <= 3.20)
    }
}
