//! Plays cities and holds the game to what it did before.
//!
//! `futures.txt` has a mark for everything that a city saves and shows while it is played.
//! A change that should not alter the game must leave them alone. After one that should,
//! run the tests with `PRISM_RECORD=1`, and say in the pull request what changed and why.
//! `PRISM_TEXTS=<folder>` writes the texts behind the marks, to compare two versions.

mod futures;
mod player;
mod properties;
mod readings;
mod saves;
