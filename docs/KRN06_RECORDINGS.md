# Recordings

A recording is a file with which somebody else can play the same session again, to look for an error. KRN-06, claim 86054.

**Download.** In the menu, under "Saved cities", "Download a recording" makes a file such as `civic-foundry-recording-tick-780.json.gz`. It has the city from before the first edit, all edits since with their ticks, and a mark of the city at the end. It starts when a city is opened or begun, and starts anew after 10,000 edits. Without an edit there is nothing to record. What was undone is not in it.

**Play it again.** Unpack the file, then:

```sh
cd engine/prism
cargo run -p prism-game --example replay_audit -- --recording FILE
cargo run -p prism-game --example replay_audit -- --recording FILE --against OTHER
```

It prints whether the city ends as it did for the player. With a second recording, it also says after which tick the two cities differ for the first time. That compares all that they save after each tick, so it is slow. The exit status is 0 if all is equal, 2 if not, and 1 if the file cannot be played.

**What it needs.** The same version of the game. Another version may build another city from the same edits, and that is also a use for it: a recording from before a change says at which tick the change begins to matter.

**What it refuses.** A file that is no recording or is from a newer version, edits that are not in order, more than 100,000 ticks, and an edit that is refused now but was not then. For a tick that fails, it names the system that failed.

**Measured.** A session of 780 ticks and seven edits in Chromium ends in the same city when it is played again without a browser. `replayed_session_matches_played_session_byte_for_byte` does the same with a player that does everything at random.

**Not there yet.** Opening a recording in the game.
