# Knoxide status

## Progress on the ten blockers (2026-12-23)

Unpatched headless `--new-game` on 42.23 now reaches `IngameState` with 33 to 44
zombies and the player walks on W. Lua stack traces in an 1800-frame run
dropped from 804 to 2. A windowed run and save/reload are not rechecked yet.

| Item | State |
| --- | --- |
| 1 `GameFile`, `iter()` | Done (`bind_game_file.rs`), unit test |
| 2 borrow panic | Done, verified in the headless run |
| 3 `CHAMBER_ROUND` | Added; not tried in play |
| 4 plug state | Bound. `canUnplug` uses our own rule, the state is not saved, and the menu option is missing |
| 5 `nullifyAiming` | Done, unit test |
| 6 `CheatType` | Done, plus `isInvisible` and `isNoClip` |
| 7 `DayLength` | Done; 27 choices, as in a normal client |
| 8 Linux audio | Banks decode; `footstep_parameter_sheets_...` still fails; not listened to |
| 9 Lua classes | `IsoObjectChange`, `WeaponReloadType`, `sendObjectChange` done; `FixingManager` and `BuildLogic` open |
| 10 world systems | Open. Most world context menu entries are also missing |

`FixingManager`: no public source found for the repair amount and failure
chance. Needs the user's decision before it is implemented.

`MOHutch.lua:100` still fails: `getSquare()` is nil after removal.

## Phase 0: baseline (2026-12-23) - done, waiting for approval

Base: upstream `1049195d`, branch `knoxide`. Machine: CachyOS (Wayland), 8
threads, 15 GiB RAM, Intel Arc A750, Rust 1.100.1. Game: Build **42.23.0**;
upstream targets 42.21 and was run with 42.22 assets.

| Check | Result |
| --- | --- |
| Release build | OK, 3 min 17 s clean |
| Workspace tests, no game | 3480 passed, 0 failed, 33 ignored; 2 doc tests passed |
| Same tests with `PZ_GAME_DIR` | 3478 passed, 2 failed |
| Game-only (`--ignored`) tests | 26 passed, 7 failed |
| Unmodified `--new-game`, headless and windowed | Fails at boot (exit 1) |
| Unmodified menu, 60 headless frames | Background drawn, no buttons visible |

Failing tests with the game installed:
- `pz-lua-api`: `game_jar_cheat_types`, `jar_names_extend_the_built_in_lists`
- `pz-audio`: `decodes_every_game_bank`, `rain_layers_follow_...`,
  `footstep_parameter_sheets_...`, `nested_placement_starts_...`
- `pz-engine`: `installed_ambiance_...`, `installed_window_smash_...`,
  `installed_assets_new_game_moves_animates_and_saves_on_close`

### With throwaway diagnostic patches (not in the source tree)

Lua stand-ins for `GameFile` and `iter`, a guessed `CHAMBER_ROUND` id, and
`chunk_vehicles` returning `None` when the world is already borrowed. With them:
- gameplay was reached headless and windowed, with 28 to 33 zombies;
- in a windowed session the saved player position moved from x 10695.5 to
  10699.4, and the client closed cleanly after saving;
- a save from one process loaded in another at the same position. Inventory
  and world contents were not compared.

Not measured: frame rate, combat, containers, eating, sleeping.

### First ten playability blockers

1. `GameFile` and the global `iter()` are unbound. `MainOptions.loadKeys`
   fails and no game starts.
2. `RefCell already borrowed` panic on entering gameplay:
   `EngineVehicleWorld::chunk_vehicles` calls `with_world` while
   `IsoWorld::with_population` holds it. Hit in both windowed runs that got that far.
3. `KeybindId.CHAMBER_ROUND` is missing; `keyBinding.lua` stops at line 96,
   so the bindings after it are not registered.
4. `canUnplug` / `isUnplugged` are unbound. `ISInventoryPage.refreshBackpacks`
   fails inside `createPlayerData`; the inventory context menu is then nil.
5. `nullifyAiming` is unbound; clicks in the inventory raise errors.
6. The `CheatType` constructor shape changed, so `getCheatTypes()` is missing
   and `ISVersionWaterMark` raises an error every frame (1035 in one session).
7. The `DayLength` sandbox option is not read from the 42.23 jar;
   `ServerSettingsScreen.lua` stops loading.
8. No audio on Linux. `vorbis_setup.rs` reads pointers from `libfmod.so`
   without applying ELF relocations: all 161 header pointers are zero in the file.
9. Classes used by the game's Lua and never named in the Rust code:
   `IsoObjectChange` (31 files), `FixingManager`, `WeaponReloadType`,
   `BuildLogic`. Found by static search; the effect in play is untested.
10. World systems not wired per upstream's checklist (131 open items):
    vehicles, fire, animals, stairs, player death, full game save.

Also seen: `getSquare()` returns nil after removal in `MOHutch.lua:100`; no
Bink video decoder.

### Open points

- `pz-classfile` and its users read constants by walking bytecode in the
  installed jar. This is existing upstream behaviour, not decompiled source,
  but the user should confirm it fits the no-decompile rule.
