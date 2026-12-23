# Knoxide

Knoxide is a Rust port of the Project Zomboid Build 42 engine, based on
[pz-rs](https://github.com/H4ZM47/pz-rs) (MIT). It is unofficial and not
affiliated with The Indie Stone. Goal: Build 42 single-player playable end to
end, smoother than the original in large hordes, with the game's own Lua
unmodified. Multiplayer comes last; third-party mods are not a priority.

Read `docs/KNOXIDE_STATUS.md` first in every session and keep it up to date.

## Rules

- Speak Turkish with the user. Code, comments and commit messages are English.
- Keep every LICENSE file and copyright notice.
- Never commit game files, game Lua or decompiled code. Local-only material
  goes under the git-ignored `local/`.
- Use game files only from the user's install, read-only.
- **Do not decompile the game's Java code.** This overrides
  `CONTRIBUTING.md` and `docs/WORKSTREAMS.md`, which suggest a local
  decompile. Sources for missing behaviour: existing pz-rs code, the game's
  Lua, public documentation, in-game measurement. If these are not enough,
  stop and ask the user.
- Never touch `~/Zomboid`. Always pass a separate `--cache-dir` in tests.
- Do not rename crates; only the displayed name changes. Keep upstream merges easy.
- No push, repo creation or publishing without the user's approval.
- Do not say something works unless it was run. Back performance claims with
  before/after measurements.
- Small steps, small commits, relevant tests at each step. No unrelated refactoring.
- Work in phases; stop and report at the end of each one.

## Commands

```sh
export PZ_GAME_DIR=/path/to/ProjectZomboid/projectzomboid   # contains media/ and projectzomboid.jar

cargo build --release --locked -p pz-client
cargo test --release --locked --workspace --no-fail-fast            # no game needed
cargo test --release --locked -p <crate> -- --ignored               # needs PZ_GAME_DIR

# Headless. The loading screen alone took up to about 1000 frames here, so
# 120 frames do not reach gameplay; use 1500 or more.
cargo run --release -p pz-client -- --cache-dir local/cache \
  --new-game test --headless-frames 1500 --png local/out.png
# Windowed
cargo run --release -p pz-client -- --cache-dir local/cache --new-game test
cargo run --release -p pz-client -- --cache-dir local/cache --load-game Sandbox/test
```

Debug variables: `PZ_HEADLESS_TRACE=N` prints player position, state and zombie
count every N frames; `PZ_HEADLESS_INPUT=file` feeds `<frame> <key> down|up`
lines (W is 17); `PZ_HEADLESS_LUA=file` runs Lua after boot. Exit code 0 does
not mean gameplay was reached: check the trace for `IngameState` and read the
Lua errors in the log.

## Architecture

- `pz-client`: binary and options. `pz-engine`: boot, state machine
  (`GameLoadingState` -> `IngameState`), frame loop. Most integration work lands here.
- `pz-kahlua`: Lua compiler and VM. `pz-lua-api`: classes and globals exposed
  to the game's Lua (`bind_*.rs`), the largest crate.
- `pz-classfile`: reads constants out of the installed jar as data.
- World: `pz-world`, `pz-worldgen`, `pz-erosion`, `pz-lighting`.
- Characters: `pz-characters`, `pz-anim`, `pz-pathfind`, `pz-popman` (zombie population).
- Rendering: `pz-render` (draw list) -> `pz-iso-render` -> `pz-gpu` (wgpu).
- Audio: `pz-audio` decodes the FMOD banks; `pz-sound` holds the game sound logic.
- Glue crates: `pz-world-states`, `pz-world-popman`, `pz-world-sound`, `pz-world-render`.

Open integration work is listed in `docs/ENGINE-WIRING.md`; `docs/STATUS.md` is the map.
