// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Sounds and music.
//!
//! In every frame, the notes of the song that are next become sounds.  Each sound that plays has a channel, and the
//! channels are added up in the mixer, a bit ahead of time.  The sound card gets its samples from there.

/// A sound that is being played
mod channel;
/// The sounds together, for the sound card
mod mixer;
/// The song that is being played
mod music;

use crate::base::mem::Mem;
use crate::prelude::*;
use channel::{Channel, Duration, Settings};
pub use mixer::Mixer;
use music::{Note, Song, SIXTEENTH};
use std::sync::{Arc, Mutex};

#[cfg(test)]
type TestSoundEffect = (Ptr, Ptr, u16, u8);

#[cfg(test)]
thread_local! {
    static TEST_EFFECTS: std::cell::RefCell<Option<Vec<TestSoundEffect>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn trace_test_effects(enabled: bool) -> Vec<TestSoundEffect> {
    TEST_EFFECTS.with(|trace| trace.replace(enabled.then(Vec::new)).unwrap_or_default())
}

/// How many sounds can play at the same time
const MAX_CHANNEL: usize = 64;

/// What the scripts want with a song: any other number plays it again and again
const MUSIC_STOP: u8 = 0;
const MUSIC_ONCE: u8 = 1;

pub struct SoundState {
    /// What the audio thread plays
    mixer: Arc<Mutex<Mixer>>,
    channels: [Option<Channel>; MAX_CHANNEL],
    #[cfg(test)]
    test_played: Vec<Ptr>,
    /// The numbers of the channels without a sound.  The next sound gets the last one
    free: Vec<u8>,
    song: Option<Song>,
    /// User option
    pub effect_volume: u8,
    /// User option
    pub music_volume: u8,
    /// The left and right speakers are in each other's place
    pub flip_sides: bool,
}

impl Default for SoundState {
    fn default() -> Self {
        Self {
            mixer: Default::default(),
            channels: [const { None }; MAX_CHANNEL],
            #[cfg(test)]
            test_played: Vec::new(),
            free: (0..MAX_CHANNEL as u8).collect(),
            song: None,
            effect_volume: 255,
            music_volume: 255,
            flip_sides: false,
        }
    }
}

impl SoundState {
    fn play(&mut self, mem: &Mem, file: Ptr, mut settings: Settings) {
        if file == NULL || settings.volume <= 2 {
            return;
        }
        if let Some(number) = self.free.pop() {
            if self.flip_sides {
                settings.pan = !settings.pan;
            }
            self.channels[number as usize] = Some(Channel::new(mem, file, settings));
            #[cfg(test)]
            self.test_played.push(file);
        }
    }

    #[cfg(test)]
    pub fn take_test_played(&mut self) -> Vec<Ptr> {
        std::mem::take(&mut self.test_played)
    }

    /// Stops all sounds, but not the song.
    pub fn stop_sounds(&mut self) {
        self.channels = [const { None }; MAX_CHANNEL];
        self.free = (0..MAX_CHANNEL as u8).collect();
    }

    pub fn stop_music(&mut self) {
        self.song = None;
    }

    /// Has to be called in every frame.
    pub fn update(&mut self, mem: &Mem) {
        let mixer = self.mixer.clone();
        let mut mixer = mixer.lock().unwrap();

        if let Some(mut song) = self.song.take() {
            for (delay, note) in song.play(mem, mixer.take_time()) {
                let volume = scale(note.volume, self.music_volume);
                let Note { sound, pan, pitch, duration, .. } = note;
                self.play(mem, sound, Settings { delay, volume, pan, pitch, duration });
            }
            self.song = Some(song).filter(|song| !song.is_over());
        }

        let played = mixer.clear_played();
        for (number, slot) in self.channels.iter_mut().enumerate() {
            if slot.as_mut().is_some_and(|channel| channel.mix(mem, &mut mixer, played)) {
                *slot = None;
                self.free.push(number as u8);
            }
        }
    }
}

/// Turns a volume down, as the players want.
fn scale(volume: u8, option: u8) -> u8 {
    ((volume as i32 * option as i32) >> 8) as u8
}

impl Game {
    /// Turns on the sound card.
    pub fn sound_setup(&mut self) {
        log!("INFO:   Trying to turn on audio");
        match self.platform.open_audio(self.sound.mixer.clone()) {
            Ok(()) => log!("INFO:   Audio initialized"),
            Err(e) => log!("INFO:     Couldn't turn on audio.  {e}"),
        }
    }
}

// ---- what the scripts ask for

impl Game {
    /// Plays a sound, where the current object is.
    pub fn play_object_sound(&mut self, file: Ptr, pitch: u16, volume: i32) {
        let mut falloff_volume = volume as u8;
        let mut pan = 128;
        if self.current_character().is_some() || self.current_particle().is_some() {
            // We're dealing with a character or particle, so do volume falloff with distance...
            let object = self.current_object();
            let x = self.mem.get(object.x()) - self.mem.f32(TARGET_XYZ);
            let y = self.mem.get(object.y()) - self.mem.f32(TARGET_XYZ + 4);
            let z = self.mem.get(object.z()) - self.mem.f32(TARGET_XYZ + 8);

            // Should be full volume at 50 feet...
            let loudest = volume as f32;
            falloff_volume = (loudest * 2500.0 / (x * x + y * y + z * z)).max(0.0).min(loudest) as i32 as u8;

            // Now figger pan based on side dot...
            let side = self.display.camera_side_xyz[X] * x + self.display.camera_side_xyz[Y] * y;
            pan = (128.0 + side * 5.0).max(0.0).min(255.0) as i32 as u8;
        }
        self.play_effect(file, pitch, falloff_volume, pan, Duration::Once);
    }

    /// Plays a sound in a fully specified way.  The loop data can be NULL.
    pub fn play_mega_sound(&mut self, file: Ptr, pitch: u16, volume: u8, pan: u8, loop_data: Ptr) {
        let duration = if loop_data == NULL {
            Duration::Once
        } else {
            let [time_high, time_low, fade, start @ ..]: [u8; 6] =
                std::array::from_fn(|i| self.mem[loop_data + i as u32]);
            Duration::new(u16::from_be_bytes([time_high, time_low]), fade, start, SIXTEENTH)
        };
        self.play_effect(file, pitch, volume, pan, duration);
    }

    fn play_effect(&mut self, file: Ptr, pitch: u16, volume: u8, pan: u8, duration: Duration) {
        let volume = scale(volume, self.sound.effect_volume);
        #[cfg(test)]
        TEST_EFFECTS.with(|trace| {
            if let Some(events) = trace.borrow_mut().as_mut() {
                events.push((self.script.current_object_data, file, pitch, volume));
            }
        });
        self.sound.play(&self.mem, file, Settings { delay: 0, volume, pan, pitch, duration });
    }

    /// Changes the volume of an endless sound, if it isn't louder already.  The low 6 bits are its channel, and the
    /// others are the volume.
    pub fn distance_sound(&mut self, channel_and_volume: i32) {
        // !!!BAD!!!
        // !!!BAD!!!  Finish me...  Distance check for new_volume...  Left and right are always the same...
        // !!!BAD!!!
        if let Some(channel) = &mut self.sound.channels[channel_and_volume as usize % MAX_CHANNEL] {
            channel.want_volume(channel_and_volume >> 6);
        }
    }

    /// Starts a song, or stops the music.  The start is in seconds.
    pub fn play_music(&mut self, file: Ptr, start: u16, mode: u8) {
        self.sound.song = None;
        self.sound.mixer.lock().unwrap().take_time();
        if file == NULL || mode == MUSIC_STOP || self.sound.music_volume <= 2 {
            return;
        }
        let song = Song::new(&self.mem, file, start, mode == MUSIC_ONCE, |name| {
            match self.sdf_find_filetype(name, SDF_FILE_IS_RAW) {
                NULL => {
                    log!("ERROR:  Instrument file {}.RAW couldn't be found", self.mem.str(name));
                    NULL
                }
                index => self.sdf_index_get_data(index),
            }
        });
        self.sound.song = Some(song);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_take_channels() {
        let mut game = Box::<Game>::default();
        let file = game.mem.malloc(100);
        game.mem.set_u32(file, 48);
        let used = |game: &Game| MAX_CHANNEL - game.sound.free.len();
        // Too quiet, or without a file
        game.play_mega_sound(file, 256, 2, 128, NULL);
        game.play_mega_sound(NULL, 256, 255, 128, NULL);
        assert_eq!(used(&game), 0);
        // The scripts expect their first sound to have the last channel
        game.play_mega_sound(file, 256, 255, 128, NULL);
        assert!(game.sound.channels[MAX_CHANNEL - 1].is_some());
        for _ in 0..MAX_CHANNEL + 5 {
            game.play_mega_sound(file, 256, 255, 128, NULL);
        }
        assert_eq!(used(&game), MAX_CHANNEL);
        game.sound.update(&game.mem);
        assert_eq!(used(&game), 0);

        game.play_mega_sound(file, 256, 255, 128, NULL);
        game.sound.stop_sounds();
        assert_eq!((used(&game), game.sound.free[MAX_CHANNEL - 1]), (0, MAX_CHANNEL as u8 - 1));
    }

    #[test]
    fn music_starts_and_stops() {
        let mut game = Box::<Game>::default();
        let file = game.mem.malloc(100);
        game.mem.set_str(file, "0 INSTRUMENTS");
        game.mem.set_str(file + 16, "1 NOTES");
        game.play_music(file, 0, 2);
        assert!(game.sound.song.is_some());
        game.play_music(file, 0, MUSIC_STOP);
        assert!(game.sound.song.is_none());
        for (volume, plays) in [(2, false), (3, true)] {
            game.sound.music_volume = volume;
            game.play_music(file, 0, 2);
            assert_eq!(game.sound.song.is_some(), plays);
        }
        game.play_music(NULL, 0, 2);
        assert!(game.sound.song.is_none());
    }
}
