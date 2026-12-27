# Arcane Knowledge

A new Wizard carries an Apprentice Grimoire in the left hand and an Apprentice Staff in the right. Three spells start learned, favorited and bound to the book, Right and Special 1; Special 2 is empty. The ordinary actions still work until Mage Mode is entered.

## During play

* Confirm (A on a gamepad) on the grimoire in inventory opens its library directly. Context/quick equipment still lets a player choose a deliberate equipment slot. D-pad or stick moves focus, Confirm picks, Back closes. Unseen pages display no spell name, icon or description. Discovered pages show their rules, mana cost, intelligence requirement and damage/effect. Sealed pages name the required book. Learn consumes no mana. Switching books never erases knowledge.
* Pick 1 through 5 to replace a favorite. Left, Right, Special 1 and Special 2 set the four independent mage actions. Choose the same spell and action again to clear the binding. Normal gear is untouched. A dim icon indicates low mana or intelligence.
* Tap the equipped grimoire button to cast the spell bound to that button. Hold for 15 frames to open the five-favorite wheel. Point with the stick or D-pad and press one of the action buttons to replace its mage binding. Release on a favorite with no other assignment to assign the book's own button. Release on the center to cancel. Selection never casts.
* Tap the equipped staff button outside Mage Mode for its physical strike. Hold for 30 frames (half a second) to enter Mage Mode immediately; the HUD displays the four mage bindings in place of the ordinary actions. Tap any of them to cast. Hold the same staff button for half a second to return to the normal four actions. Both items stay equipped. Opening a menu, leaving the room, dying or removing one of the two items exits Mage Mode. No extra inputs are needed.
* Thirteen spells that used to aim while held now use two separate taps for Wizard journal spells: tap once to aim, use the ordinary movement input to choose an eligible target, tap again to confirm. A different action cancels. Invalid locations do not consume mana. Instant spells are still instant, and other classes keep the original item controls.
* In a compatible store, Arcana cycles between equipment, pages and ordinary stock. The first copy goes into the journal even with a full bag. A spare is an item you can sell. Other classes keep their original orbs.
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

The journal in src/world/arcane.rs is indexed by character. Page indices 0-23 map to 232-255 and 24-29 map to 370-375. The optional ARC1 trailer stores 18 bytes per character. AMMO, ARC1 and SIEG can be read in any order once. ARC2 (26 bytes per character) from a later experimental build is read for the original thirty pages only. Unknown, duplicate or truncated extensions stop the parser. The Castle Arena snapshots all journal data, so temporary knowledge cannot leak into campaign saves. Two little-endian 32-bit masks hold seen and learned pages. Nine one-based bytes hold five favorites and four actions. Zero means empty. The last byte is the applied capacity bonus. Shield time, fractional credit and pending notices are transient. Legacy Wizard orbs migrate at load, preserving action positions and unrelated gear. Keep backups before using a development build. Older builds cannot preserve new data when saving again.

Run cargo test --bin soulfu arcane:: for routine checks. The ignored screenshot and save tests require a controlled test environment. Never run the save checks against an ordinary profile. See AGENTS.md for both build configurations and the replay comparison rules.
