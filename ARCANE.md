# Arcane Knowledge

A new Wizard carries an Apprentice Grimoire in the left hand and an Apprentice Staff in the right. The three spells which used to be items are already learned, including the starting second-tier spell. The first is bound to Left. The other two start as favorites too.

## During play

* Quick-use the equipped book in the inventory. Pick a tier and a spell. Unknown pages are dim, sealed pages name the required book, and Learn consumes no mana. A book sets the ceiling for learning. Casting still checks intelligence, mana and the individual spell rules. Switching books never erases knowledge.
* Pick 1 through 5 to replace a favorite. Left, Right, Special 1 and Special 2 set the four independent shortcuts. Choose the same spell and action again to clear the shortcut and use the underlying item, including Jump. The HUD uses your configured action names. A dim icon signals low intelligence or mana.
* Hold Q on the keyboard or L3 on a pad. Point with the normal wheel controls and press the action you want to change. Release Q or L3 to close. Releasing without pressing an action cancels. The game keeps running.
* E or R3 attacks with the staff even when Right casts a spell. These dedicated controls are fixed. Avoid mapping another action to the same inputs.
* In a compatible store, Arcana cycles through equipment with four pages, six pages, and ordinary stock. The first copy goes into the journal even with a full bag. A spare is an item you can sell. Other classes keep their original orbs.

|Tier|Store|Staff / book|Page IDs|Mana and rate|Cost credit|Price per piece|
|---|---|---|---|---|---|---|
|I|Castle magic|360 / 365|232-237|base|0%|60|
|II|Forest magic|361 / 366|238-243|+10%|0%|150|
|III|Gnome magic|362 / 367|244-249|+20%|5%|350|
|IV|Dwarf general|363 / 368|250-255|+30%|10%|650|
|V|Dwarf weapons|364 / 369|370-375|+40%|15%|900|

The fifth staff also returns 3% of maximum mana, rounded, when the player kills a hostile, unowned room monster. Each staff replaces the prior bonus. Increasing capacity never fills it. Spells require the normal upfront price. Every 100 accumulated percentage points of credit returns one mana after payment, respecting reserved mana. The six last spells require 50 intelligence and cost 10, 9, 8, 8, 5 and 12 mana in order.

## Implementation

The database in datadir/ITEMREG.SRC still resolves the original twenty-four scripts. ARCANE.SRC forwards presses and releases to their item events. IARC.SRC handles the last six. PARC.SRC owns temporary fields. CAGUARD.SRC uses the forest AI with a separate lifetime and no pet slot. WARC.SRC shares icons with the inventory and the wheel. PSHOP.SRC fills the existing six slots. RANDOM.SRC adds regional staff rolls. The normal room files decide where shops exist.

The journal in src/world/arcane.rs is indexed by character. Page indices 0-23 map to 232-255 and 24-29 map to 370-375. The optional ARC1 trailer after AMMO stores 18 bytes per character. Two little-endian 32-bit masks hold seen and learned pages. Nine one-based bytes hold five favorites and four actions. Zero means empty. The last byte is the applied capacity bonus. Shield time, fractional credit and pending notices are transient. Legacy Wizard orbs migrate at load, preserving action positions and unrelated gear. Keep backups before using a development build. Older builds cannot preserve new data when saving again.

Run cargo test --bin soulfu arcane:: for routine checks. The ignored screenshot and save tests require a controlled test environment. Never run the save checks against an ordinary profile. See AGENTS.md for both build configurations and the replay comparison rules.
