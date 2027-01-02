# UX-03 Gamepad inspection

The city menu offers **Gamepad inspection**, off by default. When enabled, a connected controller using the browser's standard mapping moves the existing map mark with the directional pad; the primary button (A) inspects that marked cell, and the secondary button (B) clears the mark. A valid controller press chooses the Inspect tool rather than constructing anything. The same view-relative map movement and bounds as keyboard navigation apply in flat and 3D views.

The preference lives in the browser, not the city. No controller polling occurs when off. Menus, focused form controls, hidden documents and ongoing pointer or keyboard gestures suspend controller input. After enabling, returning from such a state or switching/reconnecting devices, the mapped buttons must be neutral before a fresh press can act. Held buttons do not repeat. A nonstandard device is ignored. This mode does not control menus, construction, simulation speed, or other game settings.

The browser smoke uses a controlled device at the real Gamepad API boundary, on the real packaged game. It verifies default no polling, opt-in movement, hold/reconnect/modal protection, inspection with prior road tool selected, rotated movement, focused text input protection, unchanged city save and reload/default preference. It does not certify physical hardware.
