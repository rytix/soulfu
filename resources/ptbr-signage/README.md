# Brazilian Portuguese environmental signage — art follow-up

The runtime catalog and 77 legacy book pages have already been localized. The following nine **active references** were identified by inspecting the current texture atlas images and references in the 1.0 source. The nine Portuguese atlas variants are shipped alongside the original assets and selected at draw time for language ID 6. All other languages use the original artwork. This list is a verified starting inventory, not a proof that every environment texture is free of English text.

| Source atlas | Active reference | Text replacements, reading order |
| --- | --- | --- |
| MPKCSIGN.JPG | TOWN000.SRF | ARENA → ARENA; SUPPLIES → SUPRIMENTOS; WEAPONS → ARMAS; ARMOR → ARMADURAS; MAGIC → MAGIA |
| KCPETS.JPG | CELLR008.SRF | PETS → MASCOTES |
| MPFSIGN.JPG | FORARTR1.DAT | SUPPLIES → SUPRIMENTOS; WEAPONS → ARMAS; ARMOR → ARMADURAS; MAGIC → MAGIA |
| MPZGSIG.JPG | CAVESTN0.SRF | SUPPLIES → SUPRIMENTOS; WEAPONS → ARMAS; ARMOR → ARMADURAS; MAGIC → MAGIA |
| MPZDSIG.JPG | DESTOWN0.SRF | WEAPONS → ARMAS; MAGIC → MAGIA; INN → POUSADA; ARMOR → ARMADURAS; MARKET → MERCADO; SUPPLIES → SUPRIMENTOS; FAITH → FÉ; OASIS → OÁSIS |
| MPZMSIG.JPG | MINESTN0.SRF | SUPPLIES → SUPRIMENTOS; WEAPONS → ARMAS; ARMOR → ARMADURAS; ALLIES → ALIADOS |
| MPZTSIG.JPG | WIZTWN0.SRF | SPELLS → FEITIÇOS; STAFFS → CAJADOS; LIBRARY → BIBLIOTECA; BOOKS → LIVROS |
| MPZWSIG.JPG | WIZCITY0.SRF | SPELLS → FEITIÇOS; ARMS → ARMAS; BOOKS → LIVROS; GEAR → EQUIPAMENTOS |
| TWSIGN.JPG | WIZAPP0, WIZARC00, WIZAST00, WIZAVY00, WIZBOSS0, WIZBOSS1, WIZLAB00, WIZREL00, WIZRUN00, WIZSCR00 | SPELLS → FEITIÇOS; STAFFS → CAJADOS; LIBRARY → BIBLIOTECA; BOOKS → LIVROS |

Art constraints: leave every original asset byte-identical and make a separate Portuguese variant. Match exact original width, height, cell positions, UVs, frames, icons, background colors, material, alpha convention and style. Alter only the lettering inside each existing label; fit long Portuguese labels without touching icons or frames. Preserve label contrast and accents. Use short alternatives (e.g. ITENS for SUPRIMENTOS) only when the existing plaque cannot fit the full word legibly. No new maps, meshes, collisions, material slots, UI or scripts.

Engineering follow-up: use an exact allowlist of atlas name pairs, switch to the Portuguese variant only for saved language ID 6, leave fallback and IDs 0–5 unchanged. Verify native in-game material routing on all listed maps, no UV shift, font readable in all camera modes, one-time texture upload and no duplicate allocation or change to the original English art. Original assets and geometry are never overwritten.

Other atlases inspected but not found in current direct binary references: ELRSIGN, GNSIGNS, KZTSIGN, DTSIGNS, DWFSIGN, WV5SIGN, WVCYSIGN. Recheck indirect references before removing or changing any legacy asset. Do not delete them.
