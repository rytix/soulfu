// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The texts of the game in each language, from language/*.json.
//!
//! Texts have a name, and a section for the place where they're shown.  Scripts know "sound" of "settings" as
//! TEXT_SETTINGS_SOUND, which is the number of the text.  English has all of the texts, and gives them their numbers.

use crate::base::json::{self, Json};

/// The letters that the font has in a place of its own.  They're in =ASCII.PCX, 16 in each line.
const FONT: [(char, u8); 15] = [
    ('🔑', 0x07),
    ('©', 0x7F),
    ('ą', 0xD0),
    ('ć', 0xD1),
    ('ę', 0xD2),
    ('ł', 0xD3),
    ('ń', 0xD4),
    ('ś', 0xD5),
    ('ź', 0xD6),
    ('ż', 0xD7),
    ('Ł', 0xD8),
    ('Ż', 0xD9),
    ('¡', 0xF7),
    ('¿', 0xF8),
    ('’', b'\''),
];

/// The font doesn't have these, but it has something close.
const SIMILAR: [(&str, u8); 15] = [
    ("ÀÁÂÃÄÅĄ", b'A'),
    ("ÇĆ", b'C'),
    ("ÈÉÊËĘ", b'E'),
    ("ÌÍÎÏ", b'I'),
    // A different letter in Spanish, and not only an accent
    ("Ñ", 0xF1),
    ("Ń", b'N'),
    ("ÒÓÔÕÖ", b'O'),
    ("Ś", b'S'),
    ("ÙÚÛÜ", b'U'),
    ("Ý", b'Y'),
    ("Ź", b'Z'),
    ("‘", b'`'),
    ("“”„«»", b'"'),
    ("–—", b'-'),
    ("\u{A0}", b' '),
];

/// Where a letter is in the font.
fn font_letter(letter: char) -> Option<u8> {
    match letter {
        ' '..='~' => Some(letter as u8),
        // These have pictures of other things in their place
        'ð' | '÷' | 'ø' | 'þ' => None,
        'à'..='ÿ' => Some(letter as u8),
        _ => FONT
            .iter()
            .find_map(|(other, place)| (*other == letter).then_some(*place))
            .or_else(|| SIMILAR.iter().find_map(|(others, place)| others.contains(letter).then_some(*place))),
    }
}

/// Additional uppercase Portuguese glyphs in the native and high-resolution atlases.
fn portuguese_font_letter(letter: char) -> Option<u8> {
    let slot = match letter {
        'À' => 0x83,
        'Á' => 0x84,
        'Â' => 0x85,
        'Ã' => 0x86,
        'Ç' => 0x87,
        'É' => 0x88,
        'Ê' => 0x89,
        'Í' => 0x8A,
        'Ó' => 0x8B,
        'Ô' => 0x8C,
        'Õ' => 0x8D,
        'Ú' => 0x8E,
        _ => return font_letter(letter),
    };
    Some(slot)
}

/// A text, or a list of them: scripts add something to the number of the first one.
struct Entry {
    /// Such as settings.sound
    name: String,
    texts: Vec<String>,
}

pub struct Language {
    entries: Vec<Entry>,
}

impl Language {
    /// Reads a JSON file.  Names that start with _ are notes for whoever writes the file.
    pub fn read(file: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(file).map_err(|_| "it has to be saved as UTF-8")?;
        let mut language = Language { entries: vec![] };
        language.add("", json::parse(text)?)?;
        Ok(language)
    }

    fn add(&mut self, name: &str, value: Json) -> Result<(), String> {
        let texts = match value {
            Json::Object(members) => {
                for (member, value) in members.into_iter().filter(|(member, _)| !member.starts_with('_')) {
                    let is_good = |letter: u8| matches!(letter, b'a'..=b'z' | b'0'..=b'9' | b'_');
                    if member.is_empty() || !member.bytes().all(is_good) {
                        return Err(format!("\"{member}\" can only have the letters a to z, numbers and _"));
                    }
                    let separator = if name.is_empty() { "" } else { "." };
                    self.add(&format!("{name}{separator}{member}"), value)?;
                }
                return Ok(());
            }
            Json::Text(text) => vec![text],
            Json::List(values) => {
                let texts = values.into_iter().map(|value| match value {
                    Json::Text(text) => Ok(text),
                    _ => Err(format!("{name} can only have texts in its list")),
                });
                texts.collect::<Result<_, _>>()?
            }
        };
        if name.is_empty() {
            return Err("the texts need names".into());
        }
        if let Some(other) = self.entries.iter().find(|entry| constant(&entry.name) == constant(name)) {
            return Err(format!("{name} has the same name as {}", other.name));
        }
        self.entries.push(Entry { name: name.into(), texts });
        Ok(())
    }

    /// Gives the scripts the number of each text, in the way of DEFINE.TXT.  The first one is 1.
    pub fn definitions(&self) -> String {
        let mut number = 1;
        let mut definitions = String::from("// Made from language/ENGLISH.json\n");
        for entry in &self.entries {
            definitions += &format!("#define {} {number}\n", constant(&entry.name));
            number += entry.texts.len();
        }
        definitions
    }

    /// Makes a .LAN file: the number of texts, where each one starts, and the texts, with a 0 at the end of each.
    /// Also gives the names of the ones that are still in English.
    pub fn convert<'a>(&self, english: &'a Language) -> Result<(Vec<u8>, Vec<&'a str>), String> {
        self.convert_with_font(english, font_letter)
    }

    pub fn convert_portuguese<'a>(&self, english: &'a Language) -> Result<(Vec<u8>, Vec<&'a str>), String> {
        self.convert_with_font(english, portuguese_font_letter)
    }

    fn convert_with_font<'a>(
        &self, english: &'a Language, glyph: fn(char) -> Option<u8>,
    ) -> Result<(Vec<u8>, Vec<&'a str>), String> {
        if let Some(extra) = self.entries.iter().find(|entry| english.find(&entry.name).is_none()) {
            return Err(format!("ENGLISH.json doesn't have {}", extra.name));
        }
        let mut texts = vec![];
        let mut starts = vec![];
        for entry in &english.entries {
            let translated = self.find(&entry.name).unwrap_or(entry);
            if translated.texts.len() != entry.texts.len() {
                let [here, there] = [translated, entry].map(|entry| entry.texts.len());
                return Err(format!("{} has {here} texts, and ENGLISH.json has {there}", entry.name));
            }
            for text in &translated.texts {
                starts.push(texts.len());
                for letter in text.chars() {
                    texts.push(glyph(letter).ok_or_else(|| {
                        format!("{} has a letter that isn't in the font: {}", entry.name, letter.escape_debug())
                    })?);
                }
                texts.push(0);
            }
        }
        let header = (starts.len() + 1) * 4;
        let numbers = std::iter::once(starts.len()).chain(starts.iter().map(|start| header + start));
        let mut file: Vec<u8> = numbers.flat_map(|number| (number as u32).to_be_bytes()).collect();
        file.extend(texts);
        let missing = english.entries.iter().filter(|entry| self.find(&entry.name).is_none());
        Ok((file, missing.map(|entry| entry.name.as_str()).collect()))
    }

    /// What a text is, or all of them if it's a list.
    #[cfg(test)]
    pub fn texts(&self, name: &str) -> Option<&[String]> {
        self.find(name).map(|entry| entry.texts.as_slice())
    }

    fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }
}

/// How scripts call a text.
fn constant(name: &str) -> String {
    format!("TEXT_{}", name.replace('.', "_").to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Language {
        Language::read(json.as_bytes()).unwrap()
    }

    fn error(json: &str) -> String {
        Language::read(json.as_bytes()).err().unwrap()
    }

    const ENGLISH: &str = r#"{"menu": {"quit": "Quit", "_note": "?"}, "bats": ["Big", "Small"], "end": "End"}"#;

    #[test]
    fn scripts_know_the_number_of_each_text() {
        let expected =
            "// Made from language/ENGLISH.json\n#define TEXT_MENU_QUIT 1\n#define TEXT_BATS 2\n#define TEXT_END 4\n";
        assert_eq!(read(ENGLISH).definitions(), expected);
    }

    #[test]
    fn the_order_of_translations_does_not_matter() {
        let polish = read(r#"{"end": "Żółć", "menu": {"quit": "Wyjście"}}"#);
        let english = read(ENGLISH);
        let (file, missing) = polish.convert(&english).unwrap();
        let header = [4u32, 20, 28, 32, 38].map(u32::to_be_bytes);
        let texts = b"Wyj\xD5cie\0Big\0Small\0\xD9\xF3\xD3\xD1\0";
        assert_eq!(file, [header.as_flattened(), texts].concat());
        assert_eq!(missing, ["bats"]);
    }

    #[test]
    fn letters_have_their_place_in_the_font() {
        let place = |text: &str| text.chars().map(|letter| font_letter(letter).unwrap()).collect::<Vec<_>>();
        assert_eq!(place("🔑Aé ¿Ñandú? ¡Él’s!"), b"\x07A\xE9 \xF8\xF1and\xFA? \xF7El's!");
        assert!("ðø÷þ\n\u{7}\u{7F}日".chars().all(|letter| font_letter(letter).is_none()));
    }

    #[test]
    fn portuguese_uppercase_accents_have_distinct_glyphs() {
        let text = "ÀÁÂÃÇÉÊÍÓÔÕÚ";
        let actual: Vec<_> = text.chars().map(|c| portuguese_font_letter(c).unwrap()).collect();
        assert_eq!(actual, (0x83..=0x8E).collect::<Vec<_>>());
        let english = read(r#"{"a":"Title"}"#);
        let pt = read(r#"{"a":"ÀÁÂÃÇÉÊÍÓÔÕÚ"}"#);
        let (data, missing) = pt.convert_portuguese(&english).unwrap();
        assert!(missing.is_empty());
        assert_eq!(&data[8..20], actual.as_slice());
        assert_eq!(data[20], 0);
        assert_eq!(font_letter('Á'), Some(b'A'));
        assert_eq!(portuguese_font_letter('ã'), Some(0xE3));
    }

    #[test]
    fn portuguese_catalog_has_every_english_entry() {
        let english = Language::read(include_bytes!("../../language/ENGLISH.json")).unwrap();
        let portuguese = Language::read(include_bytes!("../../language/PTBR.json")).unwrap();
        let (data, missing) = portuguese.convert_portuguese(&english).unwrap();
        assert!(missing.is_empty());
        let count = english.entries.iter().map(|e| e.texts.len()).sum::<usize>();
        assert_eq!(u32::from_be_bytes(data[..4].try_into().unwrap()) as usize, count);
        assert_eq!(portuguese.texts("menu.settings").unwrap()[0], "Configurações");
    }

    #[test]
    fn key_purchase_has_a_readable_label_in_every_language() {
        let english = Language::read(include_bytes!("../../language/ENGLISH.json")).unwrap();
        for (catalog, label, pt) in [
            (include_bytes!("../../language/ENGLISH.json").as_slice(), "Buy Key ($10)", false),
            (include_bytes!("../../language/PTBR.json").as_slice(), "Comprar Chave ($10)", true),
            (include_bytes!("../../language/SPANISH.json").as_slice(), "Comprar Llave ($10)", false),
            (include_bytes!("../../language/FRENCH.json").as_slice(), "Acheter clé (10$)", false),
            (include_bytes!("../../language/GERMAN.json").as_slice(), "Schlüssel ($10)", false),
            (include_bytes!("../../language/ITALIAN.json").as_slice(), "Compra chiave ($10)", false),
            (include_bytes!("../../language/POLISH.json").as_slice(), "Kup klucz ($10)", false),
        ] {
            let language = Language::read(catalog).unwrap();
            assert_eq!(language.texts("status.buy").unwrap()[0], label);
            let data = if pt { language.convert_portuguese(&english) } else { language.convert(&english) }.unwrap().0;
            let rendered: Vec<_> = label.chars().map(|c| if pt { portuguese_font_letter(c) } else { font_letter(c) }.unwrap()).collect();
            assert!(data.windows(rendered.len()).any(|s| s == rendered.as_slice()));
        }
    }
    #[test]
    fn mistakes_are_found() {
        assert_eq!(error(r#"{"a": {"b_c": "1"}, "a_b": {"c": "2"}}"#), "a_b.c has the same name as a.b_c");
        assert_eq!(error(r#"{"Menu": "1"}"#), "\"Menu\" can only have the letters a to z, numbers and _");
        assert_eq!(error(r#"{"a": [["1"]]}"#), "a can only have texts in its list");
        assert_eq!(error(r#"["1"]"#), "the texts need names");
        assert_eq!(Language::read(b"{\"a\": \"\xD3\"}").err().unwrap(), "it has to be saved as UTF-8");

        let convert = |json: &str| read(json).convert(&read(ENGLISH)).unwrap_err();
        assert_eq!(convert(r#"{"menu": {"exit": "?"}}"#), "ENGLISH.json doesn't have menu.exit");
        assert_eq!(convert(r#"{"bats": ["1"]}"#), "bats has 1 texts, and ENGLISH.json has 2");
        assert_eq!(convert(r#"{"end": "日"}"#), "end has a letter that isn't in the font: 日");
    }
}
