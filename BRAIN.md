# BRAIN

Cosmogon: living-universe simulator. Rust workspace, Bevy 0.18 + bevy_egui 0.39 desktop app.
Full state, verification rules and traps: [HANDOFF.md](HANDOFF.md), [AGENTS.md](AGENTS.md), [ARCHITECTURE.md](ARCHITECTURE.md).

## Map
- `crates/cosmogon_sim` — deterministic simulation (golden fingerprint; UI work must not touch it).
- `crates/cosmogon_cli` — headless runner. `crates/cosmogon_core`, `cosmogon_physics` — math, orbits.
- `crates/cosmogon/src` — the app. `main.rs` wiring, `state.rs` AppState (MainMenu → Generating → Observing).
  - `ui/mod.rs` UiState, theme, `--panel`/`--menu` mapping. `ui/hud.rs` top bar (workspace tabs), bottom bar.
  - `ui/home.rs` HOME, sandbox sheet, loading screen. `ui/fluid.rs` CPU stable-fluids backdrop.
  - `ui/brand.rs` palette, orbit mark, underline tabs (wrap, primary nav), ember progress, help chips, curtain, `island` frame, `settle` fade, `window` (tool-window header + close; use for every floating window, keep the `Window::new` title as its id).
  - `ui/profile_screen.rs` + `profiles.rs` local profiles (Argon2id PIN hash); `persistence.rs` paths.
  - `ui/guide.rs` the Guide workspace. `ui/research.rs` research workspace. `render/` shaders and looks.

## Verify
`cargo test --release --workspace` (836 passed, 1 ignored on branch ui-redesign-slice). Visuals: `--capture PATH --capture-after N --quit`
with `--menu home|profiles|new|load|intro|loading` or `--new lab --panel control|guide|…`. `--menu loading` draws the loading screen in the menu state (capture never runs in Generating).
Run captures with `HOME=<scratch dir>` and seeded `profiles/<id>/profile.json` to test profiles without touching real data. Scripted starts (`--new`, `--load`, `--continue`, `--menu`) skip the picker and its PIN.

## Brand (ui-redesign-slice)
Evolved amber/graphite. VOID #07080B, GRAPHITE #0F1116, INK #EAE5DA, EMBER #E8B04B, EMBER_HOT #FF763A, SIGNAL #E24E3C.
Type: Inter (proportional) + egui monospace for captions and indices. 10 px corners on islands/windows, 6 px on widgets. Underline marks the active state.
Tab hierarchy: underline (`brand::tabs`) = a window's primary tabs, pill (`selectable_value`) = second level, combo = third.
Many tabs: `ui/habitat.rs` `grouped_tabs` adds a caption section row above the underline tabs (Habitat, Vehicles). Windows are opaque GRAPHITE; GLASS is for islands; chart wells are VOID.
Captures: scripted `--quit` runs open unfocused and hand focus back (`capture.rs`). On this 8 GB Mac run builds with `nice -n 15 … -j 3` and wrap app launches in `lockf -k <lock>` so only one window runs.
Older panels' inner content still uses `ui/mod.rs` ACCENT/TEXT/MUTED (aliases of brand colours).

## Profiles
`<data>/profiles/<id>/profile.json`; `local` is the legacy id and keeps old paths (sandboxes in profiles/local, research workspace at `<data>/research-workspace.json`).
Per profile: sandboxes, research workspace, guidance level. Shared: settings, key bindings, legacy `saves/`.
