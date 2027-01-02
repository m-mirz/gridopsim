# gridopsim

A browser game: you operate an island power grid that starts with one gas plant and a few consumers. Gas
is delivered once a year, less each time. It is made for people who know power systems, and every tick is an
AC power flow by [gridoxide](https://github.com/m-mirz/gridoxide).

So far you can draw 110 kV lines, connect towns and factories whose demand follows the day and the
season and grows from year to year, and watch the gas run out.
Overloaded lines heat up and trip, and the clock slows down while there is time to act. "About the model" in the game lists what is calculated and what is not.

## Play

- **Build a line:** drag from one substation to another. Letting go over land adds a bend; a click on a
  substation ends the line. Backspace takes back a bend, Escape or a right click gives the line up.
- **Tools:** 1 selects, 2 draws lines by clicking, 3 places substations.
- **Money:** lines and substations cost money and take time. Consumers pay a grid fee for what they get.
- **Map:** drag to move, wheel or + and - to zoom, F for the whole island.
- **Clock:** Space pauses. The game starts paused, and stands still in a hidden tab. An overload brings it
  down to normal speed, and to 15 s a second instead of 12 min. When a line trips, it stops.
- **Island:** `?island=7` in the address chooses one. The same number is the same island.

## Develop

Needs Rust with the `wasm32-unknown-unknown` target, and Node 24.

```bash
cargo test                    # the whole game, without a screen
cd web
npm ci
npm run dev                   # builds the WebAssembly, and serves the game
npm run build                 # into web/dist
npm test                      # unit tests
npx playwright install chromium firefox
npm run e2e                   # the built game, in browsers
npm run bench                 # the time of a power flow in WebAssembly
```

A push to `main` deploys the game to GitHub Pages.

## Licences

gridopsim is licensed under the Apache License 2.0. The page carries libraries under their own licences,
listed in `third-party-licenses.txt`, which the build writes and the page links to. Among them is
LGPL-2.1-or-later code, gridoxide's solver `klu_native`: the file says where its source is and how to
rebuild with a modified version.
