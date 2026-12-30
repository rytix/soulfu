// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.
// Cosmetic-only Kenzorn equipment material bindings, verified against R1 native assets.
use crate::prelude::*;

type Binding = (u32, u32, &'static str, &'static str, &'static str, u8);

// (model slot, texture index, exact DDD, old texture, new texture, dye or 255).
// 255 model slot is the active grip. Exact ID only; no family/variant fallback.
fn bindings(item: u16) -> &'static [Binding] {
    match item {
        10 => &[ // ITEM_QUIVER_10
            (13, 0, "QUIVER", "DYELLOW", "KELINEN", 255),
            (13, 2, "QUIVER", "=QUIVER", "=KEQUIV", 255),
            (13, 3, "QUIVER", "=ARROW", "=KEARCH", 255),
        ],
        48 => &[ // ITEM_SHIELD
            (255, 0, "SHIELD", "STEEL", "KEFORGE", 255),
            (255, 2, "SHIELD", "DSTEEL", "KEBLACK", 255),
            (255, 3, "SHIELD", "=SHIELD1", "=KESIG1", 255),
            (255, 3, "SHIELD", "=SHIELD2", "=KESIG2", 255),
            (255, 3, "SHIELD", "=SHIELD3", "=KESIG3", 255),
            (255, 3, "SHIELD", "=SHIELD4", "=KESIG4", 255),
        ],
        52 => &[ // ITEM_MIRROR_SHIELD
            (255, 0, "MSHIELD", "GOLD", "KEGOLD", 255),
            (255, 1, "MSHIELD", "STEEL", "KEMIR", 255),
            (255, 3, "MSHIELD", "=SHIELD5", "=KESIG5", 255),
        ],
        56 => &[ // ITEM_BOW
            (11, 0, "BOW", "WOODSHIN", "KEASH", 255),
            (11, 1, "BOW", "=PICK", "=KEHAFT", 255),
            (11, 2, "BOW", "=HAMMER", "=KEFORGE", 255),
            (11, 3, "BOW", "=ARROW", "=KEARCH", 255),
        ],
        60 => &[ // ITEM_LONG_BOW
            (11, 0, "LBOW", "WOODSHIN", "KEYEW", 255),
            (11, 1, "LBOW", "=HAMMER", "=KEFORGE", 255),
            (11, 3, "LBOW", "=ARROW", "=KEARCH", 255),
        ],
        84 => &[ // ITEM_BODY_1
            (2, 1, "PLRBODY0", "NYELLOW", "KELINEN", 255),
            (2, 3, "PLRBODY0", "SHADBOD0", "SHADKC1", 255),
            (4, 2, "PLRPADS0", "=TASSLE", "=KECORD", 255),
            (3, 1, "PLRARMS0", "DYELLOW", "KELINEN", 255),
            (3, 2, "PLRARMS0", "WHITE", "KEDYE00", 0),
            (3, 2, "PLRARMS0", "BLACK", "KEDYE01", 1),
            (3, 2, "PLRARMS0", "BLUE", "KEDYE02", 2),
            (3, 2, "PLRARMS0", "CYAN", "KEDYE03", 3),
            (3, 2, "PLRARMS0", "GREEN", "KEDYE04", 4),
            (3, 2, "PLRARMS0", "MAGENTA", "KEDYE05", 5),
            (3, 2, "PLRARMS0", "ORANGE", "KEDYE06", 6),
            (3, 2, "PLRARMS0", "PURPLE", "KEDYE07", 7),
            (3, 2, "PLRARMS0", "RED", "KEDYE08", 8),
            (3, 2, "PLRARMS0", "YELLOW", "KEDYE09", 9),
            (3, 2, "PLRARMS0", "DWHITE", "KEDYE10", 10),
            (3, 2, "PLRARMS0", "DPURPLE", "KEDYE11", 11),
            (3, 2, "PLRARMS0", "DBLUE", "KEDYE12", 12),
            (3, 2, "PLRARMS0", "DGREEN", "KEDYE13", 13),
            (3, 2, "PLRARMS0", "DRED", "KEDYE14", 14),
            (3, 2, "PLRARMS0", "DCYAN", "KEDYE15", 15),
        ],
        88 => &[ // ITEM_BODY_2
            (2, 1, "PLRBODY1", "STEEL", "KECHAIN", 255),
            (2, 3, "PLRBODY1", "SHADBOD1", "SHADKC2", 255),
            (3, 1, "PLRARMS1", "STEEL", "KECHAIN", 255),
            (3, 2, "PLRARMS1", "WHITE", "KEDYE00", 0),
            (3, 2, "PLRARMS1", "BLACK", "KEDYE01", 1),
            (3, 2, "PLRARMS1", "BLUE", "KEDYE02", 2),
            (3, 2, "PLRARMS1", "CYAN", "KEDYE03", 3),
            (3, 2, "PLRARMS1", "GREEN", "KEDYE04", 4),
            (3, 2, "PLRARMS1", "MAGENTA", "KEDYE05", 5),
            (3, 2, "PLRARMS1", "ORANGE", "KEDYE06", 6),
            (3, 2, "PLRARMS1", "PURPLE", "KEDYE07", 7),
            (3, 2, "PLRARMS1", "RED", "KEDYE08", 8),
            (3, 2, "PLRARMS1", "YELLOW", "KEDYE09", 9),
            (3, 2, "PLRARMS1", "DWHITE", "KEDYE10", 10),
            (3, 2, "PLRARMS1", "DPURPLE", "KEDYE11", 11),
            (3, 2, "PLRARMS1", "DBLUE", "KEDYE12", 12),
            (3, 2, "PLRARMS1", "DGREEN", "KEDYE13", 13),
            (3, 2, "PLRARMS1", "DRED", "KEDYE14", 14),
            (3, 2, "PLRARMS1", "DCYAN", "KEDYE15", 15),
        ],
        92 => &[ // ITEM_BODY_3
            (2, 1, "PLRBODY2", "STEEL", "KEPLATE", 255),
            (2, 2, "PLRBODY2", "STEEL", "KEPLATE", 255),
            (2, 3, "PLRBODY2", "SHADBOD2", "SHADKC3", 255),
            (4, 1, "PLRPADS2", "STEEL", "KEPLATE", 255),
            (3, 1, "PLRARMS2", "STEEL", "KEPLATE", 255),
            (3, 2, "PLRARMS2", "WHITE", "KEDYE00", 0),
            (3, 2, "PLRARMS2", "BLACK", "KEDYE01", 1),
            (3, 2, "PLRARMS2", "BLUE", "KEDYE02", 2),
            (3, 2, "PLRARMS2", "CYAN", "KEDYE03", 3),
            (3, 2, "PLRARMS2", "GREEN", "KEDYE04", 4),
            (3, 2, "PLRARMS2", "MAGENTA", "KEDYE05", 5),
            (3, 2, "PLRARMS2", "ORANGE", "KEDYE06", 6),
            (3, 2, "PLRARMS2", "PURPLE", "KEDYE07", 7),
            (3, 2, "PLRARMS2", "RED", "KEDYE08", 8),
            (3, 2, "PLRARMS2", "YELLOW", "KEDYE09", 9),
            (3, 2, "PLRARMS2", "DWHITE", "KEDYE10", 10),
            (3, 2, "PLRARMS2", "DPURPLE", "KEDYE11", 11),
            (3, 2, "PLRARMS2", "DBLUE", "KEDYE12", 12),
            (3, 2, "PLRARMS2", "DGREEN", "KEDYE13", 13),
            (3, 2, "PLRARMS2", "DRED", "KEDYE14", 14),
            (3, 2, "PLRARMS2", "DCYAN", "KEDYE15", 15),
            (2, 1, "PLRTUNI3", "STEEL", "KEPLATE", 255),
            (2, 2, "PLRTUNI3", "STEEL", "KEPLATE", 255),
        ],
        96 => &[ // ITEM_BODY_4
            (2, 0, "PLRBODY3", "STEEL", "KEHEAVY", 255),
            (2, 1, "PLRBODY3", "STEEL", "KEHEAVY", 255),
            (2, 3, "PLRBODY3", "SHADBOD3", "SHADKC4", 255),
            (3, 0, "PLRARMS3", "WHITE", "KEDYE00", 0),
            (3, 0, "PLRARMS3", "BLACK", "KEDYE01", 1),
            (3, 0, "PLRARMS3", "BLUE", "KEDYE02", 2),
            (3, 0, "PLRARMS3", "CYAN", "KEDYE03", 3),
            (3, 0, "PLRARMS3", "GREEN", "KEDYE04", 4),
            (3, 0, "PLRARMS3", "MAGENTA", "KEDYE05", 5),
            (3, 0, "PLRARMS3", "ORANGE", "KEDYE06", 6),
            (3, 0, "PLRARMS3", "PURPLE", "KEDYE07", 7),
            (3, 0, "PLRARMS3", "RED", "KEDYE08", 8),
            (3, 0, "PLRARMS3", "YELLOW", "KEDYE09", 9),
            (3, 0, "PLRARMS3", "DWHITE", "KEDYE10", 10),
            (3, 0, "PLRARMS3", "DPURPLE", "KEDYE11", 11),
            (3, 0, "PLRARMS3", "DBLUE", "KEDYE12", 12),
            (3, 0, "PLRARMS3", "DGREEN", "KEDYE13", 13),
            (3, 0, "PLRARMS3", "DRED", "KEDYE14", 14),
            (3, 0, "PLRARMS3", "DCYAN", "KEDYE15", 15),
            (3, 1, "PLRARMS3", "STEEL", "KEHEAVY", 255),
            (3, 3, "PLRARMS3", "SHADBOD3", "SHADKC4", 255),
        ],
        100 => &[ // ITEM_BODY_5
            (2, 1, "PLRBODY4", "GOLD", "KEGOLD", 255),
            (2, 3, "PLRBODY4", "SHADBOD0", "SHADKC5", 255),
            (4, 3, "PLRPADS4", "SHADCAP4", "SHADKCAP", 255),
            (3, 1, "PLRARMS4", "WHITE", "KEDYE00", 0),
            (3, 1, "PLRARMS4", "BLACK", "KEDYE01", 1),
            (3, 1, "PLRARMS4", "BLUE", "KEDYE02", 2),
            (3, 1, "PLRARMS4", "CYAN", "KEDYE03", 3),
            (3, 1, "PLRARMS4", "GREEN", "KEDYE04", 4),
            (3, 1, "PLRARMS4", "MAGENTA", "KEDYE05", 5),
            (3, 1, "PLRARMS4", "ORANGE", "KEDYE06", 6),
            (3, 1, "PLRARMS4", "PURPLE", "KEDYE07", 7),
            (3, 1, "PLRARMS4", "RED", "KEDYE08", 8),
            (3, 1, "PLRARMS4", "YELLOW", "KEDYE09", 9),
            (3, 1, "PLRARMS4", "DWHITE", "KEDYE10", 10),
            (3, 1, "PLRARMS4", "DPURPLE", "KEDYE11", 11),
            (3, 1, "PLRARMS4", "DBLUE", "KEDYE12", 12),
            (3, 1, "PLRARMS4", "DGREEN", "KEDYE13", 13),
            (3, 1, "PLRARMS4", "DRED", "KEDYE14", 14),
            (3, 1, "PLRARMS4", "DCYAN", "KEDYE15", 15),
            (3, 2, "PLRARMS4", "GOLD", "KEGOLD", 255),
        ],
        104 => &[ // ITEM_LEGS_1
            (1, 1, "PLRLEGS0", "DYELLOW", "KELINEN", 255),
            (1, 2, "PLRLEGS0", "WHITE", "KEDYE00", 0),
            (1, 2, "PLRLEGS0", "BLACK", "KEDYE01", 1),
            (1, 2, "PLRLEGS0", "BLUE", "KEDYE02", 2),
            (1, 2, "PLRLEGS0", "CYAN", "KEDYE03", 3),
            (1, 2, "PLRLEGS0", "GREEN", "KEDYE04", 4),
            (1, 2, "PLRLEGS0", "MAGENTA", "KEDYE05", 5),
            (1, 2, "PLRLEGS0", "ORANGE", "KEDYE06", 6),
            (1, 2, "PLRLEGS0", "PURPLE", "KEDYE07", 7),
            (1, 2, "PLRLEGS0", "RED", "KEDYE08", 8),
            (1, 2, "PLRLEGS0", "YELLOW", "KEDYE09", 9),
            (1, 2, "PLRLEGS0", "DWHITE", "KEDYE10", 10),
            (1, 2, "PLRLEGS0", "DPURPLE", "KEDYE11", 11),
            (1, 2, "PLRLEGS0", "DBLUE", "KEDYE12", 12),
            (1, 2, "PLRLEGS0", "DGREEN", "KEDYE13", 13),
            (1, 2, "PLRLEGS0", "DRED", "KEDYE14", 14),
            (1, 2, "PLRLEGS0", "DCYAN", "KEDYE15", 15),
            (1, 3, "PLRLEGS0", "SHADLEG0", "SHADKL1", 255),
        ],
        108 => &[ // ITEM_LEGS_2
            (1, 1, "PLRLEGS1", "STEEL", "KECHAIN", 255),
            (1, 3, "PLRLEGS1", "SHADLEG1", "SHADKL2", 255),
            (5, 2, "PLRFEET0", "WHITE", "KEDYE00", 0),
            (5, 2, "PLRFEET0", "BLACK", "KEDYE01", 1),
            (5, 2, "PLRFEET0", "BLUE", "KEDYE02", 2),
            (5, 2, "PLRFEET0", "CYAN", "KEDYE03", 3),
            (5, 2, "PLRFEET0", "GREEN", "KEDYE04", 4),
            (5, 2, "PLRFEET0", "MAGENTA", "KEDYE05", 5),
            (5, 2, "PLRFEET0", "ORANGE", "KEDYE06", 6),
            (5, 2, "PLRFEET0", "PURPLE", "KEDYE07", 7),
            (5, 2, "PLRFEET0", "RED", "KEDYE08", 8),
            (5, 2, "PLRFEET0", "YELLOW", "KEDYE09", 9),
            (5, 2, "PLRFEET0", "DWHITE", "KEDYE10", 10),
            (5, 2, "PLRFEET0", "DPURPLE", "KEDYE11", 11),
            (5, 2, "PLRFEET0", "DBLUE", "KEDYE12", 12),
            (5, 2, "PLRFEET0", "DGREEN", "KEDYE13", 13),
            (5, 2, "PLRFEET0", "DRED", "KEDYE14", 14),
            (5, 2, "PLRFEET0", "DCYAN", "KEDYE15", 15),
        ],
        112 => &[ // ITEM_LEGS_3
            (1, 1, "PLRLEGS2", "STEEL", "KEPLATE", 255),
            (1, 2, "PLRLEGS2", "STEEL", "KEPLATE", 255),
            (1, 3, "PLRLEGS2", "SHADLEG2", "SHADKL3", 255),
            (5, 0, "PLRFEET2", "WHITE", "KEDYE00", 0),
            (5, 0, "PLRFEET2", "BLACK", "KEDYE01", 1),
            (5, 0, "PLRFEET2", "BLUE", "KEDYE02", 2),
            (5, 0, "PLRFEET2", "CYAN", "KEDYE03", 3),
            (5, 0, "PLRFEET2", "GREEN", "KEDYE04", 4),
            (5, 0, "PLRFEET2", "MAGENTA", "KEDYE05", 5),
            (5, 0, "PLRFEET2", "ORANGE", "KEDYE06", 6),
            (5, 0, "PLRFEET2", "PURPLE", "KEDYE07", 7),
            (5, 0, "PLRFEET2", "RED", "KEDYE08", 8),
            (5, 0, "PLRFEET2", "YELLOW", "KEDYE09", 9),
            (5, 0, "PLRFEET2", "DWHITE", "KEDYE10", 10),
            (5, 0, "PLRFEET2", "DPURPLE", "KEDYE11", 11),
            (5, 0, "PLRFEET2", "DBLUE", "KEDYE12", 12),
            (5, 0, "PLRFEET2", "DGREEN", "KEDYE13", 13),
            (5, 0, "PLRFEET2", "DRED", "KEDYE14", 14),
            (5, 0, "PLRFEET2", "DCYAN", "KEDYE15", 15),
            (5, 1, "PLRFEET2", "STEEL", "KEPLATE", 255),
            (5, 2, "PLRFEET2", "STEEL", "KEPLATE", 255),
            (5, 3, "PLRFEET2", "SHADLEG2", "SHADKL3", 255),
            (1, 2, "PLRPANT3", "WHITE", "KEDYE00", 0),
            (1, 2, "PLRPANT3", "BLACK", "KEDYE01", 1),
            (1, 2, "PLRPANT3", "BLUE", "KEDYE02", 2),
            (1, 2, "PLRPANT3", "CYAN", "KEDYE03", 3),
            (1, 2, "PLRPANT3", "GREEN", "KEDYE04", 4),
            (1, 2, "PLRPANT3", "MAGENTA", "KEDYE05", 5),
            (1, 2, "PLRPANT3", "ORANGE", "KEDYE06", 6),
            (1, 2, "PLRPANT3", "PURPLE", "KEDYE07", 7),
            (1, 2, "PLRPANT3", "RED", "KEDYE08", 8),
            (1, 2, "PLRPANT3", "YELLOW", "KEDYE09", 9),
            (1, 2, "PLRPANT3", "DWHITE", "KEDYE10", 10),
            (1, 2, "PLRPANT3", "DPURPLE", "KEDYE11", 11),
            (1, 2, "PLRPANT3", "DBLUE", "KEDYE12", 12),
            (1, 2, "PLRPANT3", "DGREEN", "KEDYE13", 13),
            (1, 2, "PLRPANT3", "DRED", "KEDYE14", 14),
            (1, 2, "PLRPANT3", "DCYAN", "KEDYE15", 15),
            (5, 0, "PLRSHOE3", "STEEL", "KEPLATE", 255),
        ],
        116 => &[ // ITEM_LEGS_4
            (1, 1, "PLRLEGS3", "STEEL", "KEHEAVY", 255),
            (1, 2, "PLRLEGS3", "STEEL", "KEHEAVY", 255),
            (1, 3, "PLRLEGS3", "SHADBOD3", "SHADKC4", 255),
            (5, 0, "PLRFEET3", "WHITE", "KEDYE00", 0),
            (5, 0, "PLRFEET3", "BLACK", "KEDYE01", 1),
            (5, 0, "PLRFEET3", "BLUE", "KEDYE02", 2),
            (5, 0, "PLRFEET3", "CYAN", "KEDYE03", 3),
            (5, 0, "PLRFEET3", "GREEN", "KEDYE04", 4),
            (5, 0, "PLRFEET3", "MAGENTA", "KEDYE05", 5),
            (5, 0, "PLRFEET3", "ORANGE", "KEDYE06", 6),
            (5, 0, "PLRFEET3", "PURPLE", "KEDYE07", 7),
            (5, 0, "PLRFEET3", "RED", "KEDYE08", 8),
            (5, 0, "PLRFEET3", "YELLOW", "KEDYE09", 9),
            (5, 0, "PLRFEET3", "DWHITE", "KEDYE10", 10),
            (5, 0, "PLRFEET3", "DPURPLE", "KEDYE11", 11),
            (5, 0, "PLRFEET3", "DBLUE", "KEDYE12", 12),
            (5, 0, "PLRFEET3", "DGREEN", "KEDYE13", 13),
            (5, 0, "PLRFEET3", "DRED", "KEDYE14", 14),
            (5, 0, "PLRFEET3", "DCYAN", "KEDYE15", 15),
            (5, 1, "PLRFEET3", "STEEL", "KEHEAVY", 255),
            (5, 3, "PLRFEET3", "SHADBOD3", "SHADKC4", 255),
        ],
        120 => &[ // ITEM_LEGS_5
            (1, 3, "PLRLEGS4", "SHADLEG4", "SHADKL5", 255),
            (5, 0, "PLRFEET4", "WHITE", "KEDYE00", 0),
            (5, 0, "PLRFEET4", "BLACK", "KEDYE01", 1),
            (5, 0, "PLRFEET4", "BLUE", "KEDYE02", 2),
            (5, 0, "PLRFEET4", "CYAN", "KEDYE03", 3),
            (5, 0, "PLRFEET4", "GREEN", "KEDYE04", 4),
            (5, 0, "PLRFEET4", "MAGENTA", "KEDYE05", 5),
            (5, 0, "PLRFEET4", "ORANGE", "KEDYE06", 6),
            (5, 0, "PLRFEET4", "PURPLE", "KEDYE07", 7),
            (5, 0, "PLRFEET4", "RED", "KEDYE08", 8),
            (5, 0, "PLRFEET4", "YELLOW", "KEDYE09", 9),
            (5, 0, "PLRFEET4", "DWHITE", "KEDYE10", 10),
            (5, 0, "PLRFEET4", "DPURPLE", "KEDYE11", 11),
            (5, 0, "PLRFEET4", "DBLUE", "KEDYE12", 12),
            (5, 0, "PLRFEET4", "DGREEN", "KEDYE13", 13),
            (5, 0, "PLRFEET4", "DRED", "KEDYE14", 14),
            (5, 0, "PLRFEET4", "DCYAN", "KEDYE15", 15),
            (5, 1, "PLRFEET4", "GOLD", "KEGOLD", 255),
            (5, 3, "PLRFEET4", "SHADBOD3", "SHADKC4", 255),
        ],
        136 => &[ // ITEM_DAGGER
            (255, 0, "DAGGER", "STEEL", "KEFORGE", 255),
            (255, 1, "DAGGER", "=SWORD", "=KESTIL", 255),
            (255, 3, "DAGGER", "SHADDAGR", "SHADKDAG", 255),
        ],
        144 => &[ // ITEM_SHORT_SWORD
            (255, 0, "SSWORD", "STEEL", "KEFORGE", 255),
            (255, 1, "SSWORD", "=SWORD", "=KESHORT", 255),
            (255, 3, "SSWORD", "SHADSWRD", "SHADKSW", 255),
        ],
        152 => &[ // ITEM_SWORD
            (255, 0, "SWORD", "STEEL", "KEFORGE", 255),
            (255, 1, "SWORD", "=SWORD", "=KESWRD", 255),
            (255, 3, "SWORD", "SHADSWRD", "SHADKSW", 255),
        ],
        160 => &[ // ITEM_GREAT_SWORD
            (255, 0, "GSWORD", "STEEL", "KEFORGE", 255),
            (255, 1, "GSWORD", "=GSWORD", "=KEGREAT", 255),
            (255, 3, "GSWORD", "SHADSWRD", "SHADKGS", 255),
        ],
        168 => &[ // ITEM_OBSIDIAN_BLADE
            (255, 0, "OBLADE", "DSTEEL", "KEDUSK", 255),
            (255, 1, "OBLADE", "=OBLADE", "=KEONYX", 255),
            (255, 3, "OBLADE", "=OBLADE", "=KEONYX", 255),
        ],
        176 => &[ // ITEM_DRAGON_SWORD
            (255, 0, "DSWORD", "STEEL", "KEFORGE", 255),
            (255, 1, "DSWORD", "=DSWORD", "=KEDRGN", 255),
            (255, 3, "DSWORD", "SHADSWRD", "SHADKDR", 255),
        ],
        184 => &[ // ITEM_HAMMER
            (255, 0, "HAMMER", "STEEL", "KEFORGE", 255),
            (255, 1, "HAMMER", "=HAMMER", "=KEFORGE", 255),
        ],
        192 => &[ // ITEM_PICK_AXE
            (255, 0, "PICK", "STEEL", "KEFORGE", 255),
            (255, 1, "PICK", "=PICK", "=KEHAFT", 255),
            (255, 3, "PICK", "STEEL", "KEFORGE", 255),
        ],
        200 => &[ // ITEM_HATCHET
            (255, 0, "HATCHET", "STEEL", "KEFORGE", 255),
            (255, 1, "HATCHET", "=PICK", "=KEHAFT", 255),
            (255, 3, "HATCHET", "ORANGE", "KEOCHRE", 255),
        ],
        208 => &[ // ITEM_MACE
            (255, 0, "MACE", "DSTEEL", "KEBLACK", 255),
            (255, 1, "MACE", "=MACE", "=KEFLAIL", 255),
        ],
        216 => &[ // ITEM_BROAD_AXE
            (255, 0, "BAXE", "STEEL", "KEFORGE", 255),
            (255, 1, "BAXE", "=PICK", "=KEHAFT", 255),
            (255, 3, "BAXE", "RED", "KEEMBER", 255),
        ],
        224 => &[ // ITEM_WAR_HAMMER
            (255, 0, "WARHAM", "GOLD", "KEGOLD", 255),
            (255, 1, "WARHAM", "=WARHAM", "=KEWARG", 255),
            (255, 2, "WARHAM", "=MACE", "=KEFLAIL", 255),
        ],
        _ => &[],
    }
}

impl Game {
    fn equipment_visual_file(&self, name: &str, kind: u8) -> Ptr {
        let index = self.sdf_find_filetype(name, kind);
        if index == NULL { NULL } else { self.sdf_index_get_data(index) }
    }

    fn apply_equipment_visual(&mut self, ch: Character, item: u16, grip: u32) {
        for &(part, tex, model, old, new, dye) in bindings(item) {
            let part = if part == 255 { grip } else { part };
            if dye != 255 && self.mem[ch.equip_colors(1)] & 15 != dye {
                continue;
            }
            let slot = ch.model(part).ptr();
            let expected_model = self.equipment_visual_file(model, SDF_FILE_IS_RDY);
            if expected_model == NULL || self.model_slot_get_ptr(slot) != expected_model {
                continue;
            }
            let source = self.equipment_visual_file(old, SDF_FILE_IS_RGB);
            let destination = self.equipment_visual_file(new, SDF_FILE_IS_RGB);
            if source != NULL && destination != NULL && self.model_slot_texture(slot, tex) == source {
                self.model_slot_set_ptr(slot + 4 + tex * 4, destination);
            }
        }
    }

    // Native CPLAYER finishes composition by running the existing two hand model callbacks.
    // The old callback always clears/rebuilds its model: no persistent or global texture overwrite.
    pub(crate) fn equipment_visuals_after_setup(&mut self, weapon: u16, grip: u16) {
        let Some(ch) = self.current_character() else { return };
        if self.mem[ch.team()] != TEAM_GOOD { return; }
        let player = self.equipment_visual_file("CPLAYER", SDF_FILE_IS_RUN);
        if player == NULL || self.object.main_character_script_start[ch.number() as usize] != player {
            return;
        }
        // Only real humanoid CPLAYER slot assemblies are eligible. Shape model setup takes a
        // different route and has no matching classic model. NPC, projectiles and drop art stay original.
        let part = match grip {
            520 => 11,
            544 => 12,
            _ => return,
        };
        self.apply_equipment_visual(ch, weapon, part);
        if part == 11 && matches!(weapon, 56 | 60) {
            // IQUIVER.ModelTweak already checked inventory and mounted the exact LEFT2 model.
            // Do not create a quiver or change its ammo.
            self.apply_equipment_visual(ch, 10, part);
        }
        if part == 12 {
            let body = self.mem.item(ch.body_armor());
            let legs = self.mem.item(ch.leg_armor());
            self.apply_equipment_visual(ch, body, part);
            self.apply_equipment_visual(ch, legs, part);
        }
    }
}

// Capture-only inverse of the exact cosmetic pointer substitutions. This never
// changes production state and is used only on the isolated native screenshot actor.
#[cfg(test)]
impl Game {
    pub(crate) fn equipment_r1_capture_revert(&mut self, ch: Character) -> usize {
        let mut count = 0;
        let items = [
            (self.mem.item(ch.weapon(0)), 11),
            (self.mem.item(ch.weapon(1)), 12),
            (self.mem.item(ch.body_armor()), 12),
            (self.mem.item(ch.leg_armor()), 12),
        ];
        for (item, grip) in items {
            for &(part, tex, model, old, new, dye) in bindings(item) {
                let part = if part == 255 { grip } else { part };
                if dye != 255 && self.mem[ch.equip_colors(1)] & 15 != dye { continue; }
                let slot = ch.model(part).ptr();
                let expected_model = self.equipment_visual_file(model, SDF_FILE_IS_RDY);
                if expected_model == NULL || self.model_slot_get_ptr(slot) != expected_model { continue; }
                let source = self.equipment_visual_file(old, SDF_FILE_IS_RGB);
                let destination = self.equipment_visual_file(new, SDF_FILE_IS_RGB);
                if source != NULL && destination != NULL && self.model_slot_texture(slot, tex) == destination {
                    self.model_slot_set_ptr(slot + 4 + tex * 4, source);
                    count += 1;
                }
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    #[test]
    fn classic_gear_binds_exact_materials_without_changing_face_or_armour_identity() {
        let mut r = TestRoom::new();
        let hero = r.spawn_player([0., 0.], 0);
        let face = r.model_slot_get_ptr(hero.model(6).ptr());
        r.mem.set_item(hero.body_armor(), 88);
        r.mem.set_item(hero.leg_armor(), 108);
        r.mem.set_item(hero.weapon(1), 152);
        r.run_function(hero, FAST_FUNCTION_MODELSETUP);
        assert_eq!(r.model_slot_get_ptr(hero.model(6).ptr()), face);
        assert_eq!(r.model_slot_get_ptr(hero.model(12).ptr()), r.file("SWORD", SDF_FILE_IS_RDY));
        assert_eq!(r.model_slot_texture(hero.model(12).ptr(), 0), r.file("KEFORGE", SDF_FILE_IS_RGB));
        assert_eq!(r.model_slot_texture(hero.model(12).ptr(), 1), r.file("=KESWRD", SDF_FILE_IS_RGB));
        assert_eq!(r.model_slot_texture(hero.model(12).ptr(), 2), r.file("LITESWIP", SDF_FILE_IS_RGB));
        assert_eq!(r.model_slot_texture(hero.model(2).ptr(), 1), r.file("KECHAIN", SDF_FILE_IS_RGB));
        assert_eq!(r.model_slot_texture(hero.model(2).ptr(), 2), r.file("=ARMOR", SDF_FILE_IS_RGB));
        r.mem.set_item(hero.weapon(1), 1560); // Forest sword must keep its material
        r.mem.set_item(hero.body_armor(), 1540); // Forest body keeps regional model and art
        r.run_function(hero, FAST_FUNCTION_MODELSETUP);
        assert_eq!(r.model_slot_get_ptr(hero.model(2).ptr()), r.file("FHBODY", SDF_FILE_IS_RDY));
        assert_eq!(r.model_slot_texture(hero.model(2).ptr(), 1), r.file("FHBODY", SDF_FILE_IS_RGB));
        assert_ne!(r.model_slot_texture(hero.model(12).ptr(), 0), r.file("KEFORGE", SDF_FILE_IS_RGB));
        r.mem.set_item(hero.weapon(1), 0);
        r.mem.set_item(hero.body_armor(), 0);
        r.run_function(hero, FAST_FUNCTION_MODELSETUP);
        assert_eq!(r.model_slot_get_ptr(hero.model(12).ptr()), NULL);
        assert_eq!(r.model_slot_get_ptr(hero.model(6).ptr()), face);
    }

    #[test]
    fn classic_armour_dyes_keep_all_indices_and_helmet_route() {
        let mut r = TestRoom::new();
        let hero = r.spawn_player([0., 0.], 0);
        r.mem.set_item(hero.body_armor(), 88);
        r.mem.set_item(hero.helmet(), 68);
        for dye in 0..16 {
            r.mem[hero.equip_colors(1)] = dye;
            r.run_function(hero, FAST_FUNCTION_MODELSETUP);
            let name = format!("KEDYE{dye:02}");
            assert_eq!(r.model_slot_texture(hero.model(3).ptr(), 2), r.file(&name, SDF_FILE_IS_RGB));
            assert_eq!(r.model_slot_get_ptr(hero.model(7).ptr()), r.file("RKCHAIN", SDF_FILE_IS_RDY));
        }
    }
}
