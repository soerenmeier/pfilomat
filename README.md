# Pfilomat

Pfilomat is a darts scoring system. The scores are typed on a Surface Go 2
at the board (1280 x 1868 upright or 1920 x 1228 turned, below gliss'
bar), every input is stored on a server so the players can look at how they played on a website.

- `app/` the app at the board: plain HTML, CSS and JS, served under
  `/app/`. It needs a device key, works offline and sends each match to the
  server when it can (see the top of `app/app.js`).
- `device/` the same app native with gpui, for the Surface under Iron OS
  (see `device/README.md`).
- `server/` axum with sqlite like achtomat: users with logins, devices with
  keys, guests the device makes, and every match as what was typed (darts,
  undos, next leg, end, each with its time). Serves the api under `/api`,
  the webui and the app.
- `core/` the darts rules: replays the inputs of a match into legs and
  visits, sums up stats and finds checkouts. The server makes everything it
  shows from the inputs, nothing derived is stored.
- `webui/` Svelte 5 + chuchi: login, the stats of every player, the
  matches, and admin (users, devices).

## How the device talks to the server

An admin adds a device in the webui (Admin → Devices) and gets a 6 digit
setup code, valid for an hour and only once ("New code" makes another and
ends the device's old key). The app asks for it on the first start and trades
it for its key (`POST /api/device/pair {code}`, wrong codes are limited per
ip, and 50 wrong ones from all ips within 15 minutes end every open code,
make a new one then); only hashes of codes and keys are stored. The app keeps the
key and sends it as the `device-key` header. With it a device can read the
players (`GET /api/device/players`), add guests (`POST /api/device/guests`)
and write or delete its own matches (`PUT` / `DELETE
/api/device/matches/{id}`, the whole match each time).
`GET /api/device/matches/open` returns the newest match of the device that
didn't end, so the app can go on with it after a restart. A match can only
be deleted until a leg was won; after that an admin can
archive it on the website (`POST /api/admin/matches/{id}/archive`): it stays
but is left out of the stats and lists. Guests have no login, only a name.

## API tokens

Other programs, like the office display, read Pfilomat with an API token.
An admin makes one under Admin → Devices → API tokens and sees it once; only
its hash is stored. A token only reads, its kind says what: "Winner of the
week" only `/api/stats/week`, "All stats" also what a logged in user reads
(players, matches, without the archived ones). A token switched off reads
nothing.

```sh
curl -H "Authorization: Bearer <token>" https://pfil.omat.li/api/stats/week
```

`{"week":{"name":"Sandro","wins":4,"matches":7,"average":52.3}}`, or
`{"week":null}` without a won match this week: the ended, not archived
matches the server received since Monday 00:00 in Zurich, the player who
won the most of them (a match goes to the most legs, nobody on a tie), a tie
broken by the better 3 dart average over the week. Guests count too, shown
with their name.

Every change to a token (made, kind, on or off, removed) is logged with
the admin and the ip, and never deleted. The webui doesn't show the log,
an admin reads it with `GET /api/admin/tokens/log`.

## Running

The server listens on `127.0.0.1:8080` by default and belongs behind a
proxy on the same host that sets `X-Real-IP` (nginx: `proxy_set_header
X-Real-IP $remote_addr;`), the limits of wrong passwords and codes count
that ip. Without a proxy give it `--listen 0.0.0.0:8080`; then every
client counts with its own ip.

With genco it is a Rust app with the root `current`: genco's nginx sets
`X-Real-IP` and the app gets its port in `PORT`, so the start command is

```sh
./pfilomat --listen 127.0.0.1:$PORT --db data/app.db --dist-dir webui/dist --app-dir app
```

with `data` as a shared folder in `genco.toml` (like achtomat's), the
binary, `webui/dist` and `app/` in the release. Live on gs3 as
https://pfil.omat.li: a push to `master` deploys it
(`.github/workflows/deploy.yaml`, the repo secret `GENCO_TOKEN`).

## Development

```sh
cd webui
npm ci
npm run dev

# in another shell
cd server
cargo run
```

In debug builds the server keeps its data in `../data/app.db`, enables
cors and serves `../webui/dist` and `../app`. The vite dev server proxies
`/api` to `http://127.0.0.1:8080`, where the server listens by default.

## Users

The first admin is added on the command line (the password from stdin),
admins add the others in the webui:

```sh
pfilomat add-user --username soeren --name Sören --admin
```

Formatting: `cargo fmt`, `npm run format`, checks: `cargo clippy`,
`cargo test`, `npm run check`, `npm run lint`.
