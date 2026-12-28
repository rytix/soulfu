// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Characters that behave like others.
//!
//! Many scripts look for barrels, crates or chests by the file of their script: companions break them, and a
//! spell opens them.  The ones of the Forest have scripts of their own, because they look different.  They
//! belong to the family of the usual ones, so that everybody still finds them.

use crate::prelude::*;

/// The names of scripts, and the ones that they behave like.
const FAMILIES: [(&str, &str); 10] = [
    ("CELBARR", "CBARREL"),
    ("CELURN", "CBARREL"),
    ("CELCRATE", "CCRATE"),
    ("CELCLAY", "CCRATE"),
    ("CELCHEST", "CCHEST"),
    ("CDWCHST", "CCHEST"),
    ("CDSURN", "CBARREL"),
    ("CDSCRAT", "CCRATE"),
    ("CDSCLAY", "CCRATE"),
    ("CDSCHEST", "CCHEST"),
];

/// The script that a script behaves like, if it isn't only itself.  Names have zeros up to 8 characters.
fn family(name: &[u8]) -> Option<&'static str> {
    let is_it = |other: &str| name.strip_prefix(other.as_bytes()).is_some_and(|rest| rest.iter().all(|i| *i == 0));
    FAMILIES.iter().find(|(member, _)| is_it(member)).map(|(_, family)| *family)
}

impl Game {
    /// The name of the script that a character behaves like.
    pub fn character_family(&self, number: u16) -> &[u8] {
        let name = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + number as u32 * 8, 8);
        family(name).map_or(name, str::as_bytes)
    }

    /// The script that a character behaves like.
    pub fn character_family_script(&self, number: u16) -> Ptr {
        let own = self.object.main_character_script_start[number as usize];
        let Some(name) = family(self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + number as u32 * 8, 8)) else { return own };
        match self.sdf_find_filetype(name, SDF_FILE_IS_RUN) {
            NULL => own,
            index => self.sdf_index_get_data(index),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    #[test]
    fn only_the_whole_name_counts() {
        assert_eq!(family(b"CELURN\0\0"), Some("CBARREL"));
        assert_eq!(family(b"CELCHEST"), Some("CCHEST"));
        assert_eq!(family(b"CELURNS\0"), None);
        assert_eq!(family(b"CBARREL\0"), None);
        assert_eq!(family(&[0; 8]), None);
    }

    #[test]
    fn scripts_find_the_family() {
        let mut room = TestRoom::new();
        for (member, name) in FAMILIES {
            let ch = room.spawn(member, [0.0, 0.0], TEAM_NEUTRAL, 0);
            assert_eq!(room.character_family_script(ch.number()), room.file(name, SDF_FILE_IS_RUN));
            assert_eq!(room.character_family(ch.number()), name.as_bytes());
        }
        let barrel = room.spawn("CBARREL", [0.0, 0.0], TEAM_NEUTRAL, 0);
        assert_eq!(room.character_family_script(barrel.number()), room.file("CBARREL", SDF_FILE_IS_RUN));
    }
}
