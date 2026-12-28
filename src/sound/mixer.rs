// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What is shared with the audio thread: a ring of samples (left and right in turns), which is filled ahead of
//! where it's being played.

/// Positions are 16 bits long, so they start over by themselves
const RING_SIZE: usize = 1 << 16;
/// The samples after the ones being played aren't changed anymore
const RESERVED: u16 = 2048;
/// Five milliseconds at 22050 Hz, stereo interleaved. Never overlaps a new song.
const MUSIC_FADE: usize = 110;
/// How far ahead sounds are mixed, for both sides together: everything except the reserved ones
pub const AHEAD: i32 = RING_SIZE as i32 - RESERVED as i32;

pub struct Mixer {
    ring: Vec<i32>,
    music_ring: Vec<i32>,
    music_volume: u8,
    /// What the sound card gets next
    read: u16,
    /// How many samples were played since the ring was filled, for both sides together
    played: u16,
    /// How many samples were played for each side, since the music asked
    time: i32,
}

impl Default for Mixer {
    fn default() -> Self {
        Mixer {
            ring: vec![0; RING_SIZE],
            music_ring: vec![0; RING_SIZE],
            music_volume: 255,
            read: 0,
            played: 0,
            time: 0,
        }
    }
}

impl Mixer {
    /// Gives the next samples to the sound card, clipped to 16 bits.
    pub fn read(&mut self, output: &mut [i16]) {
        for out in output.iter_mut() {
            let music = (self.music_ring[self.read as usize] * i32::from(self.music_volume)) >> 8;
            *out = (self.ring[self.read as usize] + music).clamp(-32767, 32767) as i16;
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
            self.music_ring[(start + i) as usize] = 0;
        }
        played
    }

    /// Adds a sound to the ones that play at the same time.  The delay is from the first sample that can be changed.
    pub fn add(&mut self, delay: i32, left: i32, right: i32) {
        let at = self.read + RESERVED + delay as u16;
        self.ring[at as usize] += left;
        self.ring[(at + 1) as usize] += right;
    }

    /// Apply the current music setting at output time, even for long samples.
    pub(super) fn set_music_volume(&mut self, volume: u8) {
        self.music_volume = if volume <= 2 { 0 } else { volume };
    }

    /// Music is mixed separately so changing the score never cuts off effects.
    pub(super) fn add_music(&mut self, delay: i32, left: i32, right: i32) {
        let at = self.read + RESERVED + delay as u16;
        self.music_ring[at as usize] += left;
        self.music_ring[(at + 1) as usize] += right;
    }

    /// Discard any scheduled old music, including samples mixed far ahead.
    /// A tiny fade leaves only the immediately audible tail; new notes cannot
    /// reach it because they enter the ring beyond RESERVED.
    pub(super) fn finish_music(&mut self) {
        for i in 0..MUSIC_FADE {
            let at = self.read + (i * 2) as u16;
            let gain = (MUSIC_FADE - i - 1) as i32;
            for side in 0..2 {
                let sample = &mut self.music_ring[(at + side) as usize];
                *sample = (*sample * gain) / MUSIC_FADE as i32;
            }
        }
        for i in MUSIC_FADE * 2..RING_SIZE {
            self.music_ring[(self.read + i as u16) as usize] = 0;
        }
    }

    /// Clears queued effects and music after all channels have been removed.
    pub(super) fn clear_sounds(&mut self) {
        self.ring.fill(0);
        self.music_ring.fill(0);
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

    #[test]
    fn replacing_music_only_clears_the_music_ring() {
        let mut mixer = Mixer::default();
        // Wrap the write cursor to exercise the ring boundary.
        read(&mut mixer, RING_SIZE - RESERVED as usize - 22);
        mixer.clear_played();
        mixer.add(0, 700, -700);
        mixer.add_music(0, 1400, -1400);
        mixer.add_music(4000, 900, 900);
        read(&mut mixer, RESERVED as usize - 20);
        mixer.clear_played();
        // Old buffered music is audible for at most 5ms; SFX and new music
        // remain independent, even when the ring wraps.
        mixer.finish_music();
        mixer.add_music(220, 300, -300);
        let samples = read(&mut mixer, 6000);
        assert_eq!(samples[20], (700 + (((1400i32 * 99 / 110) * 255) >> 8)) as i16);
        assert_eq!(samples[21], (-700 + (((-1400i32 * 99 / 110) * 255) >> 8)) as i16);
        assert!(samples[220..].iter().enumerate().all(|(i, &v)| {
            let at = i + 220;
            v == match at {
                2268 => 298,
                2269 => -299,
                _ => 0,
            }
        }));
    }

    #[test]
    fn music_volume_changes_already_queued_samples_not_effects() {
        let mut mixer = Mixer::default();
        for delay in [0, 2, 4] {
            mixer.add(delay, 400, -400);
            mixer.add_music(delay, 1600, -1600);
        }
        read(&mut mixer, RESERVED as usize);
        mixer.set_music_volume(0);
        assert_eq!(read(&mut mixer, 2), [400, -400]);
        mixer.set_music_volume(128);
        assert_eq!(read(&mut mixer, 2), [1200, -1200]);
        mixer.set_music_volume(255);
        assert_eq!(read(&mut mixer, 2), [1993, -1994]);
    }
}
