// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What is shared with the audio thread: a ring of samples (left and right in turns), which is filled ahead of
//! where it's being played.

/// Positions are 16 bits long, so they start over by themselves
const RING_SIZE: usize = 1 << 16;
/// The samples after the ones being played aren't changed anymore
const RESERVED: u16 = 2048;
/// How far ahead sounds are mixed, for both sides together: everything except the reserved ones
pub const AHEAD: i32 = RING_SIZE as i32 - RESERVED as i32;

pub struct Mixer {
    ring: Vec<i32>,
    /// What the sound card gets next
    read: u16,
    /// How many samples were played since the ring was filled, for both sides together
    played: u16,
    /// How many samples were played for each side, since the music asked
    time: i32,
}

impl Default for Mixer {
    fn default() -> Self {
        Mixer { ring: vec![0; RING_SIZE], read: 0, played: 0, time: 0 }
    }
}

impl Mixer {
    /// Gives the next samples to the sound card, clipped to 16 bits.
    pub fn read(&mut self, output: &mut [i16]) {
        for out in output.iter_mut() {
            *out = self.ring[self.read as usize].clamp(-32767, 32767) as i16;
            self.read += 1;
        }
        self.played += output.len() as u16;
        self.time += output.len() as i32 / 2;
    }

    /// Makes room for new samples, and tells how many were played since the last time.
    pub fn clear_played(&mut self) -> u16 {
        let played = std::mem::take(&mut self.played);
        let start = self.read - played;
        for i in 0..played {
            self.ring[(start + i) as usize] = 0;
        }
        played
    }

    /// Adds a sound to the ones that play at the same time.  The delay is from the first sample that can be changed.
    pub fn add(&mut self, delay: i32, left: i32, right: i32) {
        let at = self.read + RESERVED + delay as u16;
        self.ring[at as usize] += left;
        self.ring[(at + 1) as usize] += right;
    }

    /// How many samples were played for each side, since the last time.
    pub fn take_time(&mut self) -> i32 {
        std::mem::take(&mut self.time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(mixer: &mut Mixer, count: usize) -> Vec<i16> {
        let mut samples = vec![0; count];
        mixer.read(&mut samples);
        samples
    }

    #[test]
    fn sounds_are_added_up_and_clipped() {
        let mut mixer = Mixer::default();
        mixer.add(0, 100, -100);
        mixer.add(0, 20, 50000);
        mixer.add(2, -40000, 7);
        assert_eq!(read(&mut mixer, RESERVED as usize), [0; RESERVED as usize]);
        assert_eq!(read(&mut mixer, 6), [120, 32767, -32767, 7, 0, 0]);
        assert_eq!(mixer.take_time(), 1027);
        assert_eq!(mixer.take_time(), 0);
    }

    #[test]
    fn the_ring_starts_over_without_old_sounds() {
        let mut mixer = Mixer::default();
        mixer.add(0, 5, 6);
        for _ in 0..2 {
            read(&mut mixer, RING_SIZE / 2);
            assert_eq!(mixer.clear_played() as usize, RING_SIZE / 2);
        }
        assert_eq!(mixer.read, 0);
        assert!(mixer.ring.iter().all(|sample| *sample == 0));
    }
}
