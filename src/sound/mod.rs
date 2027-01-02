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
    static TEST_MUSIC: std::cell::RefCell<Option<Vec<(Ptr, u16, u8)>>> = const { std::cell::RefCell::new(None) };
    static TEST_EFFECTS: std::cell::RefCell<Option<Vec<TestSoundEffect>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn trace_test_effects(enabled: bool) -> Vec<TestSoundEffect> {
    TEST_EFFECTS.with(|trace| trace.replace(enabled.then(Vec::new)).unwrap_or_default())
}

#[cfg(test)]
pub(crate) fn trace_test_music(enabled: bool) -> Vec<(Ptr, u16, u8)> {
    TEST_MUSIC.with(|trace| trace.replace(enabled.then(Vec::new)).unwrap_or_default())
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
    selection: Option<(Ptr, u16, u8)>,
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
            selection: None,
            effect_volume: 255,
            music_volume: 255,
            flip_sides: false,
        }
    }
}

impl SoundState {
    fn play(&mut self, mem: &Mem, file: Ptr, mut settings: Settings, music: bool) {
        if file == NULL || settings.volume <= 2 {
            return;
        }
        if let Some(number) = self.free.pop() {
            if self.flip_sides {
                settings.pan = !settings.pan;
            }
            let channel = Channel::new(mem, file, settings);
            self.channels[number as usize] = Some(if music { channel.into_music() } else { channel });
            #[cfg(test)]
            self.test_played.push(file);
        }
    }

    #[cfg(test)]
    pub fn take_test_played(&mut self) -> Vec<Ptr> {
        std::mem::take(&mut self.test_played)
    }

    #[cfg(test)]
    pub(crate) fn test_music_selection(&self) -> Option<(Ptr,u16,u8)> {
        self.selection
    }

    /// Stops all sounds, but not the song.
    pub fn stop_sounds(&mut self) {
        self.channels = [const { None }; MAX_CHANNEL];
        self.free = (0..MAX_CHANNEL as u8).collect();
        self.mixer.lock().unwrap().clear_sounds();
    }

    pub fn stop_music(&mut self) {
        self.song = None;
        self.selection = None;
        for (number, slot) in self.channels.iter_mut().enumerate() {
            if slot.as_ref().is_some_and(Channel::is_music) {
                *slot = None;
                self.free.push(number as u8);
            }
        }
        let mut mixer = self.mixer.lock().unwrap();
        mixer.finish_music();
        mixer.take_time();
    }

    /// Has to be called in every frame.
    pub fn update(&mut self, mem: &Mem) {
        let mixer = self.mixer.clone();
        let mut mixer = mixer.lock().unwrap();
        mixer.set_music_volume(self.music_volume);

        if let Some(mut song) = self.song.take() {
            for (delay, note) in song.play(mem, mixer.take_time()) {
                // The music ring holds unscaled notes. The slider changes
                // already queued music at playback, not only the next note.
                let volume = note.volume;
                let Note { sound, pan, pitch, duration, .. } = note;
                self.play(mem, sound, Settings { delay, volume, pan, pitch, duration }, true);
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
        let pos=if self.current_character().is_some()||self.current_particle().is_some(){
            let obj=self.current_object();Some([self.mem.get(obj.x()),self.mem.get(obj.y()),self.mem.get(obj.z())])
        }else{None};
        self.network_note_effect(file,pitch,volume.clamp(0,255)as u8,128,pos);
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
        if loop_data==NULL{self.network_note_effect(file,pitch,volume,pan,None);}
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
        self.sound.play(&self.mem, file, Settings { delay: 0, volume, pan, pitch, duration }, false);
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
        self.network_note_music(file,start,mode);
        // A fade/load can request the same desert track again. Keep its
        // playback position while that looping selection is still active.
        if mode > MUSIC_ONCE
            && self.sound.music_volume > 2
            && self.sound.song.is_some()
            && self.sound.selection == Some((file, start, mode))
            && ["DESAMB", "DESOASIS", "DESMIRAG", "DESTOMB", "WTMAPP", "WTMEXP", "WTMCITY", "WTMSENT", "WTMARCA", "HKBATTLE"]
                .iter()
                .any(|name| {
                    let index = self.sdf_find_filetype(name, SDF_FILE_IS_MUS as u8);
                    index != NULL && self.sdf_index_get_data(index) == file
                })
        {
            return;
        }
        self.sound.stop_music();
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
        self.sound.selection = Some((file, start, mode));
        #[cfg(test)]
        TEST_MUSIC.with(|trace| {
            if let Some(events) = trace.borrow_mut().as_mut() {
                events.push((file, start, mode));
            }
        });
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

#[cfg(test)]
mod desert_music_tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    // Regression: changing a 90-second streamed score must not leave its note
    // channel alive while the newly selected score is scheduled.
    #[test]
    fn desert_music_replacement_drops_old_channel_and_buffer() {
        let mut room = TestRoom::new();
        let first = room.file("DESAMB", SDF_FILE_IS_MUS as u8);
        let second = room.file("DESOASIS", SDF_FILE_IS_MUS as u8);
        room.play_music(first, 0, 2);
        let mixer = room.sound.mixer.clone();
        let mut silent = [0i16; 2048];
        mixer.lock().unwrap().read(&mut silent);
        let game = &mut *room;
        game.sound.update(&game.mem);
        assert!(game.sound.channels.iter().any(Option::is_some));
        game.play_music(second, 0, 2);
        assert!(game.sound.channels.iter().all(Option::is_none), "old 90-second music channel survives track change");
        let mut tail = vec![0i16; 18_000];
        mixer.lock().unwrap().read(&mut tail);
        assert!(tail[220..].iter().all(|sample| *sample == 0), "old score leaked beyond the transition fade");
    }
    #[test]
    fn authorized_desert_tracks_play_at_natural_pitch_and_repeat_exactly() {
        let mut room = TestRoom::new();
        for name in ["DESAMB", "DESOASIS", "DESMIRAG", "DESTOMB"] {
            let raw = room.file(name, SDF_FILE_IS_RAW);
            let music = room.file(name, SDF_FILE_IS_MUS as u8);
            room.play_music(music, 0, 2);
            let mut song = room.sound.song.take().expect("music didn't start");
            let first = song.play(&room.mem, 1);
            assert_eq!(first.len(), 1);
            assert_eq!(first[0].1.sound, raw);
            assert_eq!(first[0].1.pitch, 256);
            assert_eq!(first[0].1.volume, 120);
            assert_eq!(first[0].1.duration, Duration::Once);
            assert!(song.play(&room.mem, 1_984_498).is_empty());
            let next = song.play(&room.mem, 2);
            assert_eq!(next.len(), 1, "{name} exact loop");
            assert_eq!(next[0].1.sound, raw);
            assert_eq!(room.mem.u32(raw), 1_984_500);
        }
    }
    #[test]
    fn authorized_tower_tracks_repeat_exactly_without_restarting_or_overlapping() {
        let mut room = TestRoom::new();
        for (name, samples) in [
            ("WTMAPP", 1_323_000),
            ("WTMEXP", 1_984_500),
            ("WTMCITY", 1_984_500),
            ("WTMSENT", 1_984_500),
            ("WTMARCA", 1_984_500),
        ] {
            let raw = room.file(name, SDF_FILE_IS_RAW);
            let music = room.file(name, SDF_FILE_IS_MUS as u8);
            room.play_music(music, 0, 2);
            assert!(music_files(&room).is_empty());
            let mut song = room.sound.song.take().expect("music didn't start");
            let first = song.play(&room.mem, 1);
            assert_eq!(first.len(), 1);
            assert_eq!(first[0].1.sound, raw);
            assert_eq!(first[0].1.pitch, 256);
            assert_eq!(first[0].1.volume, 120);
            assert_eq!(first[0].1.duration, Duration::Once);
            assert!(song.play(&room.mem, samples - 2).is_empty());
            let next = song.play(&room.mem, 2);
            assert_eq!(next.len(), 1, "{name} exact loop");
            let ogg = room.sdf_find_filetype(name, SDF_FILE_IS_OGG);
            assert_ne!(ogg, NULL);
            let bytes = room.sdf_read_unsigned_int(ogg + 4) & 0x00ff_ffff;
            let data = room.sdf_index_get_data(ogg);
            let mut decoder =
                lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(room.mem.slice(data, bytes))).unwrap();
            assert_eq!(decoder.ident_hdr.audio_channels, 1);
            assert_eq!(decoder.ident_hdr.audio_sample_rate, 22050);
            let mut decoded = 0usize;
            while let Some(block) = decoder.read_dec_packet_generic::<Vec<Vec<f32>>>().unwrap() {
                decoded += block[0].len();
            }
            assert_eq!(decoder.get_last_absgp(), Some(samples as u64));
            assert!(decoded.abs_diff(samples as usize) <= 512);
            println!(
                "{name}: exact OGG granule {samples}, original decoded {decoded}, effective RAW {}",
                room.mem.u32(raw)
            );
            assert_eq!(room.mem.u32(raw), samples as u32);
            room.sound.stop_music();
            room.play_music(music, 0, 2);
            expect_track(&mut room, name);
            let slot = room.sound.channels.iter().position(|x| x.as_ref().is_some_and(Channel::is_music)).unwrap();
            room.play_music(music, 0, 2);
            assert!(room.sound.channels[slot].as_ref().is_some_and(Channel::is_music), "same track restarted");
            expect_track(&mut room, name);
        }
    }

    fn music_files(room: &TestRoom) -> Vec<Ptr> {
        room.sound.channels.iter().flatten().filter(|c| c.is_music()).map(Channel::raw_file).collect()
    }

    fn pump(room: &mut TestRoom) {
        let mixer = room.sound.mixer.clone();
        mixer.lock().unwrap().read(&mut [0i16; 2048]);
        let game = &mut **room;
        game.sound.update(&game.mem);
    }

    fn expect_track(room: &mut TestRoom, name: &str) {
        let music = room.file(name, SDF_FILE_IS_MUS as u8);
        let raw = room.file(name, SDF_FILE_IS_RAW);
        assert_eq!(room.sound.selection.map(|s| s.0), Some(music), "{name} selected");
        pump(room);
        assert_eq!(music_files(room), [raw], "{name} must have one live track");
    }

    #[test]
    fn tower_music_real_campaign_and_test_game_no_overlap() {
        let mut room = TestRoom::new();
        let tracks = [
            ("WIZAPP0", "WTMAPP"),
            ("WIZTWN0", "WTMEXP"),
            ("WIZSCR00", "WTMEXP"),
            ("WIZLAB00", "WTMEXP"),
            ("WIZRUN00", "WTMEXP"),
            ("WIZBOSS0", "WTMSENT"),
            ("WIZCITY0", "WTMCITY"),
            ("WIZARC00", "WTMEXP"),
            ("WIZAVY00", "WTMEXP"),
            ("WIZREL00", "WTMEXP"),
            ("WIZAST00", "WTMEXP"),
            ("WIZBOSS1", "WTMARCA"),
        ];
        for count in [1usize, 2, 4] {
            room.sound.stop_music();
            room.input.player_device_type = std::array::from_fn(|i| if i < count { (i + 1) as u8 } else { 0 });
            let test = room.file("WTEST", SDF_FILE_IS_RUN);
            let window = Window::from_ptr(room.obj_spawn(WINDOW, 0., 0., 1., test, 65535)).unwrap();
            room.fast_run_script(test, FAST_FUNCTION_REFRESH, window.ptr());
            assert_ne!(room.call_as(window.ptr(), "WTEST.GO", &[21]), 0);
            finish_fade(&mut room);
            expect_track(&mut room, "WTMAPP");
            let rooms: Vec<_> = tracks
                .iter()
                .map(|(name, _)| {
                    let srf = room.file(name, SDF_FILE_IS_SRF);
                    (0..room.map.num_map_room as i32)
                        .find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(srf as i32))
                        .unwrap()
                })
                .collect();
            for i in 1..tracks.len() {
                let old = tracks[i - 1].1;
                let now = tracks[i].1;
                let slot = room.sound.channels.iter().position(|s| s.as_ref().is_some_and(Channel::is_music)).unwrap();
                room.call("PGAMEMUS.MUSIC", &[rooms[i - 1], rooms[i]]);
                if old == now {
                    assert!(room.sound.channels[slot].as_ref().is_some_and(Channel::is_music), "exploration restarted");
                }
                expect_track(&mut room, now);
            }
            // Campaign map ordering is independent of the approved Test
            // Game browse order (its city appears immediately after entry).
            // Re-enter the real Tower start, then traverse every F3 scenario
            // via stable ID and exact matching authored SRF.
            assert_ne!(room.call_as(window.ptr(),"WTEST.GO",&[21]),0);
            finish_fade(&mut room);
            expect_track(&mut room,"WTMAPP");
            for i in [6usize,1,2,3,4,5,7,8,9,10,11] {
                let now=tracks[i].1;
                room.input.window_key_pressed[60] = true;
                room.fast_run_script(test, FAST_FUNCTION_REFRESH, window.ptr());
                room.input.window_key_pressed[60] = false;
                let actual = room.map.map_current_room as i32;
                let scenario = (21 + i) as i32;
                let fitting = room.call("WTEST.ISFITTING", &[actual, scenario]);
                let actual_srf = room.map_get(actual, MAP_ROOM_SRF);
                let actual_name = tracks
                    .iter()
                    .find(|(name, _)| actual_srf == Some(room.file(name, SDF_FILE_IS_SRF) as i32))
                    .map_or("other", |(name, _)| *name);
                println!("Tower F3 players={count}, scenario={scenario}, actual room={actual} {actual_name}, expected {}, fitting={fitting}", tracks[i].0);
                assert_eq!(fitting, 1, "Tower F3 scenario {scenario}, player count {count}, actual {actual_name}");
                assert_eq!(actual_name,tracks[i].0,"exact authored Tower room");
                assert!(room.sound.selection.is_none() && music_files(&room).is_empty());
                finish_fade(&mut room);
                expect_track(&mut room, now);
                assert_eq!((0..4).filter(|i| room.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2) != 65535).count(), count);
            }
            let abyss = (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_AREA) == Some(7)).unwrap();
            let last=room.map.map_current_room as i32;
            room.call("PGAMEMUS.MUSIC", &[last, abyss]);
            assert!(music_files(&room).is_empty());
            assert_ne!(room.sound.selection.map(|s| s.0), Some(room.file("WTMARCA", SDF_FILE_IS_MUS as u8)));
            room.obj_destroy(window.ptr());
        }
    }
    fn finish_fade(room: &mut TestRoom) {
        let script = room.file("WFADER", SDF_FILE_IS_RUN);
        let fader = Window::from_ptr(room.find_window(script, MAX_CHARACTER as i32)).unwrap();
        // Execute the real end of the standard fade, without opening a window
        // or playing through the device.
        room.mem.set(fader.stat(1), 256);
        room.fast_run_script(script, FAST_FUNCTION_REFRESH, fader.ptr());
    }

    #[test]
    fn desert_music_survives_test_game_and_normal_room_changes_for_all_players() {
        let mut room = TestRoom::new();
        for num_players in [1usize, 2, 4] {
            room.sound.stop_music();
            room.input.player_device_type = std::array::from_fn(|i| if i < num_players { (i + 1) as u8 } else { 0 });
            let test = room.file("WTEST", SDF_FILE_IS_RUN);
            let window = Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, 1.0, test, 65535)).unwrap();
            room.fast_run_script(test, FAST_FUNCTION_REFRESH, window.ptr());
            assert_ne!(room.call_as(window.ptr(), "WTEST.GO", &[16]), 0);
            assert_eq!((0..4).filter(|i| room.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2) != 65535).count(), num_players);
            finish_fade(&mut room);
            expect_track(&mut room, "DESAMB");

            for (scenario, name) in [(17, "DESOASIS"), (18, "DESMIRAG"), (19, "DESTOMB"), (20, "DESAMB")] {
                room.input.window_key_pressed[60] = true; // Test Game F3.
                room.fast_run_script(test, FAST_FUNCTION_REFRESH, window.ptr());
                room.input.window_key_pressed[60] = false;
                assert_eq!(room.call("WTEST.ISFITTING", &[room.map.map_current_room as i32, scenario]), 1);
                assert!(room.sound.selection.is_none() && music_files(&room).is_empty(), "old score during fade");
                finish_fade(&mut room);
                expect_track(&mut room, name);
                assert_eq!(
                    (0..4).filter(|i| room.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2) != 65535).count(),
                    num_players
                );
            }

            // Two actual campaign templates share the exploration track. The
            // normal CDOOR event calls this same selector with old/new rooms.
            let common: Vec<_> = ["DESERT00", "DESERT01"]
                .into_iter()
                .map(|name| {
                    let srf = room.file(name, SDF_FILE_IS_SRF);
                    (0..room.map.num_map_room as i32)
                        .find(|&i| room.map_get(i, MAP_ROOM_SRF) == Some(srf as i32))
                        .unwrap()
                })
                .collect();
            let old_slot =
                room.sound.channels.iter().position(|slot| slot.as_ref().is_some_and(Channel::is_music)).unwrap();
            room.call("PGAMEMUS.MUSIC", &[common[0], common[1]]);
            room.call("PGAMEMUS.MUSIC", &[common[1], common[1]]);
            assert!(
                room.sound.channels[old_slot].as_ref().is_some_and(Channel::is_music),
                "same exploration track restarted"
            );
            expect_track(&mut room, "DESAMB");

            let legacy =
                (0..room.map.num_map_room as i32).find(|&i| room.call("MAPGEN.GETROOMAREA", &[i]) == 4).unwrap();
            room.call("PGAMEMUS.MUSIC", &[common[1], legacy]);
            assert!(music_files(&room).is_empty(), "desert score survived campaign exit");
            assert_ne!(room.sound.selection.map(|s| s.0), Some(room.file("DESAMB", SDF_FILE_IS_MUS as u8)));
            assert!(room.sound.selection.is_some(), "legacy score wasn't selected");

            // Restore an exploration track, then leave via the actual pause
            // menu command. Ordinary pause itself keeps the score.
            room.call("PGAMEMUS.MUSIC", &[legacy, common[0]]);
            expect_track(&mut room, "DESAMB");
            room.engine.pause_active = 1;
            expect_track(&mut room, "DESAMB");
            room.engine.pause_active = 0;
            let pause = room.file("WPAUSE", SDF_FILE_IS_RUN);
            let p = room.obj_spawn(WINDOW, 0.0, 0.0, 1.0, pause, 65535);
            room.call_as(p, "WPAUSE.LEAVE", &[]);
            // WPAUSE.Leave stops gameplay music then WMAIN.Spawn immediately
            // selects the approved original title music. No old channel may
            // survive, and pumping audio must yield only that real title.
            assert!(music_files(&room).is_empty());
            assert_ne!(room.find_window(room.file("WMAIN",SDF_FILE_IS_RUN),MAX_CHARACTER as i32),NULL);
            // GOODNITE is a native sequenced MUS, unlike the regional
            // one-note same-name OGG wrappers. It contains 103 notes of
            // the original -XYLO4 instrument, no GOODNITE.RAW resource.
            let title=room.file("GOODNITE",SDF_FILE_IS_MUS as u8);
            let instrument=room.file("-XYLO4",SDF_FILE_IS_RAW);
            assert_eq!(room.sound.selection.map(|s|s.0),Some(title));
            pump(&mut room);
            let instruments=music_files(&room);
            assert!(!instruments.is_empty() && instruments.iter().all(|&raw|raw==instrument),
                "main menu must play only the genuine title instruments: {instruments:?}");
        }
    }

    #[test]
    fn hollow_final_ost_native_raw_duration_peak_and_single_channel() {
        let mut room=TestRoom::new();
        for (name,samples,mode) in [("HKBATTLE",2_646_000u32,2u8),("HKVICTRY",1_323_000,1)] {
            let raw=room.file(name,SDF_FILE_IS_RAW);
            let mus=room.file(name,SDF_FILE_IS_MUS as u8);
            assert_eq!(room.mem.u32(raw),samples);
            let peak=(0..samples).map(|i| room.mem.i16(raw+4+i*2).unsigned_abs()).max().unwrap();
            assert!(peak>1000 && peak<32767,"native decoded score must be audible without clipping: {name} {peak}");
            let duration=u16::from_be_bytes([room.mem[mus+50],room.mem[mus+51]]) as u32;
            assert_eq!(duration*900,samples,"native note and sample durations must coincide");
            if mode==2 {
                let seam=(i32::from(room.mem.i16(raw+4))-i32::from(room.mem.i16(raw+4+(samples-1)*2))).abs();
                assert!(seam<2000,"battle loop seam {seam}");
            }
            room.play_music(mus,0,mode);
            expect_track(&mut room,name);
            if mode==2 {
                room.play_music(mus,0,mode);
                expect_track(&mut room,name);
            }
        }
    }

    #[test]
    fn desert_walks_are_quiet_but_every_species_keeps_combat_sounds() {
        let mut room = TestRoom::new();
        let attacks = ["DS0CLAW", "DS1CHARG", "DS2BITE", "DS3BITE", "DS4DIVE", "DS5SNAP", "DS6ATK", "DS7BLAST"];
        for (kind, attack) in attacks.into_iter().enumerate() {
            let ch = room.spawn("CDSMOB", [0.0, 0.0], TEAM_MONSTER, (kind as u8) * 32);
            room.sound.stop_sounds();
            room.mem[ch.action()] = ACTION_WALK;
            if kind == 4 {
                room.mem[ch.ai_state()] = 1;
            } // Vulture on ground.
            for frame in 0..=140 {
                room.engine.main_game_frame = frame;
                room.call_for(ch, "CDSMOB.REFRESH", &[]);
            }
            assert!(room.sound.channels.iter().all(Option::is_none), "{kind}: repetitive movement cue");
            room.call_for(ch, "CDSMOB.ATTACKSOUND", &[kind as i32, ACTION_BASH_LEFT as i32]);
            let raw = room.file(attack, SDF_FILE_IS_RAW);
            assert!(room.sound.channels.iter().flatten().any(|c| c.raw_file() == raw), "{kind}: attack cue");
            room.sound.stop_sounds();
            let hurt = room.file(&format!("DS{kind}HURT"), SDF_FILE_IS_RAW);
            room.tell(ch, EVENT_DAMAGED);
            assert!(room.sound.channels.iter().flatten().any(|c| c.raw_file() == hurt), "{kind}: hurt cue");
            room.sound.stop_sounds();
            room.mem[ch.hits()] = 0;
            room.tell(ch, EVENT_DAMAGED);
            let dead = room.file(&format!("DS{kind}DEAD"), SDF_FILE_IS_RAW);
            assert!(room.sound.channels.iter().flatten().any(|c| c.raw_file() == dead), "{kind}: death cue");
            room.object.main_character_on[ch.number() as usize] = 0;
        }
    }
}

#[cfg(test)]
mod title_music_tests {
    use super::*;
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;

    #[test]
    fn main_menu_plays_original_title_track_respects_user_volume() {
        let mut room = TestRoom::new();
        let music = room.file("GOODNITE", SDF_FILE_IS_MUS as u8);
        let main = room.file("WMAIN", SDF_FILE_IS_RUN);
        room.sound.music_volume = 100;
        room.obj_spawn(WINDOW,200.,150.,1.,main,MAX_WINDOW as u16);
        assert_eq!(room.sound.selection,Some((music,room.mem[music+26] as u16,2)));
        assert!(room.sound.song.is_some());
        room.play_music(NULL,0,MUSIC_STOP);
        room.sound.music_volume=0;
        room.obj_spawn(WINDOW,200.,150.,1.,main,MAX_WINDOW as u16);
        assert!(room.sound.song.is_none(), "user mute must be honored");
    }
}