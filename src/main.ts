import {
  installClimateScenarioPreview,
  installStormSurfacePreview,
} from "./ui/Hud.ts";
import { GameApp } from "./app/GameApp.ts";
import { LandHousingUiController } from "./ui/LandHousingUiController.ts";
import { UrbanFabricUiController } from "./ui/UrbanFabricUiController.ts";

const root = document.getElementById("app");
if (!root) throw new Error("Missing #app root");
const app = new GameApp(root);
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
    if (guide.hidden) return;
    if (result === "city-changed") guide.hidden = true;
    else if (result === lessons[step]?.[0]) showStep(step + 1);
  };

  const tour = button("Start tutorial", () => {
    menu.close();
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
  element(".menu-actions").append(tour, play, load);
  function openMenu(first: boolean) {
    const saved = app.hasSavedCity();
    load.disabled = !saved;
    element("#city-menu [data-intro]").textContent = first
      ? "Your roads are ready. Build a neighborhood, supply power and water, then watch people move in."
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
