# Kenzorn development review — 2026-12-29

This is a work-in-progress review branch for Rytix. It is not a release and is not intended to be merged into master as-is. Base: master 4745ff5c2f8798e1669cb4a51f7347780efbb5bb.

The gameplay snapshot contains the current local Rust development source, regional art/resources, UI, class changes, camera and collision changes, more active monsters and bosses, and the reordered 59-scene Test Game. It preserves the existing replay expectations and all tracked base files. There are no binaries, personal saves, local configs, or tool files in this branch.

Validation at the snapshot:
- Native resource pack succeeded (84,266,277 bytes), and the release test binary compiled.
- Earlier focused playtest batch: 16/16 passed.
- Next focused batch: 25/29 passed, including camera cutaway, desert texture continuity, boss cadence, hostile contact and Wizard Tower patrol/aggression. Four cases were still being retested: forest lateral gate lane, dwarf stair landing, siege path to the player, Runic Sentinel shoulder projectile.
- The current 23-case native test batch is in progress. Full normal/devtool/replay suites have not been revalidated at this snapshot; do not update expected recordings to hide regressions.
- Gurmmeroff's two-character encounter and new sound assets are still being integrated separately and are not in this compiled gameplay snapshot.

## Reproduction

Follow AGENTS.md. Use the original safe Rust engine and keep networking off. Pack: cargo run --release -- --pack. Tests: cargo test and cargo test --features devtool --target-dir target/devtool. For the focused optimized native test build, use the release profile with CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true and run only the named tests.

This review branch also receives a separate opt-in indexed renderer experiment and hardware-only benchmark commit, so gameplay and rendering can be reviewed independently. The indexed path stays off by default. The earlier native 1920x1080, two-independent-view Cellar test with 12 monsters, contours and shadows measured 24.2 to 34.9 FPS in CELLRBS0 and 22.5 to 40.5 FPS in CELLRBS1. This is not a stable 60 FPS result. All 48 sampled frames in each optimized case exceeded 16.67 ms. Those measurements were from the original dedicated renderer candidate, not from this combined branch.

Benchmark reproduction after the renderer commit: use SOULFU_SPLIT_BENCH_PLAYERS=2, SOULFU_INDEXED=0 or 1, CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true, and cargo test --release native_cellar_split_indexed_ab -- --ignored --nocapture --test-threads=1. Run the two modes separately with no concurrent games. The test is deliberately ignored by default.
