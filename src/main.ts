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
}

installWorkspace(root, app);
