// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! How far the players are with the quest of the Forest.
//!
//! Three golems guard a Jade Core each.  The cores belong on the altars of the sanctuary, where the Guardian of
//! the Roots wakes up as soon as all of them are there.  Before that the players have to defeat the Sovereign
//! Jaguar in another room.  `FORESTQ.SRC` has what the scripts share about it.
//!
//! It belongs to the map, so a new map starts it again, and saved games have it.

/// The three cores, the Guardian of the Roots, and the Sovereign Jaguar.
const PARTS: usize = 5;

/// The last stage of each part, see `FOREST_CORE_PLACED` and `FOREST_BOSS_DEFEATED` in `DEFINE.TXT`
const LAST_STAGES: [u8; PARTS] = [3, 3, 3, 2, 2];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ForestQuest {
    stages: [u8; PARTS],
}

impl ForestQuest {
    pub const SAVED_BYTES: usize = PARTS;

    /// Parts that don't exist never leave their first stage.
    pub fn stage(&self, part: i32) -> i32 {
        usize::try_from(part).ok().and_then(|part| self.stages.get(part)).map_or(0, |stage| *stage as i32)
    }

    /// Returns false if nothing changes.
    pub fn set_stage(&mut self, part: i32, stage: i32) -> bool {
        let Some(part) = usize::try_from(part).ok().filter(|part| *part < PARTS) else { return false };
        if !(0..=LAST_STAGES[part] as i32).contains(&stage) || self.stages[part] as i32 == stage {
            return false;
        }
        self.stages[part] = stage as u8;
        true
    }

    pub fn saved(&self) -> [u8; Self::SAVED_BYTES] {
        self.stages
    }

    /// Ignores what no stage could be.
    pub fn from_saved(bytes: [u8; Self::SAVED_BYTES]) -> Self {
        let mut quest = Self::default();
        for (part, stage) in (0..).zip(bytes) {
            quest.set_stage(part, stage as i32);
        }
        quest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_part_has_its_own_stage() {
        let mut quest = ForestQuest::default();
        assert!(quest.set_stage(0, 1) && quest.set_stage(2, 3) && quest.set_stage(4, 2));
        assert_eq!([0, 1, 2, 3, 4].map(|part| quest.stage(part)), [1, 0, 3, 0, 2]);
        assert!(!quest.set_stage(2, 3), "it already is there");
    }

    #[test]
    fn nothing_else_exists() {
        let mut quest = ForestQuest::default();
        for (part, stage) in [(-1, 1), (5, 1), (0, 4), (3, 3), (1, -1)] {
            assert!(!quest.set_stage(part, stage), "{part} {stage}");
        }
        assert_eq!(quest, ForestQuest::default());
        assert_eq!([quest.stage(-1), quest.stage(5)], [0, 0]);
    }

    #[test]
    fn it_can_be_saved() {
        let mut quest = ForestQuest::default();
        quest.set_stage(1, 2);
        quest.set_stage(3, 1);
        assert_eq!(ForestQuest::from_saved(quest.saved()), quest);
        assert_eq!(ForestQuest::from_saved([1, 200, 0, 3, 2]).saved(), [1, 0, 0, 0, 2], "a broken file");
    }
}
