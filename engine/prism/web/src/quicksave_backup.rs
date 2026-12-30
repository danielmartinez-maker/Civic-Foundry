//! Copy the persistent quicksave as it was written. No city is opened or re-saved.

use std::borrow::Cow;

use prism_game::save_files::is_packed;
use web_sys::HtmlSelectElement;

use crate::{page, save_files, slots::NOTE, storage};

pub fn download() {
    let Some(choice) = page::find::<HtmlSelectElement>("#quicksave-copy") else {
        return;
    };
    let (label, raw) = match storage::quicksave_for_backup(&choice.value()) {
        Ok(Some(copy)) => copy,
        Ok(None) => return page::write(NOTE, "No stored quicksave in the selected slot or slots."),
        Err(_) => return page::write(NOTE, "This browser did not allow reading its quicksave."),
    };
    // Unwrap only the storage transport. In particular, never inflate or parse
    // untrusted data, and never silently pick a different slot after a bad read.
    let (ext, bytes): (_, Cow<'_, [u8]>) = match raw.strip_prefix(storage::PREFIX) {
        None => (".json", Cow::Borrowed(raw.as_bytes())),
        Some(encoded) => {
            let compressed = page::window()
                .atob(encoded)
                .ok()
                .map(|binary| binary.chars().map(|ch| ch as u8).collect::<Vec<_>>());
            match compressed.filter(|bytes| is_packed(bytes)) {
                Some(bytes) => (".json.gz", Cow::Owned(bytes)),
                None => ("-raw-storage.txt", Cow::Borrowed(raw.as_bytes())),
            }
        }
    };
    let name = format!("civic-foundry-quicksave-{label}{ext}");
    let message = if save_files::hand_over(&name, &bytes).is_err() {
        "The quicksave backup could not be downloaded.".to_owned()
    } else if ext == "-raw-storage.txt" {
        format!(
            "Downloaded {name} as raw storage text. Its packed wrapper is damaged; keep the file for diagnosis."
        )
    } else {
        format!("Downloaded {name}. No city was opened or saved.")
    };
    page::write(NOTE, &message);
}
