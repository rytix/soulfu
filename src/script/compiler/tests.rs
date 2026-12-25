// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Small scripts, compiled without the rest of the game.

use super::*;
use std::collections::HashMap;

const DEFINES: &str =
    "#define TRUE 1\n#define BIG (TRUE + 9)\n#proper x F 0\n#proper hits I 40\n#proper longname B 44\n";

/// The files that scripts can see.
#[derive(Default)]
struct Folder {
    scripts: HashMap<Vec<u8>, (u32, Vec<u8>)>,
    others: HashMap<Vec<u8>, u32>,
}

impl Files for Folder {
    fn run_file(&self, script: &[u8]) -> Option<(u32, &[u8])> {
        self.scripts.get(script).map(|(number, run)| (*number, &run[..]))
    }

    fn number_of(&self, name: &[u8]) -> Option<u32> {
        self.others.get(name).copied()
    }
}

/// A text the way it is in the datafile.
fn lines(text: &str) -> Vec<u8> {
    text.lines().flat_map(|line| line.bytes().chain([0])).collect()
}

fn definitions() -> Definitions {
    Definitions::new(&lines(DEFINES), &mut Report::new(b"DEFINE.TXT"))
}

/// The first two stages, for scripts with these names.
fn compile_all(scripts: &[(&str, &str)]) -> Option<Folder> {
    let mut folder = Folder::default();
    for (i, (name, source)) in scripts.iter().enumerate() {
        let header = make_header(name.as_bytes(), &lines(source), &definitions())?;
        folder.scripts.insert(name.as_bytes().to_vec(), (i as u32 + 1, header));
    }
    for (name, source) in scripts {
        let header = &folder.scripts[name.as_bytes()].1;
        let run = compile(name.as_bytes(), &lines(source), header, &definitions(), &folder)?;
        folder.scripts.get_mut(name.as_bytes())?.1 = run;
    }
    Some(folder)
}

/// What comes after the header of a script with a single function called F.
fn instructions(function: &str) -> Option<Vec<u8>> {
    let folder = compile_all(&[("TEST", function)])?;
    let run = &folder.scripts[&b"TEST"[..]].1;
    let start = u16::from_be_bytes([run[36], run[37]]) as usize;
    Some(run[start..].to_vec())
}

/// The instructions of a line that uses the integers a, b and c, and the floats p and q.
fn line(line: &str) -> Option<Vec<u8>> {
    let mut code = instructions(&format!("F(int a, int b, int c, float p, float q)\n  {line}\n"))?;
    assert_eq!(code.split_off(code.len() - 2), [PUSH_INT_1, OPCODE_RETURNINT]);
    Some(code)
}

const A: u8 = PUSH_INT_VARIABLE;
const B: u8 = PUSH_INT_VARIABLE + 1;
const C: u8 = PUSH_INT_VARIABLE + 2;
const P: u8 = PUSH_FLOAT_VARIABLE;
const Q: u8 = PUSH_FLOAT_VARIABLE + 1;

#[test]
fn what_has_a_higher_priority_comes_first() {
    assert_eq!(line("a = b + c * a").unwrap(), [B, C, A, OPCODE_MULTIPLY, OPCODE_ADD, OPCODE_EQUALS, A]);
    assert_eq!(line("a = (b + c) * a").unwrap(), [B, C, OPCODE_ADD, A, OPCODE_MULTIPLY, OPCODE_EQUALS, A]);
    assert_eq!(line("a = b / c / a").unwrap(), [B, C, OPCODE_DIVIDE, A, OPCODE_DIVIDE, OPCODE_EQUALS, A]);
    assert_eq!(line("a = b == c && a").unwrap(), [B, C, OPCODE_ISEQUAL, A, OPCODE_LOGICALAND, OPCODE_EQUALS, A]);
}

#[test]
fn subtractions_go_from_left_to_right() {
    // a - b + c is a - (b - c)
    assert_eq!(line("a = a - b * a + c").unwrap(), {
        [A, B, A, OPCODE_MULTIPLY, C, OPCODE_SUBTRACT, OPCODE_SUBTRACT, OPCODE_EQUALS, A]
    });
    assert_eq!(line("a = a - (b + c)").unwrap(), [A, B, C, OPCODE_ADD, OPCODE_SUBTRACT, OPCODE_EQUALS, A]);
}

#[test]
fn a_minus_may_belong_to_the_number() {
    assert_eq!(line("a = a -5").unwrap(), [A, PUSH_INT_8, 5, OPCODE_SUBTRACT, OPCODE_EQUALS, A]);
    assert_eq!(line("a = -5").unwrap(), [PUSH_INT_8, 251, OPCODE_EQUALS, A]);
    assert_eq!(line("a = -b").unwrap(), [B, OPCODE_NEGATE, OPCODE_EQUALS, A]);
    assert_eq!(line("a = --5"), None);
}

#[test]
fn numbers_take_as_little_room_as_they_can() {
    assert_eq!(line("a = 0").unwrap(), [PUSH_INT_0, OPCODE_EQUALS, A]);
    assert_eq!(line("a = 1").unwrap(), [PUSH_INT_1, OPCODE_EQUALS, A]);
    assert_eq!(line("a = 'A'").unwrap(), [PUSH_INT_8, 65, OPCODE_EQUALS, A]);
    assert_eq!(line("a = 128").unwrap(), [PUSH_INT_16, 0, 128, OPCODE_EQUALS, A]);
    assert_eq!(line("a = 32768").unwrap(), [PUSH_INT_32, 0, 0, 128, 0, OPCODE_EQUALS, A]);
    assert_eq!(line("p = 1.0").unwrap(), [PUSH_FLOAT_1, OPCODE_F_EQUALS, P]);
    assert_eq!(line("p = 0.5").unwrap(), [PUSH_FLOAT, 63, 0, 0, 0, OPCODE_F_EQUALS, P]);
}

#[test]
fn integers_become_floats_when_they_have_to() {
    assert_eq!(line("p = q + a").unwrap(), [Q, A, OPCODE_TOFLOAT, OPCODE_F_ADD, OPCODE_F_EQUALS, P]);
    assert_eq!(line("p = Sqrt(a)").unwrap(), [A, OPCODE_TOFLOAT, OPCODE_SQRT, OPCODE_F_EQUALS, P]);
    // Comparisons are always integers
    assert_eq!(line("a = p > q").unwrap(), [P, Q, OPCODE_F_ISGREATER, OPCODE_EQUALS, A]);
}

#[test]
fn names_stand_for_something_else() {
    let ten = [PUSH_INT_1, PUSH_INT_8, 9, OPCODE_ADD];
    assert_eq!(line("a = BIG").unwrap(), [&ten[..], &[OPCODE_EQUALS, A]].concat());
    // Property number 1 of the object in a, and number 0, which is a float
    assert_eq!(line("b = a.hits").unwrap(), [PUSH_PROPERTY, 1, OPCODE_EQUALS, B]);
    assert_eq!(line("b = a.x + 1").unwrap(), {
        [PUSH_PROPERTY, 0, PUSH_INT_1, OPCODE_TOFLOAT, OPCODE_F_ADD, OPCODE_F_EQUALS, B]
    });
    assert_eq!(line("b = a.nothing"), None);
    // Only 7 letters of the name count
    assert_eq!(line("b = a.longnam").unwrap(), [PUSH_PROPERTY, 2, OPCODE_EQUALS, B]);
    assert_eq!(line("b = a.longname"), None);
    let code = instructions("F(int zed)\n  zed = zed.hits\n").unwrap();
    assert_eq!(code[..4], [PUSH_PROPERTY, 1, OPCODE_EQUALS, A]);
}

#[test]
fn a_function_of_the_same_script_comes_before_generic() {
    let folder =
        compile_all(&[("GENERIC", "int First()\nfloat Second()\n"), ("ONE", "Second()\n  First()\n")]).unwrap();
    let find = |name: &[u8]| run_file::find_function(&folder, b"ONE", name).map(|(file, _)| file);
    assert_eq!(find(b"SECOND"), Some(2));
    assert_eq!(find(b"FIRST"), Some(1));
    assert_eq!(find(b"GENERIC.SECOND"), Some(1));
    assert_eq!(find(b"ONE.FIRST"), None);
}

#[test]
fn jumps_go_past_the_lines_inside() {
    let code = instructions("F(int a)\n  if(a)\n    a = 0\n  else\n    a = 1\n  a++\n").unwrap();
    // The header has 43 bytes: the counts, and the only function
    let start = 36 + 7;
    assert_eq!(code[..4], [A, OPCODE_IFFALSEJUMP, 0, start + 10]);
    assert_eq!(code[4..10], [PUSH_INT_0, OPCODE_EQUALS, A, OPCODE_JUMP, 0, start + 13]);
    assert_eq!(code[10..], [PUSH_INT_1, OPCODE_EQUALS, A, OPCODE_INCREMENT, A, PUSH_INT_1, OPCODE_RETURNINT]);

    let code = instructions("F(int a)\n  while(a)\n    a--").unwrap();
    assert_eq!(code[..4], [A, OPCODE_IFFALSEJUMP, 0, start + 9]);
    assert_eq!(code[4..9], [OPCODE_DECREMENT, A, OPCODE_JUMP, 0, start]);
}

#[test]
fn every_function_returns_something() {
    assert_eq!(instructions("int F()\n  // nothing\n").unwrap(), [PUSH_INT_1, OPCODE_RETURNINT]);
    assert_eq!(instructions("float F()\n").unwrap(), [PUSH_FLOAT_1, OPCODE_RETURNFLOAT]);
    let code = instructions("float F(int a)\n  return a\n").unwrap();
    assert_eq!(code[..3], [A, OPCODE_TOFLOAT, OPCODE_RETURNFLOAT]);
}

#[test]
fn comments_may_be_anywhere() {
    assert_eq!(line("a = 1  // a = 2 (").unwrap(), line("a = 1").unwrap());
    assert_eq!(line("// ( \"\n  a = 1").unwrap(), line("a = 1").unwrap());
    assert_eq!(line("a = b / c").unwrap(), [B, C, OPCODE_DIVIDE, OPCODE_EQUALS, A]);
    // There's one like this in GENERIC.SRC
    assert_eq!(line("/ half a comment (\n  a = 1").unwrap(), line("a = 1").unwrap());
    assert_eq!(instructions("int //F()\n  return 1"), None);
}

#[test]
fn texts_need_an_end() {
    for (count, is_fine) in [(0, true), (125, true), (126, false), (200, false)] {
        let text = "x".repeat(count);
        assert_eq!(line(&format!("a = \"{text}\"")).is_some(), is_fine, "{count}");
        assert_eq!(line(&format!("a = \"{text}")), None, "{count}");
    }
    assert!(line("a = \"\\65BC\"").is_some());
    let function = "F(int a)\n  a = NAME\n";
    assert!(instructions(&format!("#define NAME \"Troll\"\n{function}")).is_some());
    assert_eq!(instructions(&format!("#define NAME \"Troll\n{function}")), None);
}

#[test]
fn a_text_without_an_end_stays_on_its_line() {
    let long = "x".repeat(200);
    for text in ["\"abc", &long[..], &format!("\"{long}\"")] {
        let source = lines(&format!("First()\n  LogMessage({text}\nSecond()\n"));
        let header = make_header(b"TEST", &source, &definitions()).unwrap();
        assert!(run_file::find_own_function(&header, b"SECOND").is_some(), "{text}");
    }
}

#[test]
fn mistakes_are_found() {
    let function = "F(int a, float p)\n  int b\n";
    for bad in [
        "  a = (1 + 2",
        "  a = nothing",
        "  a = 1 +",
        "  a = b",
        "  5 = a",
        "  a = Sqrt()",
        "  a = 1\n    a = 2",
        "  if(a)\n  a = 2",
        "  if(a)",
        "  if(a) + 1\n    a = 2",
    ] {
        assert_eq!(instructions(&format!("{function}{bad}\n")), None, "{bad}");
    }
    assert_eq!(instructions("F"), None);
    assert_eq!(instructions("// no functions"), None);
    let long = "  a = 1\n".repeat(30000);
    assert_eq!(instructions(&format!("{function}{long}")), None);
}

#[test]
fn texts_and_functions_are_linked() {
    let mut folder = compile_all(&[
        (
            "ONE",
            "#define NAME \"Troll\"\nint Event()\n  LogMessage(NAME)\n  LogMessage(\"FILE:TROLL.RDY\")\n  Second()",
        ),
        ("GENERIC", "int First()\nfloat Second()\n"),
        ("TWO", "Spawn()\n  ONE.Event()\n  LogMessage(\"FILE:GONE.RUN\")\n"),
    ])
    .unwrap();
    folder.others.insert(b"TROLL.RDY".to_vec(), 300);

    let one = link(b"ONE", &folder.scripts[&b"ONE"[..]].1, &folder).unwrap();
    let start = u16::from_be_bytes([one[36], one[37]]) as usize;
    assert_eq!(one[FAST_FUNCTION_EVENT as usize..][..2], one[36..38]);
    let text = one.windows(5).position(|window| window == b"Troll").unwrap() as u8;
    assert_eq!(one[start..][..6], [PUSH_TEXT, 0, 0, 0, text, OPCODE_LOGMESSAGE]);
    assert_eq!(one[start + 6..][..6], [PUSH_FILE, 0, 0, 1, 44, OPCODE_LOGMESSAGE]);

    // Second() is in GENERIC, after First()
    let generic = &folder.scripts[&b"GENERIC"[..]].1;
    let second = 36 + 2 + b"FIRST\0I\0".len();
    let call = start + 13;
    let numbers: Vec<u32> = one[call..call + 16].as_chunks::<4>().0.iter().map(|i| u32::from_be_bytes(*i)).collect();
    let place = u16::from_be_bytes([generic[second], generic[second + 1]]) as u32;
    let types = (second + 2 + b"SECOND\0F".len()) as u32;
    assert_eq!(numbers, [place, (call + 16 + b"SECOND\0".len()) as u32, types, 2]);

    // Scripts that aren't there have the number 0, but other files must be there
    let two = link(b"TWO", &folder.scripts[&b"TWO"[..]].1, &folder).unwrap();
    assert!(two.ends_with(&[PUSH_FILE, 0, 0, 0, 0, OPCODE_LOGMESSAGE, PUSH_INT_1, OPCODE_RETURNINT]));
    folder.others.clear();
    assert_eq!(link(b"ONE", &folder.scripts[&b"ONE"[..]].1, &folder), None);
    // Without the other script, the call is ignored
    folder.scripts.remove(&b"ONE"[..]);
    let two = link(b"TWO", &folder.scripts[&b"TWO"[..]].1, &folder).unwrap();
    let start = u16::from_be_bytes([two[36], two[37]]) as usize;
    assert_eq!(two[start + 1..][..4], [0; 4]);
    assert_eq!(two[start + 13..][..4], [0, 0, 255, 255]);
}

#[test]
fn too_many_properties_are_an_error() {
    let properties = |count: u32| (0..count).map(|i| format!("#proper p{i} B {i}\n")).collect::<String>();
    for (count, has_errors) in [(256, false), (257, true)] {
        let mut report = Report::new(b"DEFINE.TXT");
        Definitions::new(&lines(&properties(count)), &mut report);
        assert_eq!(report.has_errors, has_errors, "{count}");
    }
}
