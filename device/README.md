# pfilomat-device

The Pfilomat app at the board, native with [gpui](https://crates.io/crates/gpui)
0.3 (the fork with Wayland touch, see `[patch.crates-io]` in the workspace
`Cargo.toml`). It is `app/` (the web version, the reference for the design and
the behaviour) rebuilt for the Surface Go 2 under Iron OS: one fullscreen
window with the design of the Surface below gliss' bar, 1280 x 1868 upright
or 1920 x 1228 turned, picked by the window's shape and scaled to it. What
gpui can't draw (outlined comic lettering, turned stickers, the bursts, the
halftone dots) are svgs with the app's fonts, see `src/comic.rs`.

A match is kept as its settings, the players and every input with its time;
everything shown is replayed with `pfilomat-core` like the server does. After
every change the whole match is sent to the server (`PUT
/api/device/matches/{id}`), failed sends are tried again every few seconds
while the app runs. Nothing is kept on the device but its key: at the start
the app loads the match that didn't end from the server (`GET
/api/device/matches/open`) and offers it on the home screen ("Leg n running …
Continue"), so a restart of the app or the Surface doesn't lose the game; going
on appends to the same match.

## Environment

- `PFILOMAT_SERVER`: the server, default `https://pfil.omat.li`
- `PFILOMAT_DEVICE_KEY`: the key of this device, skips the connect screen
  (a key comes from `POST /api/device/pair {"code": "123456"}` with a code
  from Admin → Devices in the webui). A key got with the setup code wins
  over it, so a device paired anew keeps its new key; delete `device.json`
  to use this one again.
- `PFILOMAT_DATA`: where the key got with the setup code is kept
  (`device.json`), default `$XDG_DATA_HOME/pfilomat` or
  `~/.local/share/pfilomat`

The connect screen asks for the 6 digit setup code an admin makes in the
webui, typed on its own number pad or a keyboard. Guest names are typed on
the Surface's on-screen keyboard (gliss, it comes up while the guest field
takes text input, `src/input.rs`) or a hardware keyboard; Ctrl+V pastes.

## Develop

```sh
PFILOMAT_DEVICE_KEY=... cargo run -p pfilomat-device
```

needs a Wayland compositor; a debug build opens a 1280 x 1868 window, the
design is fitted into whatever size it gets. `cargo test -p pfilomat-device`
tests the match logic and the comic lettering.

## Package

`package.toml` / `package.rhai` like the gliss packages: `build.sh <buildroot
host dir> <channel>` builds with rustup's stable cargo against the image's
sysroot (gpui needs a newer rust than buildroot's), `publisher upload` in this
folder publishes it.
