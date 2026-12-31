// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Builds datafile.sdf from the loose files in the datadir and language folders.

use super::datafile::{sdf_load_reserve, sdf_needs_decode};
use super::language::Language;
use crate::prelude::*;
use std::path::{Path, PathBuf};

/// Every kind of file in the archive.  Compiled scripts and languages are made from others...
const FILE_TYPES: [(&str, u8); 11] = [
    ("TXT", SDF_FILE_IS_TXT),
    ("JPG", SDF_FILE_IS_JPG),
    ("OGG", SDF_FILE_IS_OGG),
    ("SRF", SDF_FILE_IS_SRF),
    ("MUS", SDF_FILE_IS_MUS as u8),
    ("DAT", SDF_FILE_IS_DAT),
    ("SRC", SDF_FILE_IS_SRC),
    ("PCX", SDF_FILE_IS_PCX),
    ("DDD", SDF_FILE_IS_DDD),
    ("LAN", SDF_FILE_IS_LAN),
    ("RUN", SDF_FILE_IS_RUN),
];

/// Lines end with a zero in the archive, and there are no tabs.
fn convert_text(text: &[u8]) -> Vec<u8> {
    let mut converted: Vec<u8> = text
        .iter()
        .filter(|c| **c != b'\r')
        .map(|c| match c {
            b'\t' => b' ',
            b'\n' => 0,
            c => *c,
        })
        .collect();
    if converted.last() != Some(&0) {
        converted.push(0);
    }
    converted
}

fn list_folder(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let error = |e| format!("{}: {e}", folder.display());
    let entries = std::fs::read_dir(folder).map_err(error)?;
    let mut files = entries.map(|entry| Ok(entry.map_err(error)?.path())).collect::<Result<Vec<_>, String>>()?;
    files.sort();
    Ok(files)
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The name or the extension of a file, in capital letters.
fn capitals(part: Option<&std::ffi::OsStr>) -> String {
    part.unwrap_or_default().to_string_lossy().to_ascii_uppercase()
}

fn source_file_type(path: &Path) -> Option<u8> {
    let extension = capitals(path.extension());
    FILE_TYPES.iter().find_map(|(name, filetype)| {
        (*name == extension && ![SDF_FILE_IS_LAN, SDF_FILE_IS_RUN].contains(filetype)).then_some(*filetype)
    })
}

/// Count both the generated compiled scripts and the entries needed at game startup.
fn archive_index_reserve(files: &[PathBuf], languages: usize) -> Option<i32> {
    let mut packed = languages.checked_add(1)?;
    let mut decoded = 0usize;
    for filetype in files.iter().filter_map(|path| source_file_type(path)) {
        packed = packed.checked_add(if filetype == SDF_FILE_IS_SRC { 2 } else { 1 })?;
        decoded = decoded.checked_add(usize::from(sdf_needs_decode(filetype)))?;
    }
    sdf_load_reserve(packed, decoded)?;
    let legacy = files.len().checked_mul(2)?.checked_add(languages)?.checked_add(1)?;
    let required = packed.checked_add(decoded)?.checked_add(1)?;
    let limit = if required <= SDF_LEGACY_FILE_CAPACITY as usize {
        SDF_LEGACY_FILE_CAPACITY
    } else {
        SDF_MAX_FILES
    };
    Some(legacy.min(limit as usize) as i32)
}

impl Game {
    /// Compiles the scripts and writes everything to a new archive...
    pub fn build_archive(&mut self, data: &Path, languages: &Path, archive: &str) -> Result<(), String> {
        let files = list_folder(data)?;
        let mut languages = list_folder(languages)?;
        languages.retain(|path| capitals(path.extension()) == "JSON");

        // Leave room for the compiled scripts, and for the numbers of the texts
        let reserve = archive_index_reserve(&files, languages.len())
            .ok_or("The archive and its decoded files exceed the file pointer table")?;
        if !self.sdf_create(0) {
            return Err("sdf_create() failed".into());
        }
        self.datafile.sdf_extra_files = reserve;
        if !self.sdf_allocate() {
            return Err("sdf_allocate() failed".into());
        }
        for path in files {
            let Some(filetype) = source_file_type(&path) else { continue };
            let mut contents = read_file(&path)?;
            if [SDF_FILE_IS_TXT, SDF_FILE_IS_SRC].contains(&filetype) {
                contents = convert_text(&contents);
            }
            self.add_file(&capitals(path.file_stem()), filetype, &contents)?;
        }
        self.add_languages(&languages)?;
        self.datafile.sdf_is_loaded = 1;
        self.datafile.sdf_can_save = 1;

        // Each script needs to know the functions of all others before it can be compiled
        self.get_mainbuffer();
        if !(self.load_definitions() && self.make_script_headers(SDF_ALL) && self.compile_scripts(SDF_ALL)) {
            return Err("some scripts have errors, see the log".into());
        }
        self.sdf_flag_clear(SDF_FLAG_WAS_UPDATED);
        self.sort_index();
        let stack = self.mem.enter();
        let path = self.mem.alloca(archive.len() as u32 + 1);
        self.mem.fill(path, 0, archive.len() as u32 + 1);
        self.mem.slice_mut(path, archive.len() as u32).copy_from_slice(archive.as_bytes());
        let saved = self.sdf_save(path);
        self.mem.leave(stack);
        if !saved {
            return Err(format!("{archive} couldn't be written"));
        }
        Ok(())
    }

    fn add_file(&mut self, name: &str, filetype: u8, contents: &[u8]) -> Result<(), String> {
        let stack = self.mem.enter();
        let name_ptr = self.mem.alloca(16);
        self.mem.set_str(name_ptr, &name.chars().take(8).collect::<String>());
        let added = self.sdf_add_decoded(name_ptr, filetype, contents);
        self.mem.leave(stack);
        if added {
            Ok(())
        } else {
            Err(format!("{name}: no room"))
        }
    }

    /// Adds the texts in each language, and their numbers for the scripts...
    fn add_languages(&mut self, paths: &[PathBuf]) -> Result<(), String> {
        let read = |path: &PathBuf| {
            let language = Language::read(&read_file(path)?).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok((capitals(path.file_stem()), language))
        };
        let languages = paths.iter().map(read).collect::<Result<Vec<_>, String>>()?;
        let Some((_, english)) = languages.iter().find(|(name, _)| name == "ENGLISH") else {
            return Err("ENGLISH.json couldn't be found".into());
        };
        self.add_file("TEXTS", SDF_FILE_IS_TXT, &convert_text(english.definitions().as_bytes()))?;
        for (name, language) in &languages {
            let converted = if name == "PTBR" { language.convert_portuguese(english) } else { language.convert(english) };
            let (contents, missing) = converted.map_err(|e| format!("{name}.json: {e}"))?;
            if !missing.is_empty() {
                log!("INFO:   {name}.json doesn't have everything, so this is in English: {}", missing.join(", "));
            }
            self.add_file(name, SDF_FILE_IS_LAN, &contents)?;
        }
        Ok(())
    }

    /// Puts the files in alphabetical order...
    fn sort_index(&mut self) {
        let count = self.datafile.sdf_num_files as u32;
        let start = self.datafile.sdf_index;
        let mut entries: Vec<(String, [u8; 16], Ptr)> = (0..count)
            .map(|i| {
                let index = start + (i << 4);
                let entry: [u8; 16] = self.mem.slice(index, 16).try_into().unwrap();
                let name: String = entry[8..].iter().take_while(|c| **c != 0).map(|c| *c as char).collect();
                let extension =
                    FILE_TYPES.iter().find(|(_, filetype)| *filetype == entry[4] & 15).map_or("", |(name, _)| name);
                (format!("{name}.{extension}"), entry, self.sdf_index_get_data(index))
            })
            .collect();
        entries.sort();
        for (i, (_, entry, data)) in entries.into_iter().enumerate() {
            self.mem.slice_mut(start + ((i as u32) << 4), 16).copy_from_slice(&entry);
            self.sdf_set_file_data(i as i32, data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_counts_compiled_scripts_languages_and_decoded_files() {
        let paths = ["A.SRC", "A.RUN", "B.PCX", "C.DDD", "D.OGG", "E.JPG", "old.LAN", "notes.md"].map(PathBuf::from);
        assert_eq!(archive_index_reserve(&paths, 2), Some(19));
        // Each PCX has a packed entry and a decoded entry. The text table, language,
        // and configuration slot consume another three entries.
        let textures = vec![PathBuf::from("T.PCX"); 3070];
        assert_eq!(archive_index_reserve(&textures, 1), Some(6142));
        let expanded = vec![PathBuf::from("T.PCX"); 3071];
        assert_eq!(archive_index_reserve(&expanded, 1), Some(6144));
        let textures = vec![PathBuf::from("T.PCX"); 4094];
        assert_eq!(archive_index_reserve(&textures, 1), Some(8190));
        let too_many = vec![PathBuf::from("T.PCX"); 4095];
        assert_eq!(archive_index_reserve(&too_many, 1), None);
    }

    #[test]
    fn text_lines_end_with_zero() {
        assert_eq!(convert_text(b"a\tb\r\nc"), b"a b\0c\0");
        assert_eq!(convert_text(b"a\n"), b"a\0");
    }
}
