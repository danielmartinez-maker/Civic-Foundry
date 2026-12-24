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
/** For tests, which ask for pictures themselves. */
const isStill = new URLSearchParams(location.search).has("still");

let city;
let speed = 0;
let due = 0;
let last = 0;
let frames = [];
const keys = new Set();

function size() {
  const density = Math.min(devicePixelRatio || 1, DENSEST);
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
  const right = between(["a", "arrowleft"], ["d", "arrowright"]);
  const ahead = between(["s", "arrowdown"], ["w", "arrowup"]);
  const turn = between(["e"], ["q"]);
  const tilt = between(["f"], ["r"]);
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
    `${standing.toLocaleString()} things, ${driving.toLocaleString()} vehicles. ${clock}. ${city.card()}`;
}

function frame(now) {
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
    return packed ?? localStorage.getItem("civic-foundry-save-v7");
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
  try {
    if (what === "starter") city.open_starter();
    else if (what === "valley") city.open_valley();
    else {
      const save = what === "kept" ? await kept() : await what.text();
      if (!save) {
        say(
          "There is no saved city in this browser. Save one in the game first.",
        );
        return;
      }
      city.open_save(save);
    }
    say(HELP);
  } catch (error) {
    say(error.message);
  }
}

function listen() {
  let from = null;
  canvas.addEventListener("contextmenu", (event) => event.preventDefault());
  canvas.addEventListener("pointerdown", (event) => {
    canvas.focus({ preventScroll: true });
    canvas.setPointerCapture(event.pointerId);
    from = place(event);
  });
  canvas.addEventListener("pointermove", (event) => {
    if (!from || !event.buttons) return;
    const to = place(event);
    if (event.buttons & 1 && !event.shiftKey) city.drag(...from, ...to);
    else city.turn((from[0] - to[0]) * 2.4, (from[1] - to[1]) * 1.6);
    from = to;
  });
  for (const name of ["pointerup", "pointercancel"])
    canvas.addEventListener(name, () => {
      from = null;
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
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.target.tagName === "INPUT") return;
    keys.add(event.key.toLowerCase());
  });
  addEventListener("keyup", (event) => keys.delete(event.key.toLowerCase()));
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
