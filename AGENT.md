# Agent Instructions

Instructions for anyone (human or coding agent) changing this repository.
What Pfilomat is and how to run it is in `README.md`, the native app in
`device/README.md`.

- Keep it simple. Prefer straightforward code that follows nearby patterns
  over abstractions, extra options or validation for theoretical cases.
  Build the smallest version that solves the actual need.
- The rules live in `core/` only. A match is stored as what was typed:
  settings (with the game kind), players and every input with its time.
  Legs, visits, busts and stats are made from the inputs when they are
  read (`replay`, `Stats::of`, `checkout`), nothing derived is stored, so
  the analytics can change and still see every dart. The native app uses
  `core` directly; `app/app.js` has its own copy of the x01 rules and must
  agree with `core` (it is the HTML reference app, keep it in sync).
- New game kinds (Cricket) get their own `GameKind` and replay in `core`;
  payloads without a kind stay x01.
- The server (`server/`, axum + rusqlite like the operator's achtomat):
  one module per area (`users`, `devices`, `matches`) with its `SCHEMA`,
  its functions on the connection and its `routes()`. A new column on an
  existing table goes through `db::add_columns` with a default, existing
  databases must keep working.
- Who may do what is in a handler's signature: no extractor (pairing,
  login), `DeviceAuth` (the `device-key` header: read players and add
  guests, write and delete only the device's own matches), `Authed` (a
  logged in user), `Admin`, `Reader` (user or device), `StatsReader` (a
  user or an API token of the kind "All stats": the read endpoints),
  `WeekReader` (a user or any API token: `/api/stats/week`). Changes to
  API tokens go into the never deleted `api_token_log`. Archived matches
  never reach non-admins.
- Secrets at rest are hashes (`db::sha256_hex` for session tokens, device
  keys and setup codes, bcrypt for passwords). Limits of wrong passwords
  and codes are in `limit.rs`; the server trusts `X-Real-IP` only from a
  loopback peer (it runs behind genco's nginx).
- The webui (`webui/`, Svelte 5 + chuchi router like achtomat): pages in
  `pages/`, requests in `api/` (one file per area, shared helpers in
  `api/lib.ts`), shared logic and formatting in `lib/` (`format.ts`),
  components keep markup and wiring;
  state, requests and data transformation belong in a `.ts` module of
  their area. Every view state that matters has a url.
- The device apps: `app/` is plain HTML, CSS and JS served under `/app/`,
  `device/` the native gpui 0.3 app (the operator's fork with Wayland
  touch, patched in the workspace `Cargo.toml`). Both have two designs,
  upright 1280 x 1868 and turned 1920 x 1228 (the Surface below gliss'
  bar), picked by the shape of the window; the keypad layout is the
  operator's and stays as it is (Double or Triple first, then the number). The native app keeps unsent
  inputs in memory only and resumes the open match from the server (the
  office has wifi, operator's decision).
- Look (board app): pop art of the Pfilomat can, cream paper, black
  outlines with hard shadows, halftone green, can yellow and orange. Red
  for errors, busts and deleting, and as the accent of small caps labels
  (eyebrows, "starts", "Next up", fact and table headers) and the place
  sticker; never for keys, buttons or states (Double and Triple stay
  yellow and orange). Numbers in Luckiest Guy, shouting words (headlines,
  bursts) in Bangers, text in Archivo. The webui has the same look,
  calmer for reading: outlined cards with hard shadows, comic headlines
  and numbers, halftone only on highlights. English texts everywhere,
  also in the server's error messages.
- Rust is formatted with `cargo fmt` (hard tabs, max width 80) and has to
  pass `cargo clippy --all-targets` without warnings and `cargo test`.
  Svelte and TypeScript use prettier (`npm run format`, tabs, single
  quotes), `npm run check` and `npm run lint`. GitHub runs all of them on
  every pull request (`.github/workflows/check.yaml`).
- Tests are small and offline: unit tests next to the code
  (`#[cfg(test)] mod tests`), database tests on `Db::open(":memory:")`
  with the schemas they need.
- Comments say why, briefly; doc comments on what isn't obvious.
- Commits: a short imperative subject in plain words, then a body that
  says what changed and why.
- `master` only changes through pull requests with a review; a
  push to `master` deploys the server and webui on gs3 (pfil.omat.li).
  The device app is released as an Iron OS package by hand.
