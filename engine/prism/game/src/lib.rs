//! What players see of a city. It only reads the city.

// A player or a save must not stop the game.
#![deny(clippy::unwrap_used)]

pub mod alerts;
pub mod inspect;
pub mod keys;
pub mod news;
pub mod numbers;
pub mod overlays;
pub mod pace;
pub mod panels;
pub mod planning;
pub mod preview;
pub mod reading;
pub mod save_files;
pub mod scene;
pub mod search;
pub mod settings;
pub mod slots;
pub mod sound;
mod street_directory;
pub mod streets;
pub mod tools;
pub mod undo;
