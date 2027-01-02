// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Finding somebody to attack or to follow, and aiming at them.

use crate::prelude::*;

const AUTOAIM_TARGET: i32 = 3;
const AUTOAIM_CRUNCH: i32 = 4;
const AUTOAIM_CRUNCH_BALLISTIC: u8 = 5;
// Opt-in only: WTMOBS passes this bit for fresh hostile detection.
// All other scripts and remembered/damage aggro keep their former policy.
const ACQUIRE_TOWER_TERRAIN_SIGHT: i32 = 256;
// Opt-in Hollow decision: no ordinary proximity fallback when threat is absent.
const ACQUIRE_COOP_BOSS_THREAT: i32 = 512;

impl Game {
    fn tower_target_line(&self, from: Character, to: Character) -> bool {
        let a:[f32;3]=self.mem.get(from.position());
        let b:[f32;3]=self.mem.get(to.position());
        let length=(b[X]-a[X]).hypot(b[Y]-a[Y]);
        let steps=(length*2.0).ceil().clamp(1.0,130.0) as usize;
        for i in 1..steps {
            let t=i as f32/steps as f32;
            let [x,y,z]=std::array::from_fn(|axis|a[axis]+(b[axis]-a[axis])*t);
            if self.room_heightmap_height(self.common.roombuffer,x,y)>z+1.45{return false;}
        }
        true
    }

    /// Finds the best target for the current object, a character or a particle...  `flags` are the ACQUIRE_
    /// things, and with a `script` it's only for the characters of that kind.  Returns `MAX_CHARACTER` if
    /// there's nobody.
    pub fn acquire_target(&mut self, flags: i32, script: Ptr, radius: f32) -> u16 {
        let wants = |flag: i32| flags & flag != 0;
        let object = self.current_object();
        let object_team = self.mem[object.team()];
        if wants(ACQUIRE_SEE_ENEMY) && self.current_character().is_some_and(|ch|self.hubbin_distracted(ch)) {return MAX_CHARACTER;}

        if wants(ACQUIRE_COOP_BOSS_THREAT) {
            return self.current_character().and_then(|ch|self.coop_boss_threat_target(ch,radius))
                .unwrap_or(MAX_CHARACTER);
        }

        let sticky = self
            .current_character()
            .filter(|_| script == NULL && wants(ACQUIRE_SEE_ENEMY) && wants(ACQUIRE_STANDING_ONLY));
        if let Some(ch) = sticky {
            if let Some(target) = self.aggro_target(ch, radius) {
                return target;
            }
        }
        // Opposite-bank bridge threats are within the same connected room,
        // but the centipede's 30ft radius might not reach the other bank.
        // Only the real bridge route can authorize an expanded detection.
        let bridge=self.current_character().filter(|&ch|radius>=22.0 && script==NULL
            && wants(ACQUIRE_TOWER_TERRAIN_SIGHT) && wants(ACQUIRE_SEE_ENEMY)
            && self.forest_bridge_hunter_rotation(ch).is_some());
        let bridge_radius=if bridge.is_some(){radius.max(46.0)}else{radius};
        let mut best = MAX_CHARACTER;
        let mut best_distance = bridge_radius * bridge_radius; // Square'd actually...
        for i in 0..MAX_CHARACTER {
            // Is this character on, and is it the right kind?
            if self.object.main_character_on[i as usize] == 0
                || (script != NULL && self.character_family_script(i) != script)
            {
                continue;
            }
            let target = Character::nth(i as u32);
            let team = self.mem[target.team()];
            if matches!(object_team,TEAM_MONSTER|TEAM_EVIL) && self.hubbin_hidden(target) {continue;}
            if !((team == TEAM_NEUTRAL && wants(ACQUIRE_SEE_NEUTRAL))
                || (team > TEAM_NEUTRAL && team != object_team && wants(ACQUIRE_SEE_ENEMY))
                || (team == object_team && wants(ACQUIRE_SEE_FRIENDLY)))
            {
                continue;
            }

            // Let's check for some other miscellaneous stuff...
            let action = self.mem[target.action()];
            let target_flags = self.mem.get(target.flags());
            let is_solid = target_flags & CHAR_NO_COLLISION == 0;
            let is_mimic = self.mem[target.virtue_flags()] & VIRTUE_FLAG_STILL_HIDE != 0 && action == ACTION_STAND;
            let is_open_mount = target_flags & CHAR_CAN_BE_MOUNTED != 0
                && self.mem.get(target.petrify_timer()) == 0
                && self.mem[target.default_action()] != ACTION_KNOCK_OUT
                && self.mem.get(target.rider()) >= MAX_CHARACTER;
            let is_standing = !(ACTION_KNOCK_OUT_BEGIN..=ACTION_KNOCK_OUT_END).contains(&action);
            if action == ACTION_RIDE
                || self.mem.get(target.invincible_timer()) >= 1000
                || !(is_solid || wants(ACQUIRE_IGNORE_COLLISION))
                || (is_mimic && !wants(ACQUIRE_SEE_INVISIBLE))
                || (!is_open_mount && wants(ACQUIRE_OPEN_MOUNT_ONLY))
                || (!is_standing && wants(ACQUIRE_STANDING_ONLY))
            {
                continue;
            }

            // Looks like a valid character, but is it in front of us (or can we see behind us)?
            let x = self.mem.get(target.x()) - self.mem.get(object.x());
            let y = self.mem.get(target.y()) - self.mem.get(object.y());
            let is_seen = if let Some(ch) = self.current_character() {
                // We're dealing with a character, so do a dot product with our matrix...  Also make sure we
                // don't return our own mount or ourself...
                let in_front = x * self.mem.get(ch.front_x()) + y * self.mem.get(ch.front_y()) > 0.0;
                (in_front || wants(ACQUIRE_SEE_BEHIND)) && i != self.mem.get(ch.mount()) && target != ch
            } else {
                // We're dealing with a particle, so dot with our velocity vector...
                let in_front = x * self.mem.get(object.velocity_x()) + y * self.mem.get(object.velocity_y()) > 0.0;
                in_front || wants(ACQUIRE_SEE_BEHIND)
            };
            if !is_seen {
                continue;
            }
            let mut farthest = bridge_radius * bridge_radius;
            if self.shape_visible_alpha(target) <= 100 && !wants(ACQUIRE_SEE_INVISIBLE) {
                // Our target is invisible, and we can't see 'em...  But we can still smell 'em at close range...
                farthest = farthest.min(15.0 * 15.0);
            }
            let mut distance = x * x + y * y;
            if distance < farthest {
                let line_blocked=wants(ACQUIRE_TOWER_TERRAIN_SIGHT)
                    && self.current_character().is_some_and(|ch|!self.tower_target_line(ch,target));
                if (distance>=radius*radius || line_blocked)
                    && !bridge.is_some_and(|ch|self.forest_bridge_route_waypoint(ch,
                        [self.mem.get(ch.x()),self.mem.get(ch.y())],
                        [self.mem.get(target.x()),self.mem.get(target.y())]).is_some())
                {continue;}
                // Shorten the distance depending on max hits of opponent
                distance /= (self.mem[target.hits_max()] as i32 + 1) as f32;
                if distance < best_distance {
                    // Looks like we've got a new best character...
                    best = i;
                    best_distance = distance;
                }
            }
        }
        if let Some(ch) = sticky {
            self.aggro_from_detection(ch, best);
        }
        best
    }

    /// Aims for the current object: `what` is AUTOAIM_CRUNCH, and then the velocity (X, Y or Z) or
    /// AUTOAIM_TARGET give the results.  Spin and cone are angles (0-65535...  16384 is 90'...).  Dexterity of
    /// 0 is completely random angle, dexterity 50 is aimed precisely at a target enemy, dexterity 25 is a
    /// 50-50 mix.
    pub fn autoaim(
        &mut self,
        what: i32,
        [speed_xy, speed_z]: [f32; 2],
        spin: u16,
        cone: u16,
        team: u8,
        dexterity: u8,
    ) -> f32 {
        match what {
            // I hope this works...  Converting a short to a float...
            AUTOAIM_TARGET => self.script.autoaim_target as f32,
            0..AUTOAIM_CRUNCH => self.script.autoaim_velocity_xyz[what as usize],
            _ => {
                // Doin' the big bad crunch...  If it's a particle it's 0 for height...
                let height = self.current_character().map_or(0, |ch| self.mem[ch.height()]);
                self.autoaim_crunch(speed_xy, speed_z, spin, team, dexterity, cone, height, what as u8);
                0.0
            }
        }
    }

    /// Picks the velocity for `autoaim`: something between a random one and one that hits the best target in the
    /// cone.
    fn autoaim_crunch(
        &mut self,
        speed_xy: f32,
        mut speed_z: f32,
        spin: u16,
        team: u8,
        mut dexterity: u8,
        cone: u16,
        height: u8,
        function: u8,
    ) {
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!! Replace all sin() and cos() calls...
        // !!!BAD!!!
        // !!!BAD!!!
        // First find the random velocity...  Do that by picking a random angle within the cone...
        let mut i = self.random_number() as u16;
        i <<= 8;
        i |= self.random_number() as u16;
        let mut random_angle: u16;
        if cone > 0 {
            random_angle = i % cone;
        } else {
            random_angle = 0;
        }
        random_angle = spin + random_angle - (cone >> 1);
        // We've now got our random angle...  Convert to cartesian and scale...
        let mut float_angle = random_angle as f32 * 0.0000958737992429;
        let mut random_velocity_xyz: [f32; 3] = [0.0; 3];
        random_velocity_xyz[X] = cos(float_angle) * speed_xy;
        random_velocity_xyz[Y] = sin(float_angle) * speed_xy;
        if function == AUTOAIM_CRUNCH_BALLISTIC {
            speed_z *= 0.01745329; // Speed Z specifies maximum angle (in degrees...)
            float_angle = 0.78539805; // 45 degrees...
            if float_angle > speed_z {
                float_angle = speed_z;
            }
            random_velocity_xyz[Z] = speed_xy * sin(float_angle);
            float_angle = cos(float_angle);
            random_velocity_xyz[X] *= float_angle;
            random_velocity_xyz[Y] *= float_angle;
        } else {
            random_velocity_xyz[Z] = 0.0;
        }
        self.script.autoaim_target = MAX_CHARACTER;
        let mut distance_xyz: [f32; 3] = [0.0; 3];
        let mut precise_velocity_xyz: [f32; 3] = [0.0; 3];
        let mut left_normal_xy: [f32; 2] = [0.0; 2];
        let mut right_normal_xy: [f32; 2] = [0.0; 2];

        // Now find the precise angle...
        if dexterity == 0 {
            // Don't do funky thing, since our dexterity is so low...
            precise_velocity_xyz[X] = 0.0;
            precise_velocity_xyz[Y] = 0.0;
            precise_velocity_xyz[Z] = 0.0;
        } else {
            // Find the best target within the cone of attack...
            let mut best_distance: f32 = 99999999.0;
            let object = self.current_object();

            // Define the cone as two planes passing through our start location...  Each
            // plane has a different x,y normal...  Target is within' cone if dot product
            // is positive for each plane...  More like a wedge than a cone...
            let left_angle = spin - (cone >> 1);
            float_angle = left_angle as f32 * 0.0000958737992429;
            left_normal_xy[X] = -sin(float_angle);
            left_normal_xy[Y] = cos(float_angle);

            let right_angle = spin + (cone >> 1);
            float_angle = right_angle as f32 * 0.0000958737992429;
            right_normal_xy[X] = sin(float_angle);
            right_normal_xy[Y] = -cos(float_angle);

            // Now go through all characters in the room, looking for a target...
            for i in 0..MAX_CHARACTER {
                if self.object.main_character_on[i as usize] != 0 {
                    let target_ch = Character::nth(i as u32);
                    if self.mem[target_ch.team()] != team
                        && self.mem[target_ch.action()] != ACTION_RIDE
                        && (self.mem[target_ch.action()] < ACTION_KNOCK_OUT_BEGIN
                            || self.mem[target_ch.action()] > ACTION_KNOCK_OUT_END
                            || team != TEAM_GOOD)
                        && self.mem.get(target_ch.flags()) & CHAR_NO_COLLISION == 0
                    {
                        // Looks like a valid character, but is it closer than our best one?
                        distance_xyz[X] = self.mem.get(target_ch.x()) - self.mem.get(object.x());
                        distance_xyz[Y] = self.mem.get(target_ch.y()) - self.mem.get(object.y());
                        distance_xyz[Z] = self.mem.get(target_ch.z()) - self.mem.get(object.z());
                        let mut distance = distance_xyz[X] * distance_xyz[X]
                            + distance_xyz[Y] * distance_xyz[Y]
                            + distance_xyz[Z] * distance_xyz[Z] * 0.2; // Actually distance squared, but that should be good enough for what we're doin'...
                        if self.mem[target_ch.team()] == TEAM_NEUTRAL {
                            // Neutral targets are not as important as enemies...
                            distance += 4.0;
                            distance *= 4.0;
                        }
                        if (self.mem.get(target_ch.z()) + self.mem[target_ch.height()] as f32)
                            < self.room.room_water_level
                            && self.mem.get(object.z()) > self.room.room_water_level
                        {
                            // Targets below water are not important if character is above water...
                            distance = best_distance + 1.0;
                        }
                        if distance < best_distance {
                            // It's pretty darn close, but is it within our cone?
                            let left_dot = distance_xyz[X] * left_normal_xy[X] + distance_xyz[Y] * left_normal_xy[Y];
                            let right_dot = distance_xyz[X] * right_normal_xy[X] + distance_xyz[Y] * right_normal_xy[Y];
                            if left_dot > 0.0 && right_dot > 0.0 {
                                // It is...  In fact, it's our best so far...
                                self.script.autoaim_target = i;
                                best_distance = distance;
                            }
                        }
                    }
                }
            }

            precise_velocity_xyz[Z] = random_velocity_xyz[Z];
            if self.script.autoaim_target < MAX_CHARACTER {
                // We found a target to aim at...
                let target_ch = Character::nth(self.script.autoaim_target as u32);

                distance_xyz[X] = self.mem.get(target_ch.x()) - self.mem.get(object.x());
                distance_xyz[Y] = self.mem.get(target_ch.y()) - self.mem.get(object.y());
                distance_xyz[Z] = self.mem.get(target_ch.z()) - self.mem.get(object.z())
                    + (self.mem[target_ch.height()] as i16 as i32 - height as i16 as i32) as f32 * 0.5;
                let mut distance = sqrt(
                    distance_xyz[X] * distance_xyz[X]
                        + distance_xyz[Y] * distance_xyz[Y]
                        + distance_xyz[Z] * distance_xyz[Z],
                );

                // Figger number of frames til we hit...
                let mut frames: f32 = 1.0;
                if speed_xy > 0.0 {
                    // Determine number of frames...
                    frames = distance / speed_xy;

                    // Lead the target by that many frames...  Only lead in xy...
                    distance_xyz[X] = self.mem.get(target_ch.x()) - self.mem.get(object.x())
                        + self.mem.get(target_ch.velocity_x()) * frames;
                    distance_xyz[Y] = self.mem.get(target_ch.y()) - self.mem.get(object.y())
                        + self.mem.get(target_ch.velocity_y()) * frames;
                    distance = sqrt(
                        distance_xyz[X] * distance_xyz[X]
                            + distance_xyz[Y] * distance_xyz[Y]
                            + distance_xyz[Z] * distance_xyz[Z],
                    );

                    // Recalculate number of frames to hit lead position
                    frames = distance / speed_xy;
                }

                // Find the xy velocity vector...
                distance = sqrt(distance_xyz[X] * distance_xyz[X] + distance_xyz[Y] * distance_xyz[Y]);
                if distance > 0.0 {
                    distance_xyz[X] /= distance;
                    distance_xyz[Y] /= distance;
                }
                precise_velocity_xyz[X] = distance_xyz[X] * speed_xy;
                precise_velocity_xyz[Y] = distance_xyz[Y] * speed_xy;

                // Now figger the z velocity...
                if distance > 0.0 && speed_xy > 0.0 {
                    if function == AUTOAIM_CRUNCH_BALLISTIC {
                        // Simple ballistics calculation...  More complicated ones seemed to not
                        // work as well...
                        float_angle = distance_xyz[Z] / distance;
                        float_angle = atan(float_angle);
                        float_angle += frames * 0.030 / speed_xy;
                        if distance_xyz[Z] < distance && float_angle > 0.78539805 {
                            // Arc at 45' for maximum range...
                            float_angle = 0.78539805;
                        }

                        // Limit our firing angle based on the supplied argument...
                        // Also calculate the final xyz velocities...
                        if float_angle > speed_z {
                            float_angle = speed_z;
                        }
                        if float_angle < -speed_z {
                            float_angle = -speed_z;
                        }
                        precise_velocity_xyz[Z] = speed_xy * sin(float_angle);
                        float_angle = cos(float_angle);
                        precise_velocity_xyz[X] *= float_angle;
                        precise_velocity_xyz[Y] *= float_angle;
                    } else {
                        // Simple z velocity calculation...
                        // Z velocity is z distance over number of game frames it'll take to hit...
                        precise_velocity_xyz[Z] = distance_xyz[Z] / frames;

                        // Limit the z velocity...
                        precise_velocity_xyz[Z] = precise_velocity_xyz[Z].max(-speed_z).min(speed_z);
                    }
                }
            } else {
                // No target, so just try to shoot as straight as possible...
                float_angle = spin as f32 * 0.0000958737992429;
                precise_velocity_xyz[X] = cos(float_angle) * speed_xy;
                precise_velocity_xyz[Y] = sin(float_angle) * speed_xy;
                if function == AUTOAIM_CRUNCH_BALLISTIC {
                    // We're arc'ing at 45' for maximum range...
                    float_angle = 0.78539805; // 45 degrees...
                    if float_angle > speed_z {
                        float_angle = speed_z;
                    }
                    precise_velocity_xyz[Z] = speed_xy * sin(float_angle);
                    float_angle = cos(float_angle);
                    precise_velocity_xyz[X] *= float_angle;
                    precise_velocity_xyz[Y] *= float_angle;
                }
            }
        }

        // Now use our dexterity to give us a weighted average between random and precise...
        // 50 dexterity is as good as it gets for aiming...
        if dexterity > 50 {
            dexterity = 50;
        }
        let percent = dexterity as f32 / 50.0;
        let inverse = 1.0 - percent;
        self.script.autoaim_velocity_xyz[X] = random_velocity_xyz[X] * inverse + precise_velocity_xyz[X] * percent;
        self.script.autoaim_velocity_xyz[Y] = random_velocity_xyz[Y] * inverse + precise_velocity_xyz[Y] * percent;
        self.script.autoaim_velocity_xyz[Z] = precise_velocity_xyz[Z];
        // Don't do randomized z vel...  Makes it too hard...
    }

    /// Which side of the current character a place is on: DIRECTION_FRONT, BACK, LEFT or RIGHT...
    pub fn direction_to(&self, x: f32, y: f32) -> i32 {
        // Make sure we're dealin' with a character...
        let Some(ch) = self.current_character() else { return 0 };
        let x = x - self.mem.get(ch.x());
        let y = y - self.mem.get(ch.y());

        // Dot vector with front and side normals...
        let front = x * self.mem.get(ch.front_x()) + y * self.mem.get(ch.front_y());
        let side = x * self.mem.get(ch.side_x()) + y * self.mem.get(ch.side_y());
        if front.abs() > side.abs() {
            if front > 0.0 {
                DIRECTION_FRONT
            } else {
                DIRECTION_BACK
            }
        } else if side > 0.0 {
            DIRECTION_LEFT
        } else {
            DIRECTION_RIGHT
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Who finds a target up to `radius` feet away, when these are the distance and the alpha of its enemies.
    fn target_of(radius: f32, enemies: &[(f32, u8)]) -> u16 {
        let mut game = Box::<Game>::default();
        for (i, (x, alpha)) in [(0.0, 255)].iter().chain(enemies).enumerate() {
            let ch = Character::nth(i as u32);
            game.object.main_character_on[i] = 1;
            game.mem.set(ch.x(), *x);
            game.mem.set(ch.rider(), 65535);
            game.mem.set(ch.mount(), 65535);
            game.mem[ch.alpha()] = *alpha;
            game.mem[ch.hits_max()] = 20;
            game.mem[ch.team()] = if i == 0 { TEAM_GOOD } else { TEAM_MONSTER };
        }
        let me = Character::nth(0);
        game.mem.set(me.front_x(), 1.0);
        game.script.current_object_data = me.ptr();
        game.acquire_target(ACQUIRE_SEE_ENEMY, NULL, radius)
    }

    #[test]
    fn somebody_invisible_doesnt_hide_the_others() {
        assert_eq!(target_of(75.0, &[(40.0, 0), (50.0, 255)]), 2);
        assert_eq!(target_of(75.0, &[(50.0, 255), (40.0, 0)]), 1);
        assert_eq!(target_of(75.0, &[(40.0, 0), (80.0, 255)]), MAX_CHARACTER, "that's too far away");
    }

    #[test]
    fn somebody_invisible_is_only_found_from_close() {
        assert_eq!(target_of(75.0, &[(14.0, 0)]), 1);
        assert_eq!(target_of(75.0, &[(16.0, 0)]), MAX_CHARACTER);
        assert_eq!(target_of(5.0, &[(14.0, 0)]), MAX_CHARACTER, "not farther than what it asked for");
    }
}
