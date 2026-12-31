# AGENTS.md

Guidance for AI coding agents working in this repository.

`README.md` says what this is and how to run it.

## Commands

```bash
cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test
cd web && npm ci
npm run build && npm run size && npm run check && npm test && npm run e2e
```

## Layout

| Path | Role |
|---|---|
| `crates/gridopsim-core/` | the whole game without a screen; its numbers are in `data/game.json` |
| `crates/gridopsim-wasm/` | JSON in and out over it, no game rules |
| `web/src/worker/` | the Web Worker with the game and its clock; `protocol.ts` mirrors the core's JSON types |
| `web/src/map/` | the map: `scene.ts` draws with three.js, `MapView.svelte` has input and labels |

`web/src/wasm/`, `web/bench-wasm/` and `web/dist/` are generated.

## Rules

- **The game is deterministic:** same seed and same commands, same game. No clock, no other source of random
  numbers than `rng.rs`, no iteration over hash maps in `gridopsim-core`.
- **No game rules in `web/`.** It asks the core, also for whether something could be built.
- **What belongs in gridoxide goes there,** not into a copy here.
- **A new dependency that is not one of our own projects is a decision:** say so before adding it.
- Keep `web/src/About.svelte` true: it tells players what the model leaves out.

Comments and docs describe how things are now; what changed goes into the commit message.

## Commits and pull requests

- Sign commits off (`git commit -s`), and add no attribution lines for tools.
- Descriptions are short, plain prose: the problem, the change, how it was checked. No headings or
  lists, lines of at most 72 characters.
- Commit, push and open pull requests only when asked to.
