# MOD-06 Keyboard shortcuts in Spanish

Open **Show all keys** from the city menu or press `?` (or the currently bound shortcut). Choose Español in the keyboard language selector to read the keyboard dialog in Spanish. The list and editor show translated descriptions and key names, including movement, panels, tools, occupied-key errors, reset and save status. English remains the default.

The selection is a browser presentation preference stored separately from both tutorial language and keyboard bindings. Selecting another language does not edit the city, assign a shortcut, modify the current action ID, change the physical chord, or clear an unsubmitted editor choice. Invalid or missing language preferences resolve to English.

The existing `prism_game::keys` and `Bindings` remain authoritative for dispatch and validation; the web presentation catalog alone translates labels. Physical key names and option IDs are unchanged. The rest of the UI is outside the scope of this slice.

Verification: `python tests/smoke/rust_keys_language_smoke.py` runs the actual portable browser game at 1600×1000 and 1024×650, checking English default, Spanish selection, conflict refusal, action/shortcut values, actual keyboard dispatch, exact city save, reload, reset and unknown-language fallback. The catalog also checks that every existing list and action label has an explicit translation.
