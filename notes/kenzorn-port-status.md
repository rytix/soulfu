# Original monster art migration (work in progress)

Base: Rust master's Forest integration (bbfa40c17bdab88bfa6e539c8a6c5cee06d6ece7).
Source: approved Kenzorn original-monster branch 1d0a1ccd643a1e26503754857a181ebd51bf1e88.

The five approved Zombi model and texture files are imported. The existing native ModelSetup
selects these for subtype zero; other undead variants and the headless cap remain unchanged.
ZOMBANIM.DDD was compared byte-for-byte and remains unchanged, including the limping walk.
The Rust renderer uses the opt-in fine-contour marker. A focused headless test checks the
five original variant model selections. No changes to combat, drops, levels, save fields or AI.
