// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The instructions of the compiled scripts (.RUN), and how they're called in the source (.SRC).
//!
//! They work on two stacks, one for integers and one for floats.  Some have more data after them.

pub const OPCODE_EQUALS: u8 = 0;
pub const OPCODE_ADD: u8 = 1;
pub const OPCODE_SUBTRACT: u8 = 2;
pub const OPCODE_MULTIPLY: u8 = 3;
pub const OPCODE_DIVIDE: u8 = 4;
pub const OPCODE_INCREMENT: u8 = 5;
pub const OPCODE_DECREMENT: u8 = 6;
pub const OPCODE_ISEQUAL: u8 = 7;
pub const OPCODE_ISNOTEQUAL: u8 = 8;
pub const OPCODE_ISGREATEREQUAL: u8 = 9;
pub const OPCODE_ISLESSEREQUAL: u8 = 10;
pub const OPCODE_ISGREATER: u8 = 11;
pub const OPCODE_ISLESSER: u8 = 12;
pub const OPCODE_LOGICALAND: u8 = 13;
pub const OPCODE_LOGICALOR: u8 = 14;
pub const OPCODE_LOGICALNOT: u8 = 15;
pub const OPCODE_NEGATE: u8 = 16;
pub const OPCODE_BITWISEAND: u8 = 19;
pub const OPCODE_BITWISEOR: u8 = 20;
pub const OPCODE_BITWISELEFT: u8 = 21;
pub const OPCODE_BITWISERIGHT: u8 = 22;
pub const OPCODE_MODULUS: u8 = 23;
pub const OPCODE_LOCALMESSAGE: u8 = 24;
pub const OPCODE_LOGMESSAGE: u8 = 25;
pub const OPCODE_FINDSELF: u8 = 26;
pub const OPCODE_SYSTEMSET: u8 = 27;
pub const OPCODE_SYSTEMGET: u8 = 28;
pub const OPCODE_DEBUGMESSAGE: u8 = 29;
pub const OPCODE_TOFLOAT: u8 = 30;
pub const OPCODE_TOINT: u8 = 31;
pub const OPCODE_F_EQUALS: u8 = 32;
pub const OPCODE_F_ADD: u8 = 33;
pub const OPCODE_F_SUBTRACT: u8 = 34;
pub const OPCODE_F_MULTIPLY: u8 = 35;
pub const OPCODE_F_DIVIDE: u8 = 36;
pub const OPCODE_F_INCREMENT: u8 = 37;
pub const OPCODE_F_DECREMENT: u8 = 38;
pub const OPCODE_F_ISEQUAL: u8 = 39;
pub const OPCODE_F_ISNOTEQUAL: u8 = 40;
pub const OPCODE_F_ISGREATEREQUAL: u8 = 41;
pub const OPCODE_F_ISLESSEREQUAL: u8 = 42;
pub const OPCODE_F_ISGREATER: u8 = 43;
pub const OPCODE_F_ISLESSER: u8 = 44;
pub const OPCODE_F_LOGICALAND: u8 = 45;
pub const OPCODE_F_LOGICALOR: u8 = 46;
pub const OPCODE_F_LOGICALNOT: u8 = 47;
pub const OPCODE_F_NEGATE: u8 = 48;
pub const OPCODE_STRING: u8 = 49;
pub const OPCODE_STRINGGETNUMBER: u8 = 50;
pub const OPCODE_STRINGCLEAR: u8 = 51;
pub const OPCODE_STRINGCLEARALL: u8 = 52;
pub const OPCODE_STRINGAPPEND: u8 = 53;
pub const OPCODE_STRINGCOMPARE: u8 = 54;
pub const OPCODE_STRINGLENGTH: u8 = 55;
pub const OPCODE_STRINGCHOPLEFT: u8 = 56;
pub const OPCODE_STRINGCHOPRIGHT: u8 = 57;
pub const OPCODE_STRINGRANDOMNAME: u8 = 58;
pub const OPCODE_STRINGSANITIZE: u8 = 59;
pub const OPCODE_NETWORKMESSAGE: u8 = 60;
pub const OPCODE_STRINGLANGUAGE: u8 = 61;
pub const OPCODE_STRINGUPPERCASE: u8 = 62;
pub const OPCODE_STRINGAPPENDNUMBER: u8 = 63;
pub const OPCODE_CALLFUNCTION: u8 = 64;
pub const OPCODE_RETURNINT: u8 = 65;
pub const OPCODE_RETURNFLOAT: u8 = 66;
pub const OPCODE_IFFALSEJUMP: u8 = 67;
pub const OPCODE_JUMP: u8 = 68;
pub const OPCODE_SQRT: u8 = 69;
pub const OPCODE_FILEOPEN: u8 = 70;
pub const OPCODE_FILEREADBYTE: u8 = 71;
pub const OPCODE_FILEWRITEBYTE: u8 = 72;
pub const OPCODE_FILEINSERT: u8 = 73;
pub const OPCODE_SPAWN: u8 = 74;
pub const OPCODE_GOPOOF: u8 = 75;
pub const OPCODE_DISMOUNT: u8 = 76;
pub const OPCODE_ROLLDICE: u8 = 77;
pub const OPCODE_PLAYSOUND: u8 = 78;
pub const OPCODE_PLAYMEGASOUND: u8 = 79;
pub const OPCODE_DISTANCESOUND: u8 = 80;
pub const OPCODE_PLAYMUSIC: u8 = 81;
pub const OPCODE_UPDATEFILES: u8 = 82;
pub const OPCODE_SIN: u8 = 83;
pub const OPCODE_ACQUIRETARGET: u8 = 84;
pub const OPCODE_FINDPATH: u8 = 85;
pub const OPCODE_BUTTONPRESS: u8 = 86;
pub const OPCODE_AUTOAIM: u8 = 87;
pub const OPCODE_ROOMHEIGHTXY: u8 = 88;
pub const OPCODE_WINDOWBORDER: u8 = 96;
pub const OPCODE_WINDOWSTRING: u8 = 97;
pub const OPCODE_WINDOWMINILIST: u8 = 98;
pub const OPCODE_WINDOWSLIDER: u8 = 99;
pub const OPCODE_WINDOWIMAGE: u8 = 100;
pub const OPCODE_WINDOWTRACKER: u8 = 101;
pub const OPCODE_WINDOWBOOK: u8 = 102;
pub const OPCODE_WINDOWINPUT: u8 = 103;
pub const OPCODE_WINDOWEMACS: u8 = 104;
pub const OPCODE_WINDOWMEGAIMAGE: u8 = 105;
pub const OPCODE_WINDOW3DSTART: u8 = 106;
pub const OPCODE_WINDOW3DEND: u8 = 107;
pub const OPCODE_WINDOW3DPOSITION: u8 = 108;
pub const OPCODE_WINDOW3DMODEL: u8 = 109;
pub const OPCODE_MODELASSIGN: u8 = 110;
pub const OPCODE_PARTICLEBOUNCE: u8 = 111;
pub const OPCODE_WINDOWEDITKANJI: u8 = 112;
pub const OPCODE_WINDOW3DROOM: u8 = 113;
pub const OPCODE_INDEXISLOCALPLAYER: u8 = 114;
pub const OPCODE_FINDBINDING: u8 = 115;
pub const OPCODE_FINDTARGET: u8 = 116;
pub const OPCODE_FINDOWNER: u8 = 117;
pub const OPCODE_FINDINDEX: u8 = 118;
pub const OPCODE_FINDBYINDEX: u8 = 119;
pub const OPCODE_FINDWINDOW: u8 = 120;
pub const OPCODE_FINDPARTICLE: u8 = 121;
pub const OPCODE_ATTACHTOTARGET: u8 = 123;
pub const OPCODE_GETDIRECTION: u8 = 124;
pub const OPCODE_DAMAGETARGET: u8 = 125;
pub const OPCODE_EXPERIENCEFUNCTION: u8 = 126;

// The ones from 128 up put a number on the stack.  Variables and properties have the number of the variable
// in the last 5 bits.
pub const PUSH_INT_VARIABLE: u8 = 128; // I00 - I31
pub const PUSH_PROPERTY: u8 = 160; // Of the object in I00 - I31...  The number of the property comes next
pub const PUSH_FLOAT_VARIABLE: u8 = 192; // F00 - F31
pub const PUSH_INT_0: u8 = 224;
pub const PUSH_INT_1: u8 = 225;
pub const PUSH_FLOAT_1: u8 = 226;
pub const PUSH_INT_8: u8 = 227; // An integer of 1 byte comes next
pub const PUSH_INT_16: u8 = 228; // 2 bytes
pub const PUSH_INT_32: u8 = 229; // 4 bytes
pub const PUSH_FLOAT: u8 = 230; // 4 bytes
pub const PUSH_TEXT: u8 = 232; // 4 bytes...  Where the text is in the .RUN file
pub const PUSH_FILE: u8 = 233; // 4 bytes...  The number of a file

/// How many variables of each type a function may have
pub const MAX_VARIABLE: u8 = 32;

/// How many bytes of data come after an instruction.  [`OPCODE_CALLFUNCTION`] isn't here, because it has a
/// name.
pub fn data_size(opcode: u8) -> usize {
    match opcode {
        OPCODE_JUMP | OPCODE_IFFALSEJUMP | PUSH_INT_16 => 2,
        PUSH_PROPERTY..PUSH_FLOAT_VARIABLE | PUSH_INT_8 => 1,
        PUSH_INT_32 | PUSH_FLOAT | PUSH_TEXT | PUSH_FILE => 4,
        _ => 0,
    }
}

/// Symbols, their instructions, and how many values they take from the stack.  The one that = sets isn't
/// taken from there.
pub const OPERATORS: [(&str, u8, i32); 21] = [
    ("=", OPCODE_EQUALS, 1),
    ("+", OPCODE_ADD, 2),
    ("-", OPCODE_SUBTRACT, 2),
    ("*", OPCODE_MULTIPLY, 2),
    ("/", OPCODE_DIVIDE, 2),
    ("++", OPCODE_INCREMENT, 1),
    ("--", OPCODE_DECREMENT, 1),
    ("==", OPCODE_ISEQUAL, 2),
    ("!=", OPCODE_ISNOTEQUAL, 2),
    (">=", OPCODE_ISGREATEREQUAL, 2),
    ("<=", OPCODE_ISLESSEREQUAL, 2),
    (">", OPCODE_ISGREATER, 2),
    ("<", OPCODE_ISLESSER, 2),
    ("&&", OPCODE_LOGICALAND, 2),
    ("||", OPCODE_LOGICALOR, 2),
    ("!", OPCODE_LOGICALNOT, 1),
    ("&", OPCODE_BITWISEAND, 2),
    ("|", OPCODE_BITWISEOR, 2),
    ("<<", OPCODE_BITWISELEFT, 2),
    (">>", OPCODE_BITWISERIGHT, 2),
    ("%", OPCODE_MODULUS, 2),
];

/// Functions that every script has: their names, their instructions, the types of their arguments (integers
/// and floats), and what they give back.  Dismount() gives nothing.
pub const FUNCTIONS: [(&str, u8, &str, &str); 77] = [
    ("IF", OPCODE_IFFALSEJUMP, "I", "I"),
    ("WHILE", OPCODE_IFFALSEJUMP, "I", "I"),
    ("TOINT", OPCODE_TOINT, "F", "I"),
    ("TOFLOAT", OPCODE_TOFLOAT, "I", "F"),
    ("LOCALMESSAGE", OPCODE_LOCALMESSAGE, "II", "I"),
    ("NETWORKMESSAGE", OPCODE_NETWORKMESSAGE, "III", "I"),
    ("LOGMESSAGE", OPCODE_LOGMESSAGE, "I", "I"),
    ("FINDSELF", OPCODE_FINDSELF, "", "I"),
    ("SYSTEMSET", OPCODE_SYSTEMSET, "IIII", "I"),
    ("SYSTEMGET", OPCODE_SYSTEMGET, "III", "I"),
    ("DEBUGMESSAGE", OPCODE_DEBUGMESSAGE, "I", "I"),
    ("SQRT", OPCODE_SQRT, "F", "F"),
    ("FILEOPEN", OPCODE_FILEOPEN, "II", "I"),
    ("FILEREADBYTE", OPCODE_FILEREADBYTE, "II", "I"),
    ("FILEWRITEBYTE", OPCODE_FILEWRITEBYTE, "III", "I"),
    ("FILEINSERT", OPCODE_FILEINSERT, "IIII", "I"),
    ("SPAWN", OPCODE_SPAWN, "IFFFI", "I"),
    ("GOPOOF", OPCODE_GOPOOF, "I", "I"),
    ("DISMOUNT", OPCODE_DISMOUNT, "", ""),
    ("ROLLDICE", OPCODE_ROLLDICE, "II", "I"),
    ("PLAYSOUND", OPCODE_PLAYSOUND, "III", "I"),
    ("PLAYMEGASOUND", OPCODE_PLAYMEGASOUND, "IIIII", "I"),
    ("DISTANCESOUND", OPCODE_DISTANCESOUND, "I", "I"),
    ("PLAYMUSIC", OPCODE_PLAYMUSIC, "III", "I"),
    ("UPDATEFILES", OPCODE_UPDATEFILES, "I", "I"),
    ("SIN", OPCODE_SIN, "F", "F"),
    ("STRING", OPCODE_STRING, "I", "I"),
    ("STRINGGETNUMBER", OPCODE_STRINGGETNUMBER, "I", "I"),
    ("STRINGCLEAR", OPCODE_STRINGCLEAR, "I", "I"),
    ("STRINGCLEARALL", OPCODE_STRINGCLEARALL, "", "I"),
    ("STRINGAPPEND", OPCODE_STRINGAPPEND, "III", "I"),
    ("STRINGCOMPARE", OPCODE_STRINGCOMPARE, "II", "I"),
    ("STRINGLENGTH", OPCODE_STRINGLENGTH, "I", "I"),
    ("STRINGCHOPLEFT", OPCODE_STRINGCHOPLEFT, "II", "I"),
    ("STRINGCHOPRIGHT", OPCODE_STRINGCHOPRIGHT, "II", "I"),
    ("STRINGGETVALUE", OPCODE_FILEREADBYTE, "II", "I"),
    ("STRINGSETVALUE", OPCODE_FILEWRITEBYTE, "III", "I"),
    ("STRINGRANDOMNAME", OPCODE_STRINGRANDOMNAME, "II", "I"),
    ("STRINGSANITIZE", OPCODE_STRINGSANITIZE, "I", "I"),
    ("STRINGLANGUAGE", OPCODE_STRINGLANGUAGE, "I", "I"),
    ("STRINGUPPERCASE", OPCODE_STRINGUPPERCASE, "I", "I"),
    ("STRINGAPPENDNUMBER", OPCODE_STRINGAPPENDNUMBER, "III", "I"),
    ("WINDOWBORDER", OPCODE_WINDOWBORDER, "IFFIII", "I"),
    ("WINDOWSTRING", OPCODE_WINDOWSTRING, "IFFI", "I"),
    ("WINDOWMINILIST", OPCODE_WINDOWMINILIST, "FFIIII", "I"),
    ("WINDOWSLIDER", OPCODE_WINDOWSLIDER, "FFIII", "I"),
    ("WINDOWIMAGE", OPCODE_WINDOWIMAGE, "FFFFIII", "I"),
    ("WINDOWTRACKER", OPCODE_WINDOWTRACKER, "FFFFIIIIII", "I"),
    ("WINDOWBOOK", OPCODE_WINDOWBOOK, "FFIIIII", "I"),
    ("WINDOWINPUT", OPCODE_WINDOWINPUT, "FFIII", "I"),
    ("WINDOWEMACS", OPCODE_WINDOWEMACS, "FFIIII", "I"),
    ("WINDOWMEGAIMAGE", OPCODE_WINDOWMEGAIMAGE, "FFFFFFFFFFFFIII", "I"),
    ("WINDOW3DSTART", OPCODE_WINDOW3DSTART, "FFFFI", "I"),
    ("WINDOW3DEND", OPCODE_WINDOW3DEND, "", "I"),
    ("WINDOW3DPOSITION", OPCODE_WINDOW3DPOSITION, "FFFI", "I"),
    ("WINDOW3DMODEL", OPCODE_WINDOW3DMODEL, "IIII", "I"),
    ("MODELASSIGN", OPCODE_MODELASSIGN, "II", "I"),
    ("PARTICLEBOUNCE", OPCODE_PARTICLEBOUNCE, "", "I"),
    ("WINDOWEDITKANJI", OPCODE_WINDOWEDITKANJI, "IFFFI", "I"),
    ("WINDOW3DROOM", OPCODE_WINDOW3DROOM, "FFFIIII", "I"),
    ("INDEXISLOCALPLAYER", OPCODE_INDEXISLOCALPLAYER, "I", "I"),
    ("FINDBINDING", OPCODE_FINDBINDING, "", "I"),
    ("FINDTARGET", OPCODE_FINDTARGET, "", "I"),
    ("FINDOWNER", OPCODE_FINDOWNER, "", "I"),
    ("FINDINDEX", OPCODE_FINDINDEX, "I", "I"),
    ("FINDBYINDEX", OPCODE_FINDBYINDEX, "I", "I"),
    ("FINDWINDOW", OPCODE_FINDWINDOW, "II", "I"),
    ("FINDPARTICLE", OPCODE_FINDPARTICLE, "I", "I"),
    ("ATTACHTOTARGET", OPCODE_ATTACHTOTARGET, "I", "I"),
    ("GETDIRECTION", OPCODE_GETDIRECTION, "FF", "I"),
    ("DAMAGETARGET", OPCODE_DAMAGETARGET, "III", "I"),
    ("EXPERIENCEFUNCTION", OPCODE_EXPERIENCEFUNCTION, "IIII", "I"),
    ("ACQUIRETARGET", OPCODE_ACQUIRETARGET, "IIF", "I"),
    ("FINDPATH", OPCODE_FINDPATH, "", "I"),
    ("BUTTONPRESS", OPCODE_BUTTONPRESS, "III", "I"),
    ("AUTOAIM", OPCODE_AUTOAIM, "FFIIIII", "F"),
    ("ROOMHEIGHTXY", OPCODE_ROOMHEIGHTXY, "FF", "F"),
];
