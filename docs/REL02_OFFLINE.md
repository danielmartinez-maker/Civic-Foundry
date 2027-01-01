# Play without a network, and reports of errors

**Offline.** The game needs no network. The Windows app has all its files, opens no other addresses and refuses windows and links that would. In a browser, the page loads its own files once. After that it asks for nothing: ticks run on a thread of the page, and saves, slots and settings stay in the browser.

**Nothing is sent.** There is no telemetry, and the game sends no reports of errors by itself.

**Reports by choice.** When a city stops after an error, players read so, and "Download a recording" in the menu of saves still works. The file is the recording: the city as it began and each thing that the player did. Whoever gets it can [play it again](KRN06_RECORDINGS.md) and sees where it stops. Players send it themselves, to whom they want. They can look into it before, as it is JSON, maybe packed.

**How it is tested.** `check_offline` in `tests/smoke/rust_play_smoke.py` opens the game, cuts the network, plays, opens panels, saves, loads and downloads a city, and fails if the page asked for anything, or before that for anything that is not its own. `npm run test:desktop:smoke` opens the packaged app, which has no server.

**Not there yet.** A browser page that opens again without a network, and a place that collects reports.
