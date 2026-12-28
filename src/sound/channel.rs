// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! A sound that is being played.

use super::mixer::{Mixer, AHEAD};
use crate::base::mem::Mem;
use crate::prelude::*;

/// Positions in a sound are in parts of a sample, for the ones that are played slower or faster
const PARTS: u32 = 1024;
/// How many times a sound is read for each sample that's played
const READS: i32 = 4;
/// Fades only start after a whole block
const BLOCK: u32 = 64;
/// How fast the volume of an endless sound changes, so it isn't choppy
const VOLUME_CHANGE: i32 = 3;
const NEVER: u32 = u32::MAX;

/// How a sound is played.
pub struct Settings {
    /// In samples
    pub delay: i32,
    pub volume: u8,
    /// 0 is left, 128 is the middle and 255 is right
    pub pan: u8,
    /// 256 is as fast as it was recorded
    pub pitch: u16,
    pub duration: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Duration {
    /// Up to the end of the sound
    Once,
    /// Goes back to `loop_start` at the end, until its time is over.  `fade` is how much of the time it takes to
    /// fade out, and 256 would be all of it
    Fading { samples: u32, fade: u8, loop_start: u32 },
    /// It starts without any volume, and has to be told how loud it is in every frame
    Endless { loop_start: u32 },
}

impl Duration {
    /// The numbers that scripts and songs have for it: the time (65535 for endless ones), how much of it is the fade,
    /// and where the loop starts, with the high byte first.  The tempo is how many samples a unit of time takes.
    pub fn new(time: u16, fade: u8, [high, middle, low]: [u8; 3], tempo: i32) -> Self {
        let loop_start = u32::from_be_bytes([0, high, middle, low]);
        match (time, fade) {
            (u16::MAX, 0) => Self::Endless { loop_start },
            (_, 0) => Self::Once,
            _ => Self::Fading { samples: time as u32 * tempo as u32, fade, loop_start },
        }
    }
}

/// The volume of the left or of the right side.
#[derive(Clone, Copy)]
struct Side {
    volume: u8,
    /// What an endless sound was told
    wanted: u8,
    /// How many samples it takes to get 1 quieter
    fade_step: u32,
    fade_count: u32,
}

impl Side {
    fn new(volume: u8, fade_samples: Option<u32>) -> Self {
        let fade_step = fade_samples.and_then(|samples| samples.checked_div(volume as u32)).unwrap_or(NEVER);
        Self { volume, wanted: 0, fade_step, fade_count: fade_step }
    }

    fn fade(&mut self) {
        self.fade_count -= 1;
        if self.fade_count == 0 {
            self.volume = self.volume.saturating_sub(1);
            self.fade_count = self.fade_step;
        }
    }

    fn follow_wanted(&mut self) {
        let change = (self.wanted as i32 - self.volume as i32).clamp(-VOLUME_CHANGE, VOLUME_CHANGE);
        self.volume = (self.volume as i32 + change) as u8;
        self.wanted = 0;
    }
}

pub struct Channel {
    /// Where the samples are
    data: Ptr,
    /// Where the next sample goes in the ring, for both sides together
    delay: i32,
    sides: [Side; 2],
    endless: bool,
    /// The channel belongs to the currently scheduled song, not an object sound.
    music: bool,

    // What to read next, in parts of a sample
    position: u32,
    step: u32,
    end: u32,
    loop_start: u32,

    // How many samples were mixed, when the fade starts, and how many there are
    mixed: u32,
    fade_start: u32,
    total: u32,
}

impl Channel {
    /// The file has the number of samples, and then the samples.
    pub fn new(mem: &Mem, file: Ptr, settings: Settings) -> Self {
        let Settings { delay, volume, pan, pitch, duration } = settings;
        let samples = mem.u32(file);
        let end = samples * PARTS;
        // There have to be some samples in the loop
        let loop_at = |start: u32| (start * PARTS).min(end.saturating_sub(BLOCK * PARTS));
        let (total, fade_start, loop_start) = match duration {
            Duration::Once => {
                let total = (samples << 8).checked_div(pitch as u32).unwrap_or(0);
                (total, total, 0)
            }
            Duration::Fading { samples, fade, loop_start } => {
                (samples, (samples * (255 - fade as u32)) >> 8, loop_at(loop_start))
            }
            Duration::Endless { loop_start } => (NEVER, NEVER, loop_at(loop_start)),
        };
        let endless = matches!(duration, Duration::Endless { .. });
        let fade_samples = matches!(duration, Duration::Fading { .. }).then(|| total - fade_start);
        let quieter = |pan: u8| ((pan as i32 * volume as i32) >> 7) as u8;
        let volumes = match pan {
            _ if endless => [0, 0],
            0..=127 => [volume, quieter(pan)],
            128 => [volume, volume],
            129.. => [quieter(255 - pan), volume],
        };
        Self {
            data: file + 4,
            delay: delay * 2,
            sides: volumes.map(|volume| Side::new(volume, fade_samples)),
            endless,
            music: false,
            position: 0,
            step: pitch as u32,
            end,
            loop_start,
            mixed: 0,
            fade_start,
            total,
        }
    }

    pub(super) fn into_music(mut self) -> Self {
        self.music = true;
        self
    }

    pub(super) fn is_music(&self) -> bool {
        self.music
    }

    #[cfg(test)]
    pub(super) fn raw_file(&self) -> Ptr {
        self.data - 4
    }

    /// Tells an endless sound how loud it should be, if it isn't louder already.
    pub fn want_volume(&mut self, volume: i32) {
        for side in &mut self.sides {
            if (side.wanted as i32) < volume {
                side.wanted = volume as u8;
            }
        }
    }

    /// Adds what comes next to the mixer, which played some samples since the last time.  Tells if the sound ended.
    pub fn mix(&mut self, mem: &Mem, mixer: &mut Mixer, played: u16) -> bool {
        self.delay = (self.delay - played as i32).max(0);
        if self.delay >= AHEAD {
            return false;
        }
        if self.endless {
            self.sides.iter_mut().for_each(Side::follow_wanted);
        }
        if self.sides.iter().all(|side| side.volume == 0) {
            // Fades can be over a bit early
            return !self.endless;
        }

        let room = (AHEAD - self.delay) as u32 / 2;
        let mut left = room.min(self.total - self.mixed);
        while left > 0 {
            let fades = self.mixed > self.fade_start;
            let count = if fades { left } else { left.min(BLOCK) };
            for _ in 0..count {
                let sample = self.next_sample(mem);
                let [left, right] = self.sides.map(|side| (sample * side.volume as i32) >> 8);
                if self.music {
                    mixer.add_music(self.delay, left, right);
                } else {
                    mixer.add(self.delay, left, right);
                }
                self.delay += 2;
                if fades {
                    self.sides.iter_mut().for_each(Side::fade);
                }
            }
            if !self.endless {
                self.mixed += count;
            }
            left -= count;
        }
        self.delay = AHEAD;
        self.mixed >= self.total
    }

    fn next_sample(&mut self, mem: &Mem) -> i32 {
        let mut sum = 0;
        for _ in 0..READS {
            sum += mem.i16(self.data + self.position / PARTS * 2) as i32;
            self.position += self.step;
            if self.position >= self.end {
                self.position = self.loop_start;
            }
        }
        sum.div_euclid(READS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: Settings = Settings { delay: 0, volume: 128, pan: 128, pitch: 256, duration: Duration::Once };

    struct Player {
        mem: Mem,
        mixer: Mixer,
        channel: Channel,
        ended: bool,
    }

    impl Player {
        fn new(samples: &[i16], settings: Settings) -> Self {
            let mut mem = Mem::new(16);
            let file = mem.malloc(4 + samples.len() as u32 * 2);
            mem.set_u32(file, samples.len() as u32);
            for (at, sample) in (file + 4..).step_by(2).zip(samples) {
                mem.set_i16(at, *sample);
            }
            let channel = Channel::new(&mem, file, settings);
            let mut player = Self { mem, mixer: Mixer::default(), channel, ended: false };
            // Skip the part that can't be changed anymore
            player.mix(0);
            player.listen((0x10000 - AHEAD) as usize / 2);
            player
        }

        fn mix(&mut self, played: u16) {
            self.ended = self.channel.mix(&self.mem, &mut self.mixer, played);
        }

        /// Plays some samples, and gives the left and right ones.
        fn listen(&mut self, count: usize) -> Vec<[i16; 2]> {
            let mut output = vec![0; count * 2];
            self.mixer.read(&mut output);
            let played = self.mixer.clear_played();
            if !self.ended {
                self.mix(played);
            }
            output.as_chunks::<2>().0.to_vec()
        }
    }

    #[test]
    fn sounds_are_played_once() {
        let mut player = Player::new(&[200, -400, 600], SETTINGS);
        assert!(player.ended);
        assert_eq!(player.listen(5), [[100; 2], [-200; 2], [300; 2], [0; 2], [0; 2]]);

        let mut player = Player::new(&[200, -400, 600], Settings { delay: 2, ..SETTINGS });
        assert_eq!(player.listen(6), [[0; 2], [0; 2], [100; 2], [-200; 2], [300; 2], [0; 2]]);

        // Longer than what is mixed ahead of time
        let mut player = Player::new(&[256; 40000], SETTINGS);
        for _ in 0..4 {
            assert!(!player.ended);
            assert_eq!(player.listen(2000), [[128; 2]; 2000]);
        }
        assert!(player.ended);
        assert_eq!(player.listen(32500).iter().filter(|sample| **sample == [128; 2]).count(), 32000);
    }

    #[test]
    fn pitch_and_pan() {
        let mut fast = Player::new(&[200, 400, -200, -401], Settings { pitch: 512, volume: 255, ..SETTINGS });
        assert_eq!(fast.listen(3), [[298; 2], [-300; 2], [0; 2]]);
        let mut slow = Player::new(&[256, 512], Settings { pitch: 128, ..SETTINGS });
        assert_eq!(slow.listen(5), [[128; 2], [128; 2], [256; 2], [256; 2], [0; 2]]);

        for (pan, volumes) in [(0, [100, 0]), (64, [100, 50]), (128, [100, 100]), (191, [50, 100]), (255, [0, 100])] {
            let mut player = Player::new(&[256], Settings { pan, volume: 100, ..SETTINGS });
            assert_eq!(player.listen(1), [volumes], "{pan}");
        }
    }

    #[test]
    fn looped_sounds_fade_out() {
        let mut samples = [1024; 100];
        samples[..30].fill(-1024);
        let duration = Duration::Fading { samples: 2560, fade: 127, loop_start: 32 };
        let mut player = Player::new(&samples, Settings { duration, ..SETTINGS });
        assert!(player.ended);
        let samples = player.listen(2600);
        assert!(samples.iter().all(|[left, right]| left == right));
        let samples: Vec<i16> = samples.iter().map(|[left, _]| *left).collect();
        assert_eq!(samples[..30], [-512; 30]);
        assert_eq!(samples[30..1300], [512; 1270]);
        assert!(samples[1300..].is_sorted_by(|a, b| a >= b));
        assert!((200..300).contains(&samples[1950]), "{}", samples[1950]);
        // Not all the way, because it started a bit late
        assert_eq!(samples[2559], 28);
        assert_eq!(samples[2560..], [0; 40]);
    }

    #[test]
    fn every_sound_ends() {
        // This one is silent 96 samples before its time, and it's too long to be mixed at once
        let duration = Duration::Fading { samples: 40000, fade: 1, loop_start: 0 };
        let mut player = Player::new(&[256; 200], Settings { duration, volume: 160, ..SETTINGS });
        for _ in 0..40000 / 64 {
            player.listen(64);
        }
        assert!(player.ended);

        // Nothing to play
        assert!(Player::new(&[], SETTINGS).ended);
        assert!(Player::new(&[256; 200], Settings { pitch: 0, ..SETTINGS }).ended);
    }

    #[test]
    fn endless_sounds_are_as_loud_as_they_are_told() {
        let duration = Duration::Endless { loop_start: 0 };
        let mut player = Player::new(&[256; 200], Settings { duration, ..SETTINGS });
        let volume = |player: &Player| player.channel.sides.map(|side| side.volume);
        assert_eq!(volume(&player), [0, 0]);
        for expected in [3, 6, 8, 8] {
            // The loudest one counts
            for volume in [2, 8, 5] {
                player.channel.want_volume(volume);
            }
            player.mix(100);
            assert_eq!(volume(&player), [expected; 2]);
        }
        // Nothing was played
        player.mix(0);
        assert_eq!(volume(&player), [8, 8]);
        for expected in [5, 2, 0] {
            player.mix(100);
            assert_eq!(volume(&player), [expected; 2]);
        }
        assert!(!player.ended);
    }

    #[test]
    fn durations_have_three_kinds() {
        assert_eq!(Duration::new(65535, 0, [1, 2, 3], 10), Duration::Endless { loop_start: 0x010203 });
        assert_eq!(Duration::new(258, 0, [1, 2, 3], 10), Duration::Once);
        let fading = Duration::Fading { samples: 2580, fade: 5, loop_start: 7 };
        assert_eq!(Duration::new(258, 5, [0, 0, 7], 10), fading);
    }
}
