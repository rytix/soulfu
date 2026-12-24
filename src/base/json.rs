// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Reads the part of JSON that the language files need: texts, lists and objects.

#[derive(Debug, PartialEq)]
pub enum Json {
    Text(String),
    List(Vec<Json>),
    /// In the order of the file
    Object(Vec<(String, Json)>),
}

/// Errors have the number of the line.
pub fn parse(text: &str) -> Result<Json, String> {
    // Some editors put this at the start
    let mut reader = Reader { rest: text.trim_start_matches('\u{FEFF}'), line: 1 };
    let value = reader.value()?;
    match reader.next() {
        None => Ok(value),
        Some(letter) => Err(reader.error(&format!("there's a {letter} after the end"))),
    }
}

struct Reader<'a> {
    rest: &'a str,
    line: usize,
}

impl Reader<'_> {
    fn error(&self, what: &str) -> String {
        format!("line {}: {what}", self.line)
    }

    fn take(&mut self) -> Option<char> {
        let letter = self.rest.chars().next()?;
        self.rest = &self.rest[letter.len_utf8()..];
        self.line += (letter == '\n') as usize;
        Some(letter)
    }

    /// What comes after the spaces and line breaks.  It isn't taken yet.
    fn next(&mut self) -> Option<char> {
        while self.rest.starts_with([' ', '\t', '\r', '\n']) {
            self.take();
        }
        self.rest.chars().next()
    }

    fn value(&mut self) -> Result<Json, String> {
        match self.next() {
            Some('"') => self.text().map(Json::Text),
            Some('[') => self.items(']', Self::value).map(Json::List),
            Some('{') => self.items('}', Self::member).map(Json::Object),
            _ => Err(self.error("a text, a list or an object should be here")),
        }
    }

    /// Reads what's between two brackets, with a comma after each one except the last.
    fn items<T>(&mut self, end: char, item: fn(&mut Self) -> Result<T, String>) -> Result<Vec<T>, String> {
        self.take();
        let mut items = vec![];
        if self.next() == Some(end) {
            self.take();
            return Ok(items);
        }
        loop {
            items.push(item(self)?);
            match self.next() {
                Some(',') => self.take(),
                Some(letter) if letter == end => {
                    self.take();
                    return Ok(items);
                }
                _ => return Err(self.error(&format!("a , or {end} is missing"))),
            };
        }
    }

    fn member(&mut self) -> Result<(String, Json), String> {
        if self.next() != Some('"') {
            return Err(self.error("a name between \" should be here"));
        }
        let name = self.text()?;
        if self.next() != Some(':') {
            return Err(self.error(&format!("a : is missing after \"{name}\"")));
        }
        self.take();
        Ok((name, self.value()?))
    }

    fn text(&mut self) -> Result<String, String> {
        self.take();
        let mut text = String::new();
        loop {
            match self.take() {
                Some('"') => return Ok(text),
                Some('\\') => text.push(self.escaped()?),
                // The line break was already counted
                Some('\n') => return Err(format!("line {}: a text doesn't have its last \"", self.line - 1)),
                Some(letter) if letter.is_control() => {
                    return Err(self.error("a text has a letter that can't be seen, and needs a \\u"));
                }
                Some(letter) => text.push(letter),
                None => return Err(self.error("a text doesn't have its last \"")),
            }
        }
    }

    /// What comes after a \.
    fn escaped(&mut self) -> Result<char, String> {
        Ok(match self.take() {
            Some(letter @ ('"' | '\\' | '/')) => letter,
            Some('n') => '\n',
            Some('t') => '\t',
            Some('r') => '\r',
            Some('b') => '\u{8}',
            Some('f') => '\u{C}',
            Some('u') => {
                let mut units = vec![self.unit()?];
                // Letters above 65535 take two
                if (0xD800..0xDC00).contains(&units[0]) && self.rest.starts_with("\\u") {
                    self.rest = &self.rest[2..];
                    units.push(self.unit()?);
                }
                match char::decode_utf16(units).next() {
                    Some(Ok(letter)) => letter,
                    _ => return Err(self.error("a \\u isn't a letter")),
                }
            }
            _ => return Err(self.error("a \\ has something unknown after it")),
        })
    }

    fn unit(&mut self) -> Result<u16, String> {
        let digits = self.rest.get(..4).filter(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit()));
        let unit = digits.and_then(|digits| u16::from_str_radix(digits, 16).ok());
        let unit = unit.ok_or_else(|| self.error("a \\u needs 4 digits"))?;
        self.rest = &self.rest[4..];
        Ok(unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Json {
        Json::Text(text.into())
    }

    #[test]
    fn objects_keep_their_order() {
        let json = parse("\u{FEFF}{ \"b\": \"1\",\r\n\t\"a\" : [\"2\", [], {}]}\n").unwrap();
        let list = Json::List(vec![text("2"), Json::List(vec![]), Json::Object(vec![])]);
        assert_eq!(json, Json::Object(vec![("b".into(), text("1")), ("a".into(), list)]));
    }

    #[test]
    fn texts_can_have_any_letter() {
        assert_eq!(
            parse(r#""\"Gr\u00fc\u00DFe\" \\ \/ \n\tżółć \ud83d\ude00""#),
            Ok(text("\"Grüße\" \\ / \n\tżółć 😀"))
        );
    }

    #[test]
    fn errors_have_the_line() {
        for (json, error) in [
            ("{\n\"a\": \"1\"\n\"b\": \"2\"}", "line 3: a , or } is missing"),
            ("[\"a\",\n]", "line 2: a text, a list or an object should be here"),
            ("{\"a\": 5}", "line 1: a text, a list or an object should be here"),
            ("{\"a\"\n\"b\"}", "line 2: a : is missing after \"a\""),
            ("{\"a\": \"b\",}", "line 1: a name between \" should be here"),
            ("[\n\"a\n\"]", "line 2: a text doesn't have its last \""),
            ("[\"a", "line 1: a text doesn't have its last \""),
            ("[\"a\u{7}\"]", "line 1: a text has a letter that can't be seen, and needs a \\u"),
            ("[\"\\x\"]", "line 1: a \\ has something unknown after it"),
            ("[\"\\u12+4\"]", "line 1: a \\u needs 4 digits"),
            ("[\"\\ud83d\"]", "line 1: a \\u isn't a letter"),
            ("[]\n]", "line 2: there's a ] after the end"),
            ("", "line 1: a text, a list or an object should be here"),
        ] {
            assert_eq!(parse(json), Err(error.to_string()), "{json}");
        }
    }
}
