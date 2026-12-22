import {
  installClimateScenarioPreview,
  installStormSurfacePreview,
} from "./ui/Hud.ts";
import type { EconomySnapshot } from "./simulation/economy/EconomySystem.ts";
import { GameApp } from "./app/GameApp.ts";
import { LandHousingUiController } from "./ui/LandHousingUiController.ts";
import { UrbanFabricUiController } from "./ui/UrbanFabricUiController.ts";

const root = document.getElementById("app");
if (!root) throw new Error("Missing #app root");
async function loadOperatingGrade() {
  const payload = document.getElementById("prism-wasm");
  if (!payload?.textContent) return undefined;
  const binary = atob(payload.textContent);
  payload.remove();
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  const { pow, hypot, cos, sin, log1p, exp, atan2 } = Math;
  const { instance } = await WebAssembly.instantiate(bytes, {
    Math: { pow, hypot, cos, sin, log1p, exp, atan2 },
  });
  const grade = instance.exports.prism_operating_grade;
  if (typeof grade !== "function")
    throw new Error("Missing Prism credit query");
  return (s: EconomySnapshot): number =>
    Number(
      grade(
        s.facilityOperatingCost,
        s.unpaidOperatingCost,
        s.netRecurringBalance,
        s.cashBalance,
        s.paidOperatingCost,
        s.taxRevenue,
        s.transitFareRevenue,
      ),
    );
}

const app = new GameApp(root, await loadOperatingGrade());
installClimateScenarioPreview(root, () => app.core);
installStormSurfacePreview(
  root,
  () => app.core,
  () => app.selectedMapCell(),
);
const urbanFabricUi = new UrbanFabricUiController(app, root);
const landHousingUi = new LandHousingUiController(app, root);
Object.assign(window, {
  __civicApp: app,
  __urbanFabricUi: urbanFabricUi,
  __landHousingUi: landHousingUi,
});

// Keep the game controls and their event bindings intact when arranging the workspace.
function installWorkspace(root: HTMLElement, app: GameApp): void {
  function element(selector: string): HTMLElement {
    const found = root.querySelector<HTMLElement>(selector);
    if (!found) throw new Error("Missing workspace element " + selector);
    return found;
  }

  function button(label: string, action: () => void): HTMLButtonElement {
    const control = document.createElement("button");
    control.type = "button";
    control.textContent = label;
    control.addEventListener("click", action);
    return control;
  }

  const drawer = element("[data-drawer]");
  const close = button("Close", () => {
    const opener = root.querySelector<HTMLElement>("[data-dock-tab].active");
    app.openDock(null);
    opener?.focus();
  });
  close.className = "panel-close";
  close.setAttribute("aria-label", "Close panel");
  drawer.prepend(close);

  function disclosure(title: HTMLElement, content: HTMLElement) {
    const toggle = button("", () => expand(content.hidden));
    toggle.className = "disclosure";
    toggle.append(...Array.from(title.childNodes));
    title.append(toggle);
    toggle.setAttribute("aria-controls", content.id);
    function expand(open: boolean): void {
      toggle.setAttribute("aria-expanded", String(open));
      content.hidden = !open;
    }
    expand(true);
    return expand;
  }

  const showInspector = disclosure(
    element(".permit h2"),
    element("#inspector-content"),
  );
  const layers = element(".layers");
  const options = document.createElement("div");
  options.id = "layer-options";
  options.append(
    ...Array.from(
      layers.querySelectorAll(":scope > .layer-row, :scope > [data-dock-host]"),
    ),
  );
  layers.querySelector("h2")?.after(options);
  disclosure(element(".layers h2"), options);

  const selects = Array.from(options.querySelectorAll("select"));
  const activeLayer = () => selects.find((select) => select.value !== "none");
  const clear = button("", () => {
    const active = activeLayer();
    if (!active) return;
    active.value = "none";
    active.dispatchEvent(new Event("change", { bubbles: true }));
    element(".layers .disclosure").focus();
  });
  clear.className = "clear-layer";
  layers.append(clear);
  function updateLayer(): void {
    const active = activeLayer();
    clear.hidden = !active;
    clear.textContent =
      "Clear layer: " + (active?.selectedOptions[0]?.textContent ?? "");
  }
  // Some overlay controllers clear competing selects with non-bubbling events.
  for (const select of selects) select.addEventListener("change", updateLayer);
  updateLayer();

  const dock = element(".build-dock");
  const bar = element(".build-bar");
  const groups = Array.from(bar.querySelectorAll<HTMLElement>(".tool-group"));
  const filters = document.createElement("div");
  filters.className = "tool-filters";
  filters.setAttribute("role", "group");
  filters.setAttribute("aria-label", "Show construction tools");
  const all = button("All tools", () => filter(""));
  filters.append(all);
  for (const group of groups) {
    const name = group.dataset.group ?? "";
    if (name === "inspect" || name === "demolish") continue;
    const label = group.querySelector(".tool-group-label")?.textContent ?? name;
    const choice = button(label, () => filter(name));
    choice.dataset.filter = name;
    filters.append(choice);
  }
  function filter(name: string): void {
    for (const group of groups) {
      group.hidden =
        !!name &&
        group.dataset.group !== name &&
        group.dataset.group !== "inspect";
    }
    for (const choice of Array.from(filters.querySelectorAll("button"))) {
      choice.setAttribute(
        "aria-pressed",
        String((choice.dataset.filter ?? "") === name),
      );
    }
    bar.classList.toggle("filtered", !!name);
    // Browsing a category must disarm a tool that the category hides.
    if (bar.querySelector(".tool-group[hidden] .active")) {
      root.querySelector<HTMLButtonElement>('[data-tool="inspect"]')?.click();
    }
  }
  bar.before(filters);
  filter("");
  for (const tool of Array.from(
    bar.querySelectorAll<HTMLButtonElement>("[data-tool]"),
  )) {
    const label = document.createElement("span");
    label.className = "tool-label";
    label.textContent =
      tool.getAttribute("aria-label")?.replace(/ \(.+\)$/, "") ?? "";
    tool.append(label);
  }
  // Keyboard shortcuts can select a tool outside the visible category.
  new MutationObserver(() => {
    const group = dock.dataset.activeGroup ?? "";
    if (bar.querySelector(".tool-group[hidden] .active")) {
      filter(group === "inspect" || group === "demolish" ? "" : group);
    }
    if (group === "inspect") showInspector(true);
  }).observe(dock, {
    attributes: true,
    attributeFilter: ["data-active-group"],
  });
  const menu = document.createElement("dialog");
  menu.id = "city-menu";
  menu.setAttribute("aria-labelledby", "menu-title");
  menu.innerHTML = `
    <p class="guide-label">City planning simulator</p>
    <h2 id="menu-title">Civic Foundry</h2>
    <p data-intro></p>
    <div class="menu-actions"></div>
    <small></small>`;
  root.append(menu);
  menu.addEventListener("keydown", (event) => event.stopPropagation());
  const guide = document.createElement("section");
  guide.className = "city-guide";
  guide.hidden = true;
  guide.setAttribute("aria-label", "First city tutorial");
  guide.innerHTML = `
    <div aria-live="polite" aria-atomic="true">
      <div class="guide-label"></div><h2></h2><p></p>
    </div>
    <div class="guide-actions"></div>`;
  element(".stage").append(guide);
  // Keep the map and the active drawer usable alongside the lesson.
  const coach = guide.cloneNode(true) as HTMLElement;
  coach.classList.add("panel-guide");
  coach.setAttribute("aria-label", "City guide");
  element(".stage").append(coach);
  const lessons = [
    [
      "inspect",
      "Explore a block",
      "Right-drag to pan and scroll to zoom. Click land beside a road and read the Inspector. Look for a dry, empty site.",
      "Select Inspect",
    ],
    [
      "zone-residential",
      "Make room for homes",
      "Choose Residential zone and drag over a few empty cells beside a road. Leave space for utilities. Zoning sets aside land. Homes grow over time.",
      "Select Residential zone",
    ],
    [
      "power",
      "Supply electricity",
      "Choose Power plant and click an empty site beside a connected road. Construction costs money. Watch Treasury as you build.",
      "Select Power plant",
    ],
    [
      "water",
      "Supply water",
      "Place Water works on another empty roadside site. If placement fails, check the message and try a different block.",
      "Select Water works",
    ],
    [
      "play",
      "Let the city grow",
      "Start time at 1×. Watch Citizens and Treasury. If homes stay empty, inspect the site for access and utility problems. Space toggles pause with the map focused.",
      "Play at 1×",
    ],
    [
      "finish",
      "Plan your next block",
      "Use Zones to add shops and jobs near roads. R, C and I show demand for homes, commerce and industry. Save before leaving. Saving replaces the previous city on this device.",
      "Select Inspect",
    ],
  ] as const;
  let step = 0;
  const map = element("#world");
  function endGuide() {
    guide.hidden = true;
    map.focus();
  }
  function showStep(index: number) {
    const lesson = lessons[index];
    if (!lesson) return;
    step = index;
    guide.hidden = false;
    element(".city-guide .guide-label").textContent =
      `First city · ${step + 1} of ${lessons.length}`;
    element(".city-guide h2").textContent = lesson[1];
    element(".city-guide p").textContent = lesson[2];
    action.textContent = lesson[3];
    back.disabled = step === 0;
    next.textContent = step === lessons.length - 1 ? "Finish" : "Next";
  }
  const action = button("", () => {
    const target = lessons[step]?.[0];
    if (target === "play") {
      element('[data-tool="inspect"]').click();
      element('[data-speed="1"]').click();
    } else {
      const tool = target === "finish" ? "inspect" : target;
      const tile = element(`[data-tool="${tool}"]`);
      const group = tile.dataset.group;
      if (group && group !== "inspect")
        element(`[data-filter="${group}"]`).click();
      tile.click();
    }
    map.focus();
  });
  const back = button("Back", () => showStep(step - 1));
  const next = button("Next", () =>
    step === lessons.length - 1 ? endGuide() : showStep(step + 1),
  );
  element(".guide-actions").append(
    action,
    back,
    next,
    button("End tutorial", endGuide),
  );
  app.onPlayerAction = (result) => {
    if (result === "city-changed" || result === "inspect") coach.hidden = true;
    if (guide.hidden) return;
    if (result === "city-changed") guide.hidden = true;
    else if (result === lessons[step]?.[0]) showStep(step + 1);
  };

  const tour = button("Start tutorial", () => {
    menu.close();
    coach.hidden = true;
    app.openDock(null);
    element('[data-speed="0"]').click();
    element('[data-tool="inspect"]').click();
    showStep(0);
    action.focus();
  });
  const play = button("Play starter city", () => {
    menu.close();
    map.focus();
  });
  play.dataset.testid = "start-city";
  const load = button("Load saved city", () => {
    menu.close();
    element('[data-action="load"]').click();
    map.focus();
  });
  const living = button("Play populated city", () => {
    try {
      app.startLivingCity();
      menu.close();
      map.focus();
    } catch {
      element("#city-menu small").textContent =
        "Could not prepare the populated city. Try the starter city or load a save.";
    }
  });
  element(".menu-actions").append(tour, living, play, load);
  const lineSelect = root.querySelector<HTMLSelectElement>(
    "[data-transit-line]",
  );
  const comparison = root.querySelector<HTMLDetailsElement>(
    "[data-tax-scenario]",
  );
  const applyRates = root.querySelector<HTMLButtonElement>(
    '[data-action="apply-tax-scenario"]',
  );
  if (!lineSelect || !comparison || !applyRates)
    throw new Error("Missing lesson controls");

  type Topic = "transit" | "budget";
  let topic: Topic = "transit";
  function reveal(panel: Topic, selector: string) {
    if (element("#dock-" + panel).hidden) app.openDock(panel);
    if (panel === "budget" && comparison) comparison.open = true;
    if (panel === "transit" && app.tools.activeTool === "transit-stop")
      element('[data-tool="inspect"]').click();
    const target = element(selector);
    target.focus({ preventScroll: true });
    target.scrollIntoView({ block: "center", inline: "nearest" });
  }
  function lesson(title: string, text: string, label: string, run: () => void) {
    element(".panel-guide h2").textContent = title;
    element(".panel-guide p").textContent = text;
    jump.textContent = label;
    jump.onclick = run;
  }
  function updateCoach() {
    if (coach.hidden) return;
    if (topic === "budget") {
      if (applyRates?.disabled) {
        lesson(
          "Try a draft rate",
          "Change a draft rate between 0% and 25%, then choose Compare rates. The Tax rates fields above the draft change live policy.",
          "Show draft rates",
          () => reveal("budget", "[data-draft-tax=residential]"),
        );
      } else {
        lesson(
          "Review the comparison",
          "Compare Current and Draft on occupied properties. Empty zones contribute nothing. Reset draft discards the proposal. Apply all rates changes policy, with no immediate cash payment.",
          "Show results",
          () => reveal("budget", "[data-tax-scenario-summary]"),
        );
      }
      return;
    }
    const count = app.core.transit
      .listStops()
      .filter((stop) => stop.type === "surface_stop").length;
    const line = lineSelect && app.core.transit.getLine(lineSelect.value);
    if (count < 2) {
      lesson(
        `Place stops · ${count} of 2`,
        "Click two different empty sites beside roads, ideally near homes and jobs. Each stop costs money. If a site is rejected, try another roadside tile.",
        "Select Transit stop",
        () => {
          app.openDock(null);
          filter("transit");
          element('[data-tool="transit-stop"]').click();
          map.focus();
        },
      );
    } else if (line?.mode !== "bus") {
      lesson(
        "Choose a bus line",
        "Set Mode to Bus, name your line and choose Create line. You can also select an existing bus line under Route.",
        "Show line controls",
        () => reveal("transit", "[data-transit-mode]"),
      );
    } else if (line.stopIds.length < 2) {
      lesson(
        "Connect the stops",
        "Choose different stops for From and To, then select Set initial route. Use the coordinates to tell stops apart.",
        "Show route controls",
        () => reveal("transit", "[data-transit-origin]"),
      );
    } else if (
      !line.enabled ||
      !app.core.mobility.operations.peekLineWithVehicles(
        line.id,
        app.core.mobility.vehicles,
      ).fleetLimit
    ) {
      lesson(
        "Put buses in service",
        "Headway is the time between departures in ticks. Set Fleet to at least 1, check Line running and choose Apply service settings. Each bus adds operating costs.",
        "Show service settings",
        () => reveal("transit", "[data-transit-headway]"),
      );
    } else {
      lesson(
        "Service enabled",
        "Start time at 1× and check Operations for active vehicles and waiting passengers. An enabled line still needs travel demand to attract riders.",
        "Show operations",
        () => reveal("transit", "[data-transit-operations]"),
      );
    }
  }
  const jump = document.createElement("button");
  jump.type = "button";
  function stopCoach() {
    coach.hidden = true;
    if (app.tools.activeTool === "transit-stop")
      element('[data-tool="inspect"]').click();
  }
  for (const tab of Array.from(
    root.querySelectorAll<HTMLElement>("[data-dock-tab]"),
  )) {
    tab.addEventListener("click", () => {
      if (!coach.hidden && tab.dataset.dockTab !== topic) stopCoach();
    });
  }
  element(".panel-guide .guide-actions").append(
    jump,
    button("End guide", () => {
      stopCoach();
      map.focus();
    }),
  );
  for (const selector of [
    "[data-tax-scenario-summary]",
    "[data-transit-line]",
  ]) {
    new MutationObserver(updateCoach).observe(element(selector), {
      childList: true,
    });
  }
  lineSelect.addEventListener("change", updateCoach);
  element("[data-tax-scenario-summary]").tabIndex = -1;
  element("[data-transit-operations]").tabIndex = -1;

  function startCoach(panel: Topic) {
    menu.close();
    guide.hidden = true;
    element('[data-speed="0"]').click();
    element('[data-tool="inspect"]').click();
    topic = panel;
    coach.hidden = false;
    element(".panel-guide .guide-label").textContent =
      panel === "transit" ? "Bus route" : "City budget";
    updateCoach();
    if (panel === "budget") reveal(panel, "[data-draft-tax=residential]");
    else {
      if (element("#dock-transit").hidden) app.openDock(null);
      jump.focus();
    }
  }
  for (const [panel, label] of [
    ["transit", "Plan a bus route"],
    ["budget", "Try a tax comparison"],
  ] as const) {
    const launch = () => startCoach(panel);
    const entry = button(label, launch);
    entry.className = "action-btn guide-entry";
    element("#dock-" + panel + " h2").after(entry);
    element(".menu-actions").append(button(label, launch));
  }
  function openMenu(first: boolean) {
    const saved = app.hasSavedCity();
    load.disabled = !saved;
    living.hidden = !first;
    element("#city-menu [data-intro]").textContent = first
      ? "Build from starter roads or explore a populated city with walkers, cyclists, cars and buses already moving."
      : "Time is paused. The tutorial uses your current city and keeps your changes.";
    element("#city-menu small").textContent = saved
      ? "Loading replaces unsaved progress. Save replaces the previous city."
      : "No saved city found. Use Save in the top bar to keep your progress.";
    play.textContent = first ? "Play starter city" : "Resume city";
    tour.textContent = guide.hidden ? "Start tutorial" : "Restart tutorial";
    menu.showModal();
    (first ? (saved ? load : tour) : play).focus();
  }
  const opener = button("Menu", () => openMenu(false));
  opener.className = "plate-btn menu-opener";
  element(".top-actions").prepend(opener);
  openMenu(true);
}

installWorkspace(root, app);
