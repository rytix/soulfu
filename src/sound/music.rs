// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! A song that is being played.  The MUS files have a line of 16 letters that starts with the number of
//! instruments, 16 bytes for each one, the same kind of line for the number of notes, and 8 bytes for each note.

use super::channel::Duration;
use crate::base::mem::Mem;
use crate::prelude::*;

/// How many samples 1/16 of a second has, at 22050 for each side.  Times are in this unit when the tempo is 100
pub const SIXTEENTH: i32 = 1378;
/// Notes are started this many samples before it's their time
const EARLY: i32 = 8192;
/// How fast each note is played: 24 notes are 2 octaves
const PITCHES: [u16; 32] = [
    512, 484, 455, 430, 405, 383, 362, 341, 322, 304, 287, 271, 256, 242, 228, 215, 203, 192, 181, 171, 161, 152, 144,
    135, 128, 0, 0, 0, 0, 0, 0, 0,
];

pub struct Note {
    time: u16,
    pub duration: Duration,
    /// NULL if there isn't any
    pub sound: Ptr,
    pub volume: u8,
    pub pitch: u16,
    pub pan: u8,
}

pub struct Song {
    // Both are read when they're needed, because the music editor can change them while the song plays
    instruments: Ptr,
    notes: Ptr,
    note_count: u32,
    /// The sound of each instrument
    sounds: Vec<Ptr>,
    /// How many samples a unit of time takes
    tempo: i32,
    /// The song is over at the end, instead of going back
    once: bool,
    /// Where it goes back to: the time in samples, and the note
    loop_time: i32,
    loop_note: u32,
    /// How many samples were played
    time: i32,
    next: u32,
}

impl Song {
    /// The start is in seconds.  Songs that are played once start there, and the other ones go back there.
    pub fn new(mem: &Mem, file: Ptr, start: u16, once: bool, find_sound: impl Fn(Ptr) -> Ptr) -> Self {
        let read_count = |line: Ptr| mem.scan_int(line).unwrap_or(0).max(0) as u32;
        let instruments = file + 16;
        let instrument_count = read_count(file);
        let notes = instruments + instrument_count * 16 + 16;
        let note_count = read_count(notes - 16);
        let tempo = match mem[instruments + 9] as i32 {
            _ if instrument_count == 0 => SIXTEENTH,
            0 => SIXTEENTH,
            percent => 137813 / percent,
        };

        let start = start * 16;
        // The one before the start, if it doesn't have a note of its own
        let loop_note = match start {
            0 => 0,
            _ => (0..note_count).find(|i| mem_u16(mem, notes + i * 8) >= start).unwrap_or(note_count.max(1) - 1),
        };
        let loop_time = start as i32 * tempo;
        let (time, next) = if once { (loop_time, loop_note) } else { (0, 0) };
        let sounds = (0..instrument_count).map(|i| find_sound(instruments + i * 16)).collect();
        Self { instruments, notes, note_count, sounds, tempo, once, loop_time, loop_note, time, next }
    }

    /// Moves the song forward, and gives the notes that have to start, with the number of samples until then.
    pub fn play(&mut self, mem: &Mem, samples: i32) -> Vec<(i32, Note)> {
        self.time += samples;
        let mut notes = vec![];
        while self.next < self.note_count {
            let note = self.read_note(mem, self.next);
            let time = note.time as i32 * self.tempo;
            if time >= self.time {
                break;
            }
            notes.push((EARLY + time - self.time, note));
            self.next += 1;
        }
        if self.next == self.note_count && self.note_count > 0 && !self.once {
            // Go back when the last note ends
            let last = self.notes + (self.note_count - 1) * 8;
            let end = (mem_u16(mem, last) as i32 + mem_u16(mem, last + 2) as i32) * self.tempo;
            self.time += self.loop_time - end;
            self.next = self.loop_note;
        }
        notes
    }

    pub fn is_over(&self) -> bool {
        self.next == self.note_count
    }

    fn read_note(&self, mem: &Mem, number: u32) -> Note {
        let data = self.notes + number * 8;
        let [instrument, volume, pitch, pan] = std::array::from_fn(|i| mem[data + 4 + i as u32]);
        let sound = self.sounds.get(instrument as usize).copied().unwrap_or(NULL);
        let fade = self.instruments + instrument as u32 * 16 + 12;
        let [fade, start @ ..] = if sound == NULL { [0; 4] } else { std::array::from_fn(|i| mem[fade + i as u32]) };
        Note {
            time: mem_u16(mem, data),
            duration: Duration::new(mem_u16(mem, data + 2), fade, start, self.tempo),
            sound,
            volume,
            pitch: PITCHES[pitch as usize % PITCHES.len()],
            pan,
        }
    }
}

/// The files have the high byte first.
fn mem_u16(mem: &Mem, at: Ptr) -> u16 {
    u16::from_be_bytes([mem[at], mem[at + 1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A song with a tempo of 200 and 2 instruments, but the second one doesn't have a sound.
    fn song(notes: &[[u8; 8]], start: u16, once: bool) -> (Mem, Song) {
        let mut mem = Mem::new(16);
        let file = mem.malloc(64 + notes.len() as u32 * 8);
        let lines = ["2 INSTRUMENTS  ", "ONE", "TWO", &format!("{} NOTES", notes.len())];
        for (at, line) in (file..).step_by(16).zip(lines) {
            mem.set_str(at, line);
        }
        mem.slice_mut(file + 16 + 9, 7).copy_from_slice(&[200, 0, 0, 9, 0, 0, 5]);
        mem.slice_mut(file + 64, notes.len() as u32 * 8).copy_from_slice(notes.as_flattened());
        let song = Song::new(&mem, file, start, once, |name| if mem.str(name) == "ONE" { 1234 } else { NULL });
        (mem, song)
    }

    /// The delay and the volume of each note that has to start.
    fn play(song: &mut Song, mem: &Mem, samples: i32) -> Vec<(i32, u8)> {
        song.play(mem, samples).into_iter().map(|(delay, note)| (delay, note.volume)).collect()
    }

    const UNIT: i32 = 137813 / 200;
    const NOTES: [[u8; 8]; 3] = [[0, 0, 0, 4, 0, 1, 12, 128], [0, 20, 0, 4, 1, 2, 0, 0], [1, 0, 1, 0, 9, 3, 24, 255]];

    #[test]
    fn notes_have_everything_that_a_sound_needs() {
        let (mem, song) = song(&NOTES, 0, false);
        let [first, second, third] = [0, 1, 2].map(|i| song.read_note(&mem, i));
        let fading = Duration::Fading { samples: 4 * UNIT as u32, fade: 9, loop_start: 5 };
        assert_eq!((first.sound, first.pitch, first.pan, first.duration), (1234, 256, 128, fading));
        assert_eq!((second.sound, second.pitch, second.pan, second.duration), (NULL, 512, 0, Duration::Once));
        assert_eq!((third.sound, third.pitch, third.pan, third.time), (NULL, 128, 255, 256));
    }

    #[test]
    fn songs_go_back_to_their_start() {
        let (mem, mut song) = song(&NOTES, 1, false);
        assert_eq!(play(&mut song, &mem, 0), []);
        assert_eq!(play(&mut song, &mem, 10), [(EARLY - 10, 1)]);
        assert_eq!(play(&mut song, &mem, 20 * UNIT - 10), []);
        assert_eq!(play(&mut song, &mem, 1), [(EARLY - 1, 2)]);
        assert_eq!(play(&mut song, &mem, 236 * UNIT), [(EARLY - 1, 3)]);
        // The last note takes 256 units, and the song goes on 16 units after its start: 4 before the second note
        assert!(!song.is_over());
        assert_eq!(play(&mut song, &mem, 260 * UNIT - 1), []);
        assert_eq!(play(&mut song, &mem, 1), [(EARLY - 1, 2)]);
    }

    #[test]
    fn songs_can_be_played_once_from_anywhere() {
        let (mem, mut middle) = song(&NOTES, 1, true);
        assert_eq!(play(&mut middle, &mem, 4 * UNIT + 1), [(EARLY - 1, 2)]);
        assert!(!middle.is_over());
        assert_eq!(play(&mut middle, &mem, 300 * UNIT).len(), 1);
        assert!(middle.is_over());

        // After the last note
        let (mem, mut end) = song(&NOTES, 100, true);
        assert_eq!(play(&mut end, &mem, 1).len(), 1);
        assert!(end.is_over());
        assert!(song(&[], 5, false).1.is_over());
    }
}
