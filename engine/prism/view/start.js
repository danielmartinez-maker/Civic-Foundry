// The page of the 3D view: keys, the mouse and buttons.
import load, { CityView } from "./prism_view.js";

const find = (id) => document.getElementById(id);
const canvas = find("city");
const say = (text) => {
  find("say").textContent = text;
};
const HELP =
  "Drag to move, right-drag to turn and tilt, scroll to zoom. Keys: W A S D, Q and E, R and F.";
const NO_CARD =
  "This page needs WebGPU, which this browser or graphics card does not offer. The game itself runs without it. To see the city in 3D, use the current Chrome or Edge.";
const TICKS_PER_MS = 0.01;
const LONGEST_FRAME_MS = 250;
/** Pictures larger than this gain little and cost a lot. */
const DENSEST = 1.5;
/** More than this, to either side, graphics cards refuse. */
const LARGEST = 8192;
const LOST =
  "The graphics card stopped, as it does when its driver is updated. Load this page again.";
/** What a slider does with keys itself. */
const SLIDER_KEYS = /^(Arrow|Page|Home|End)/;
/** For tests, which ask for pictures themselves. */
const isStill = new URLSearchParams(location.search).has("still");

let city;
/** Chrome gives no name, but who made the card and its family. */
let card = "";
let speed = 0;
let due = 0;
let last = 0;
let frames = [];
let opened = 0;
const keys = new Set();

function size() {
  const density = Math.min(
    devicePixelRatio || 1,
    DENSEST,
    LARGEST / Math.max(innerWidth, innerHeight),
  );
  return [innerWidth, innerHeight].map((it) =>
    Math.max(1, Math.round(it * density)),
  );
}

function fit() {
  const [width, height] = size();
  if (canvas.width === width && canvas.height === height) return;
  canvas.width = width;
  canvas.height = height;
  city.resize(width, height);
}

/** Of the mouse, from -1 on the left and at the bottom to 1. */
function place(event) {
  return [
    (event.clientX / innerWidth) * 2 - 1,
    1 - (event.clientY / innerHeight) * 2,
  ];
}

function setSpeed(value) {
  speed = value;
  due = 0;
  for (const button of document.querySelectorAll("[data-speed]"))
    button.setAttribute(
      "aria-pressed",
      String(Number(button.dataset.speed) === value),
    );
}

function glide(ms) {
  const by = Math.min(ms, 60) / 1000;
  const held = (...names) => names.some((it) => keys.has(it));
  const between = (less, more) => Number(held(...more)) - Number(held(...less));
  const right = between(["KeyA", "ArrowLeft"], ["KeyD", "ArrowRight"]);
  const ahead = between(["KeyS", "ArrowDown"], ["KeyW", "ArrowUp"]);
  const turn = between(["KeyE"], ["KeyQ"]);
  const tilt = between(["KeyF"], ["KeyR"]);
  if (right || ahead) city.go(right * by * 0.9, ahead * by * 0.9);
  if (turn || tilt) city.turn(turn * by * 1.4, tilt * by);
}

function count(ms) {
  frames.push(ms);
  if (frames.length < 30) return;
  const mean = frames.reduce((sum, it) => sum + it, 0) / frames.length;
  frames = [];
  const [standing, driving, , thousands] = city.numbers();
  const hour = city.hour();
  const clock = `${Math.floor(hour)}:${String(Math.floor((hour % 1) * 60)).padStart(2, "0")}`;
  find("numbers").textContent =
    `${Math.round(1000 / mean)} pictures per second, ${(thousands / 1000).toFixed(1)} million triangles. ` +
    `${standing.toLocaleString()} things, ${driving.toLocaleString()} vehicles. ${clock}. Graphics: ${card || "unknown"}.`;
}

function frame(now) {
  if (city.is_lost()) {
    say(LOST);
    find("tools").hidden = true;
    return;
  }
  requestAnimationFrame(frame);
  const passed = Math.min(now - last, LONGEST_FRAME_MS);
  last = now;
  fit();
  glide(passed);
  due += passed * TICKS_PER_MS * speed;
  const ticks = Math.floor(due);
  if (ticks > 0) {
    due -= ticks;
    try {
      city.run(ticks);
    } catch (error) {
      setSpeed(0);
      say(error.message);
    }
  }
  city.draw(now / 1000);
  count(passed);
}

async function kept() {
  const packed = localStorage.getItem("civic-foundry-save-compressed");
  const mark = "civic-gzip:";
  if (!packed?.startsWith(mark))
    return (
      packed ??
      localStorage.getItem("civic-foundry-save-v7") ??
      localStorage.getItem("civic-foundry-save-v6")
    );
  const bytes = Uint8Array.from(atob(packed.slice(mark.length)), (it) =>
    it.charCodeAt(0),
  );
  const stream = new Blob([bytes])
    .stream()
    .pipeThrough(new DecompressionStream("gzip"));
  return new Response(stream).text();
}

async function open(what) {
  setSpeed(0);
  opened += 1;
  const own = opened;
  try {
    if (what === "starter") city.open_starter();
    else if (what === "valley") city.open_valley();
    else {
      const save = what === "kept" ? await kept() : await what.text();
      // The player chose another city while this one was read.
      if (own !== opened) return;
      if (!save) {
        say(
          "There is no saved city in this browser. Save one in the game first.",
        );
        return;
      }
      setSpeed(0);
      city.open_save(save);
    }
    say(HELP);
  } catch (error) {
    say(error.message);
  }
}

function listen() {
  let from = null;
  let pointer = null;
  canvas.addEventListener("contextmenu", (event) => event.preventDefault());
  canvas.addEventListener("pointerdown", (event) => {
    // One finger or button leads. Others would pull the city elsewhere.
    if (from) return;
    pointer = event.pointerId;
    canvas.focus({ preventScroll: true });
    canvas.setPointerCapture(event.pointerId);
    from = place(event);
  });
  canvas.addEventListener("pointermove", (event) => {
    if (!from || event.pointerId !== pointer || !event.buttons) return;
    const to = place(event);
    if (event.buttons & 1 && !event.shiftKey) city.drag(...from, ...to);
    else city.turn((from[0] - to[0]) * 2.4, (from[1] - to[1]) * 1.6);
    from = to;
  });
  for (const name of ["pointerup", "pointercancel"])
    canvas.addEventListener(name, (event) => {
      if (event.pointerId === pointer) from = null;
    });
  canvas.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      const steps = Math.max(-3, Math.min(3, event.deltaY / 100));
      city.zoom(Math.exp(steps * 0.16), ...place(event));
    },
    { passive: false },
  );
  addEventListener("keydown", (event) => {
    // Browsers do not always tell when a key is let go together with one of these.
    if (event.ctrlKey || event.metaKey || event.altKey) return keys.clear();
    if (event.target.type === "range" && SLIDER_KEYS.test(event.code)) return;
    keys.add(event.code);
  });
  addEventListener("keyup", (event) => keys.delete(event.code));
  addEventListener("blur", () => keys.clear());

  for (const button of document.querySelectorAll("[data-open]"))
    button.addEventListener("click", () => open(button.dataset.open));
  for (const button of document.querySelectorAll("[data-speed]"))
    button.addEventListener("click", () =>
      setSpeed(Number(button.dataset.speed)),
    );
  find("home").addEventListener("click", () => city.home());
  find("file").addEventListener("change", (event) => {
    const [file] = event.target.files;
    if (file) open(file);
    event.target.value = "";
  });
  const setHour = () => {
    const isOwn = find("own-hour").checked;
    find("hour").disabled = !isOwn;
    city.set_hour(isOwn ? Number(find("hour").value) : undefined);
  };
  find("own-hour").addEventListener("change", setHour);
  find("hour").addEventListener("input", setHour);
}

try {
  if (!navigator.gpu) throw new Error(NO_CARD);
  await load({
    module_or_path: new URL("./prism_view_bg.wasm", import.meta.url),
  });
  const adapter = await navigator.gpu.requestAdapter({
    powerPreference: "high-performance",
  });
  const { vendor, architecture, description } = adapter?.info ?? {};
  card = description || [vendor, architecture].filter(Boolean).join(" ");
  [canvas.width, canvas.height] = size();
  try {
    city = await CityView.start(canvas);
  } catch (error) {
    console.warn(error);
    throw new Error(NO_CARD, { cause: error });
  }
  listen();
  find("tools").hidden = false;
  say(HELP);
  window.__cityView = city;
  last = performance.now();
  if (!isStill) requestAnimationFrame(frame);
} catch (error) {
  say(error.message);
}
