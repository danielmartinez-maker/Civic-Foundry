import { locateTransitVehicle } from '../rendering/TransitVehicleRenderer.ts';
import { locateServiceVehicle } from '../rendering/ServiceVehicleRenderer.ts';
import { locateFreightVehicle } from '../rendering/FreightVehicleRenderer.ts';
import { reconciledTaxCollection, TAX_ZONES, type TaxRates } from "../simulation/tax/TaxSystem.ts";
import { summarizeMunicipalCash } from "../simulation/treasury/TreasurySystem.ts";
import { parseTerrainRaster, TERRAIN_RASTER_MAX_BYTES, type TerrainRasterDraft } from "../world/generation/ScenarioWorldDefinition.ts";
import { collectRoadAccessAudit } from '../simulation/traffic/TrafficAnalytics.ts';
import { SimulationCore, type ServiceRenewalQuote } from '../simulation/core/SimulationCore.ts';
import type { CellCoord, SpeedMode, ZoneType } from '../simulation/core/types.ts';
import { hydrateCore, serializeCore } from '../save/save.ts';
import { GpuWorldRenderer, type CellSelection } from '../rendering/gpu/GpuWorldRenderer.ts';
import type { TrafficOverlayMode } from '../rendering/TrafficOverlayLayer.ts';
import { mapServiceOverlay, type ServiceOverlayMode } from '../rendering/ServiceOverlayLayer.ts';
import { mapTransitOverlay, type TransitOverlayMode } from '../rendering/TransitOverlayLayer.ts';
import type { ServiceDepartment } from '../data/services.ts';
import { TRANSIT_DEPOT_DEFINITIONS, TRANSIT_LIMITS, TRANSIT_MODE_DEFINITIONS, type TransitMode } from '../data/transit.ts';
import { collectHudMetrics, formatLoadedMessage, formatSavedMessage, HudView } from '../ui/Hud.ts';
import { crashSeverityForIncident, ROAD_WORK_ZONE } from '../simulation/transportation/TransportNetworkStore.ts';
import {
  applyCurbRegulationDraft,
  applySignalTimingDraft,
  describeServiceDistrict,
  inspectCell,
  inspectParcelJourney,
  inspectStopJourney,
  inspectTransitLine,
  inspectTransitVehicle,
  renderCurbRegulationEditor,
  renderTerrainSculptEditor,
  parseTerrainSculptRequest,
  terrainSculptQuoteText,
  renderSignalTimingEditor,
  resetCurbRegulationDraft,
  resetSignalTimingDraft,
  type Inspection,
  type SignalTimingField,
  type TerrainSculptDraft,
} from '../ui/Inspector.ts';
import { ToolController, type ToolId } from '../ui/ToolController.ts';
import { collectTransitOperations, collectTransitPanelState, intermodalTransferText, MAX_TRANSIT_FORM_FLEET, TransitOperationsPanel, TransitPanelController, transitFareSettlementText } from '../ui/TransitPanel.ts';
import { EconomyPanel } from '../ui/EconomyPanel.ts';
import { escapeHtml } from '../ui/escapeHtml.ts';
import { mapEconomyOverlay, type EconomyOverlayMode } from '../rendering/EconomyOverlayLayer.ts';

const STORAGE_KEY = 'civic-foundry-save-v7';
const LEGACY_STORAGE_KEY = 'civic-foundry-save-v6';
const COMPRESSED_STORAGE_KEY = 'civic-foundry-save-compressed';
const GZIP_SAVE_PREFIX = 'civic-gzip:';

// Browser-storage wrapper only. serializeCore/hydrateCore still see plain JSON.
export async function encodeBrowserCitySave(json: string): Promise<string> {
  if (json.length < 900_000 || typeof CompressionStream === 'undefined') return json;
  const compressed = new Blob([json]).stream().pipeThrough(new CompressionStream('gzip'));
  const bytes = new Uint8Array(await new Response(compressed).arrayBuffer());
  let binary = '';
  for (let start = 0; start < bytes.length; start += 16_384) {
    binary += String.fromCharCode(...bytes.subarray(start, start + 16_384));
  }
  const encoded = GZIP_SAVE_PREFIX + btoa(binary);
  return encoded.length < json.length ? encoded : json;
}

export async function decodeBrowserCitySave(payload: string): Promise<string> {
  if (!payload.startsWith(GZIP_SAVE_PREFIX)) return payload;
  if (typeof DecompressionStream === 'undefined') throw new Error('This browser cannot open compressed city saves.');
  const bytes = Uint8Array.from(atob(payload.slice(GZIP_SAVE_PREFIX.length)), (c) => c.charCodeAt(0));
  return new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))).text();
}

const SERVICE_DEPARTMENT_LABELS: Readonly<Record<ServiceDepartment, string>> = Object.freeze({
  fire: 'Fire',
  police: 'Police',
  healthcare: 'Healthcare',
  education: 'Education',
  garbage: 'Waste',
});
type ToolGroup = 'inspect' | 'roads' | 'zones' | 'utilities' | 'services' | 'transit' | 'demolish';
type ToolSpec = readonly [id: ToolId, label: string, key: string, group: ToolGroup, icon: string, hint: string];

/** HUD glyphs: 24-unit stroke icons drawn in currentColor so tiles can recolour them. */
const ICON_PATHS: Readonly<Record<string, string>> = Object.freeze({
  inspect: '<circle cx="10.5" cy="10.5" r="6"/><path d="M15 15l5.5 5.5"/>',
  'road-local': '<path d="M7 3L4 21M17 3l3 18"/><path d="M12 4v3M12 10.5v3M12 17v3"/>',
  'road-collector': '<path d="M5 3L2 21M19 3l3 18"/><path d="M9.5 4v3M9.5 11v3M9.5 18v2M14.5 4v3M14.5 11v3M14.5 18v2"/>',
  'road-arterial': '<path d="M4 3L1.5 21M20 3l2.5 18"/><path d="M11 3v18M13 3v18"/><path d="M7 5v2.5M7 11v2.5M7 17v2.5M17 5v2.5M17 11v2.5M17 17v2.5"/>',
  'zone-residential': '<path d="M3 11.5L12 4l9 7.5"/><path d="M5.5 10v10h13V10"/><path d="M10 20v-5.5h4V20"/>',
  'zone-commercial': '<path d="M3 9l2-5h14l2 5"/><path d="M3 9c0 1.7 1.3 2.6 3 2.6S9 10.7 9 9c0 1.7 1.3 2.6 3 2.6s3-.9 3-2.6c0 1.7 1.3 2.6 3 2.6S21 10.7 21 9"/><path d="M5 12v8h14v-8M10 20v-5h4v5"/>',
  'zone-industrial': '<path d="M3 20V10l5 3V10l5 3V5h3v-2h3v17z"/><path d="M7 17h2M12 17h2"/>',
  power: '<path d="M13.5 2.5L5 13.5h6l-1.5 8 9-11.5h-6z"/>',
  water: '<path d="M12 3s6.5 7.2 6.5 11.5a6.5 6.5 0 01-13 0C5.5 10.2 12 3 12 3z"/><path d="M9 15a3 3 0 003 3"/>',
  landfill: '<path d="M2 20c2.5-6 5-9 8-9 2.2 0 3.3 2.2 5 2.2 2.4 0 3.6-3.2 5-3.2.9 0 1.5 1.1 2 2.2V20z"/><path d="M8 7l1.5-2M12 6V3.5M15.5 7.5l1.6-1.8"/>',
  'service-fire': '<path d="M12 21.5c-4 0-6.8-2.7-6.8-6.4 0-4.6 4.4-6.7 4.9-11.6 3 1.8 4.5 4.6 4.3 7.4 1-.6 1.8-1.7 2.1-3 1.5 1.6 2.3 4.4 2.3 7.2 0 3.7-2.8 6.4-6.8 6.4z"/><path d="M12 21.5c-1.7 0-2.9-1.2-2.9-2.8 0-2 1.7-2.9 2.9-4.7 1.2 1.8 2.9 2.7 2.9 4.7 0 1.6-1.2 2.8-2.9 2.8z"/>',
  'service-police': '<path d="M12 2.5l7.5 3v6c0 5-3.3 8.4-7.5 10-4.2-1.6-7.5-5-7.5-10v-6z"/><path d="M12 8l1.3 2.7 3 .4-2.2 2.1.5 3-2.6-1.4-2.6 1.4.5-3-2.2-2.1 3-.4z"/>',
  'service-clinic': '<rect x="3" y="3" width="18" height="18" rx="3"/><path d="M12 7v10M7 12h10"/>',
  'service-hospital': '<path d="M4 21V9h5V3h6v6h5v12z"/><path d="M12 6v5M9.5 8.5h5M9 21v-4h6v4"/>',
  'service-school': '<path d="M2.5 9L12 4.5 21.5 9 12 13.5z"/><path d="M6.5 11v5c1.5 1.6 3.5 2.4 5.5 2.4s4-.8 5.5-2.4v-5"/><path d="M21.5 9v6"/>',
  'service-landfill': '<path d="M2 16V8h11v8"/><path d="M13 11h4.5l3 3v2H13"/><circle cx="6" cy="17.5" r="2"/><circle cx="16.5" cy="17.5" r="2"/><path d="M5 5.5h5"/>',
  'service-recycling': '<path d="M7.5 9.5L10 5h4l2 3.5"/><path d="M14.5 7.3l2 1.2 1.2-2"/><path d="M18.5 12.5l2 3.6-2 3.4H14"/><path d="M15.6 21l-1.6-1.5 1.6-1.6"/><path d="M9.5 19.5H5.6l-2-3.5 2.2-4"/><path d="M3.8 13.3l2-1.3 1.3 2"/>',
  'transit-stop': '<rect x="4" y="3" width="16" height="14" rx="3"/><path d="M4 10h16M8 17v3M16 17v3"/><circle cx="8" cy="13.5" r=".6"/><circle cx="16" cy="13.5" r=".6"/>',
  'traffic-signal': '<rect x="8" y="2" width="8" height="16" rx="2.5"/><circle cx="12" cy="6" r="1.4"/><circle cx="12" cy="10" r="1.4"/><circle cx="12" cy="14" r="1.4"/><path d="M12 18v4M8 22h8"/>',
  'transit-metro-station': '<circle cx="12" cy="12" r="9"/><path d="M7.5 16V8l4.5 5 4.5-5v8"/>',
  'transit-bus-depot': '<path d="M2.5 21V9.5L12 4l9.5 5.5V21"/><path d="M6.5 21v-7.5h11V21"/><path d="M6.5 17h11M9.5 13.5v7.5M14.5 13.5v7.5"/>',
  'transit-rail-yard': '<path d="M2 18h20M2 13h20"/><path d="M5 11v9M10 11v9M15 11v9M20 11v9"/><path d="M6 8.5L12 4l6 4.5"/>',
  bulldoze: '<path d="M3 15h9v-5H7l-2 3"/><path d="M12 12h3l5-5.5"/><path d="M17.5 4.5l4 3.5-2.5 2.6"/><rect x="2.5" y="15.5" width="11" height="4.5" rx="2.25"/>',
  city: '<path d="M3 21h18"/><path d="M5 21V10h4v11M10 21V4h5v17M16 21v-8h4v8"/>',
  transit: '<rect x="5" y="2.5" width="14" height="15" rx="3"/><path d="M5 10h14M8.5 21l1.5-3.5M15.5 21L14 17.5"/><circle cx="9" cy="14" r=".7"/><circle cx="15" cy="14" r=".7"/>',
  economy: '<path d="M3 8.5L12 4l9 4.5v10L12 23l-9-4.5z" transform="translate(0 -1.5)"/><path d="M3 7l9 4.5L21 7M12 11.5V21"/>',
  housing: '<circle cx="8" cy="15" r="4.5"/><path d="M11.3 12l8.2-8.2M16.5 6.8l2.3 2.3M14 9.3l1.8 1.8"/>',
  budget: '<path d="M4 6h16M4 12h16M4 18h16"/><circle cx="9" cy="6" r="2.2"/><circle cx="15" cy="12" r="2.2"/><circle cx="7" cy="18" r="2.2"/>',
  layers: '<path d="M12 3l9 4.5-9 4.5-9-4.5z"/><path d="M3 12l9 4.5 9-4.5M3 16.5L12 21l9-4.5"/>',
  pause: '<path d="M8 5v14M16 5v14"/>',
  play: '<path d="M7 4.5l12 7.5-12 7.5z"/>',
  fast: '<path d="M3 5l9 7-9 7zM12 5l9 7-9 7z"/>',
  faster: '<path d="M2 6l6.5 6L2 18zM8.5 6L15 12l-6.5 6zM15 6l6.5 6-6.5 6z"/>',
  save: '<path d="M4 4h12.5L20 7.5V20H4z"/><path d="M8 4v5h7V4M7.5 20v-6h9v6"/>',
  load: '<path d="M3 19V5h6l2 2.5h10V19z"/><path d="M12 10.5v6M9.2 13.5L12 10.5l2.8 3"/>',
});

function icon(name: string): string {
  return `<svg class="glyph" viewBox="0 0 24 24" aria-hidden="true" focusable="false">${ICON_PATHS[name] ?? ''}</svg>`;
}

const TOOLS: readonly ToolSpec[] = [
  ['inspect', 'Inspect', 'I', 'inspect', 'inspect', 'Click any cell or parcel to read it.'],
  ['road-local', 'Local road', 'R', 'roads', 'road-local', 'Drag across the map to lay a two-lane street.'],
  ['road-collector', 'Collector road', 'C', 'roads', 'road-collector', 'Drag to build a four-lane collector.'],
  ['road-arterial', 'Arterial road', 'A', 'roads', 'road-arterial', 'Drag to build a divided arterial.'],
  ['traffic-signal', 'Traffic signal', 'S', 'roads', 'traffic-signal', 'Click an intersection to switch between stop signs and signals.'],
  ['zone-residential', 'Residential zone', '1', 'zones', 'zone-residential', 'Click or drag to zone. Shift + arrows to size, Enter to apply, Esc to cancel.'],
  ['zone-commercial', 'Commercial zone', '2', 'zones', 'zone-commercial', 'Click or drag to zone. Shift + arrows to size, Enter to apply, Esc to cancel.'],
  ['zone-industrial', 'Industrial zone', '3', 'zones', 'zone-industrial', 'Click or drag to zone. Shift + arrows to size, Enter to apply, Esc to cancel.'],
  ['power', 'Power plant', 'P', 'utilities', 'power', 'Place on a road-connected cell to supply power.'],
  ['water', 'Water works', 'W', 'utilities', 'water', 'Place on a road-connected cell to supply water.'],
  ['landfill', 'Landfill', 'G', 'utilities', 'landfill', 'Place a legacy landfill for waste capacity.'],
  ['service-fire', 'Fire station', '4', 'services', 'service-fire', 'Covers nearby blocks against fire.'],
  ['service-police', 'Police station', '5', 'services', 'service-police', 'Covers nearby blocks for safety.'],
  ['service-clinic', 'Clinic', '6', 'services', 'service-clinic', 'Brings healthcare to nearby residents.'],
  ['service-hospital', 'Hospital', '0', 'services', 'service-hospital', 'Big healthcare campus: 80 beds and three ambulances, once it hires its 40 staff.'],
  ['service-school', 'Elementary school', '7', 'services', 'service-school', 'Adds school seats for nearby children.'],
  ['service-landfill', 'Waste depot', '8', 'services', 'service-landfill', 'Sends trucks to collect waste.'],
  ['service-recycling', 'Recycling center', '9', 'services', 'service-recycling', 'Diverts waste from the landfill.'],
  ['transit-stop', 'Transit stop', 'T', 'transit', 'transit-stop', 'Place a bus, BRT or tram stop on a vacant buildable tile next to a road.'],
  ['transit-metro-station', 'Metro station', 'M', 'transit', 'transit-metro-station', 'Place a metro station.'],
  ['transit-bus-depot', 'Bus depot', 'D', 'transit', 'transit-bus-depot', 'Stores and maintains 12 bus, BRT or tram units. Your own units cost a third less to run than the contract operator.'],
  ['transit-rail-yard', 'Rail yard', 'Y', 'transit', 'transit-rail-yard', 'Stores and maintains 8 metro units, replacing contract-operator trains.'],
  ['bulldoze', 'Bulldoze', 'B', 'demolish', 'bulldoze', 'Click to clear a road, zone or building.'],
];
const TOOL_GROUP_ORDER: readonly ToolGroup[] = ['inspect', 'roads', 'zones', 'utilities', 'services', 'transit', 'demolish'];
const TOOL_GROUP_LABELS: Readonly<Record<ToolGroup, string>> = Object.freeze({
  inspect: 'Look', roads: 'Roads', zones: 'Zones', utilities: 'Utilities', services: 'Services', transit: 'Transit', demolish: 'Clear',
});
type DockTab = 'city' | 'transit' | 'economy' | 'housing' | 'budget';
const STREET_MODES = [
  ['car', 'Cars'], ['walk', 'Walking'], ['cycle', 'Cycling'],
  ['bus', 'Surface transit'], ['freight', 'Freight'], ['service', 'City services'],
] as const;
const DOCK_TABS: readonly [DockTab, string][] = [['city', 'City'], ['transit', 'Transit'], ['economy', 'Economy'], ['housing', 'Housing'], ['budget', 'Budget']];

export class GameApp {
  core: SimulationCore;
  readonly tools = new ToolController();
  readonly renderer: GpuWorldRenderer;
  private readonly hud: HudView;
  private readonly inspector: HTMLElement;
  private readonly notification: HTMLElement;
  private readonly overlayLegend: HTMLElement;
  private readonly root: HTMLElement;
  private overlayMode: TrafficOverlayMode = 'none';
  private serviceOverlayMode: ServiceOverlayMode = 'none';
  private transitOverlayMode: TransitOverlayMode = 'none';
  private economyOverlayMode: EconomyOverlayMode = 'none';
  private readonly activeAlertKeys = new Set<string>();
  private selected: CellSelection = null;
  private terrainSculptDraft: Readonly<{ core: SimulationCore; x: number; y: number; draft: TerrainSculptDraft }> | null = null;
  private zoneDrag: { start: CellCoord; end: CellCoord; pointer: number | null } | null = null;
  private roadDrag: { start: CellCoord; pointer: number } | null = null;
  private zoneToolInvoker: HTMLButtonElement | null = null;
  private previewPath: CellCoord[] = [];
  private nextConnection = 0;
  private panPointer: { id: number; x: number; y: number } | null = null;
  private lastFrame = performance.now();
  private tickAccumulator = 0;
  private simulationPausedAfterFailure = false;
  private fallbackSave: string | null = null;
  private sessionOnlySave = false;
  private saveSequence = 0;
  private loadSequence = 0;
  private terrainImportSequence = 0;
  private terrainImportDraft: TerrainRasterDraft | null = null;
  private lastTransitStatusTick = -1;
  private landfillLegendInput: Readonly<{ core: SimulationCore; tickGroup: number; revision: number }> | undefined;
  private openDockTab: DockTab | null = null;
  private notificationTimer = 0;
  private lastAnnouncedCrashTick = -1;

  onPlayerAction?: (action: ToolId | "play" | "city-changed") => void;

  hasSavedCity(): boolean {
    if (this.fallbackSave) return true;
    try {
      return [COMPRESSED_STORAGE_KEY, STORAGE_KEY, LEGACY_STORAGE_KEY].some(key => localStorage.getItem(key) !== null);
    } catch {
      return false;
    }
  }

  private readonly operatingGrade?: (settlement: SimulationCore["economySnapshot"]) => number;

  constructor(root: HTMLElement, operatingGrade?: (settlement: SimulationCore["economySnapshot"]) => number) {
    if (operatingGrade) this.operatingGrade = operatingGrade;
    this.root = root;
    this.core = SimulationCore.createStarterCity();
    root.innerHTML = this.layoutHtml();
    const canvas = this.required<HTMLCanvasElement>('#world');
    this.renderer = new GpuWorldRenderer(canvas);
    this.hud = new HudView(root, this.required('#hud'));
    this.inspector = this.required('#inspector-content');
    this.notification = this.required('#notification');
    this.overlayLegend = this.required('#overlay-legend');
    this.bindTools();
    this.bindDock();
    this.bindControls();
    for (const [mode] of STREET_MODES)
      this.required<HTMLButtonElement>(`[data-find="${mode}"]`).addEventListener('click', () => this.findTraveler(mode));
    this.bindCanvas(canvas);
    this.selectTool('inspect');
    this.centerMap();
    this.renderTransitPanel();
    this.renderEconomyPanel();
    this.updateOverlayLegend();
    requestAnimationFrame((time) => this.frame(time));
  }

  private layoutHtml(): string {
    const toolGroups = TOOL_GROUP_ORDER.map((group) => {
      const buttons = TOOLS.filter((tool) => tool[3] === group).map(([id, label, key, , glyph, hint]) => {
        const tooltip = `${label} (${key}). ${hint}`;
        return `<button class="tool-tile" data-tool="${id}" data-group="${group}" data-testid="tool-${id}" aria-label="${escapeHtml(`${label} (${key})`)}" aria-describedby="tool-help-${id}" data-tooltip="${escapeHtml(tooltip)}">${icon(glyph)}<kbd>${key}</kbd></button><span id="tool-help-${id}" class="sr-only">${escapeHtml(hint)}</span>`;
      }).join('');
      return `<div class="tool-group" data-group="${group}"><div class="tool-group-tiles">${buttons}</div><span class="tool-group-label">${TOOL_GROUP_LABELS[group]}</span></div>`;
    }).join('');
    const speedIcons = ['pause', 'play', 'fast', 'faster'];
    const speedButtons = [0, 1, 2, 4].map((speed, index) => {
      const label = speed === 0 ? 'Pause' : `Speed ${speed}×`;
      const help = speed === 0 ? 'Pause the simulation. Space toggles playback when no control has focus.' : `Run the simulation at ${speed}× speed.`;
      return `<button class="speed-btn" data-speed="${speed}" data-testid="speed-${speed}" aria-label="${label}" aria-describedby="speed-help-${speed}" data-tooltip="${escapeHtml(`${label}. ${help}`)}" data-tooltip-placement="below">${icon(speedIcons[index]!)}</button><span id="speed-help-${speed}" class="sr-only">${escapeHtml(help)}</span>`;
    }).join('');
    const taxRows = (['residential', 'commercial', 'industrial'] as ZoneType[]).map((zone) => `<label class="tax-row" data-zone="${zone}"><span>${zone[0]!.toUpperCase()}${zone.slice(1)}</span><input data-tax="${zone}" type="number" min="0" max="25" step="0.5" value="10"><b>%</b></label>`).join('');
    const taxScenarioRows = TAX_ZONES.map(zone => `<label class="tax-row"><span>${zone[0]!.toUpperCase()}${zone.slice(1)} draft rate</span><input data-draft-tax="${zone}" type="number" min="0" max="25" step="any" required><b>%</b></label>`).join("");
    const serviceBudgetRows = (['fire', 'police', 'healthcare', 'education', 'garbage'] as ServiceDepartment[]).map((department) => `<label class="tax-row"><span>${SERVICE_DEPARTMENT_LABELS[department]}</span><input data-service-budget="${department}" data-testid="budget-${department}" type="number" min="50" max="150" step="5" value="100"><b>%</b></label>`).join('');
    const tabs = DOCK_TABS.map(([id, label]) => {
      const help = `Open the ${label} panel. Activate again to close it.`;
      return `<button class="rail-tab" data-dock-tab="${id}" data-testid="tab-${id}" aria-controls="dock-${id}" aria-expanded="false" aria-describedby="tab-help-${id}" data-tooltip="${escapeHtml(help)}" data-tooltip-placement="right">${icon(id)}<span>${label}</span></button><span id="tab-help-${id}" class="sr-only">${escapeHtml(help)}</span>`;
    }).join('');
    const meter = (id: string, label: string, glyph: string) => `<div class="meter" data-meter="${id}" title="${label}">${icon(glyph)}<span class="meter-track"><span class="meter-fill"></span></span><strong data-hud="${id}">—</strong></div>`;
    return `<div class="game-shell">
      <header class="topbar">
        <div class="brand-plate"><h1>Civic Foundry</h1><div class="eyebrow">Mobility &amp; Transit</div></div>
        <div class="counters">
          <div class="counter counter-money"><span class="counter-label">Treasury</span><strong data-hud="treasury">—</strong><em data-hud="net" data-trend>—</em></div>
          <div class="counter"><span class="counter-label">Citizens</span><strong data-hud="population">—</strong><em data-hud="jobs">—</em></div>
          <div class="rci" title="Zone demand: residential, commercial, industrial" data-hud-demand>
            <div class="rci-bar" data-zone="residential"><span class="rci-fill" data-demand="residential"></span><b>R</b></div>
            <div class="rci-bar" data-zone="commercial"><span class="rci-fill" data-demand="commercial"></span><b>C</b></div>
            <div class="rci-bar" data-zone="industrial"><span class="rci-fill" data-demand="industrial"></span><b>I</b></div>
          </div>
          <div class="meters">${meter('power', 'Power supplied', 'power')}${meter('water', 'Water supplied', 'water')}${meter('garbage', 'Waste collected', 'service-recycling')}</div>
        </div>
        <div class="clock"><div class="speed-group" role="group" aria-label="Simulation speed">${speedButtons}</div><span class="tick-readout">Tick <strong data-hud="tick">0</strong></span></div>
        <div class="top-actions"><button class="plate-btn" data-action="outside-road" data-testid="outside-road" aria-label="Find outside road connection" data-tooltip="Go to the next outside road connection" data-tooltip-placement="below">${icon("road-arterial")}<span>Connections</span></button><button class="plate-btn" data-action="save" data-testid="save" aria-label="Save" aria-describedby="save-help" data-tooltip="Save city" data-tooltip-placement="below">${icon('save')}<span>Save</span></button><span id="save-help" class="sr-only">Save city</span><button class="plate-btn" data-action="load" data-testid="load" aria-label="Load" aria-describedby="load-help" data-tooltip="Load the last saved city" data-tooltip-placement="below">${icon('load')}<span>Load</span></button><span id="load-help" class="sr-only">Load the last saved city.</span></div>
      </header>
      <main class="stage">
        <section class="canvas-wrap"><canvas id="world" data-testid="world-canvas" tabindex="-1" aria-label="City map" aria-describedby="tool-caption"></canvas><div class="canvas-hint"><kbd>Q</kbd><kbd>E</kbd> rotate <kbd>Wheel</kbd> zoom <kbd>Right drag</kbd> pan <kbd>Space</kbd> pause</div></section>
        <nav class="rail" aria-label="City panels">${tabs}</nav>
        <aside class="drawer plate" data-drawer hidden>
          <section class="dock-page" id="dock-city" data-dock="city" hidden><h2>City</h2>
            <section class="panel-section"><h3>On the streets</h3>
              <p class="legend">Choose a group to find a trip. Choose again for the next one. Counts show active journeys and vehicles, not individual residents.</p>
              <div class="street-finder">${STREET_MODES.map(([mode, label]) => `<button type="button" class="action-btn" data-find="${mode}" data-testid="find-${mode}" disabled>${label}</button>`).join('')}</div>
            </section><div id="hud" class="stat-board"></div>
            <details class="panel-section">
              <summary>Start from a local terrain raster</summary>
              <p class="legend" id="terrain-import-help">Choose a Civic Foundry terrain JSON (up to 1 MiB). Elevation and water come from your file; soils, groundwater and other layers are simulated. Starting replaces unsaved play, not your saved city.</p>
              <label for="local-terrain-raster">Terrain raster JSON</label>
              <input id="local-terrain-raster" type="file" accept=".json,application/json" aria-describedby="terrain-import-help">
              <button type="button" class="action-btn" data-action="download-terrain-example">Download example terrain</button>
              <p data-terrain-import-status role="status"></p>
              <button type="button" class="action-btn" data-action="start-imported-city" disabled>Start imported city</button>
            </details>
            <div class="street-policy" data-testid="street-policy"><h3>Street policy</h3>
              <label class="field-row"><span>Parking meter rate</span><select data-parking-rate data-testid="parking-meter-rate"><option value="0">Free</option><option value="0.5">Half</option><option value="1" selected>Standard</option><option value="2">Double</option><option value="3">Triple</option></select></label>
              <p class="legend" data-parking-status>Pricier parking pushes trips to transit and frees curb space downtown.</p></div>
            <section class="panel-section" aria-label="Occupied parcel road access"><h3>Occupied parcel road access</h3>
              <button type="button" class="action-btn" data-action="road-access-audit">Check road access</button>
              <div data-road-access-audit data-testid="road-access-audit"></div>
            </section>
            <div class="debug"><h3>Traffic engine</h3><div data-debug="pathfinding"></div><div data-debug="traffic"></div></div></section>
          <section class="dock-page" id="dock-transit" data-dock="transit" hidden><h2>Transit</h2>
            <div class="transit-panel" data-testid="transit-panel">
              <h3>New line</h3>
              <label class="field-row"><span>Mode</span><select data-transit-mode data-testid="transit-mode"><option value="bus">Bus</option><option value="brt">BRT</option><option value="tram">Tram</option><option value="metro">Metro</option></select></label>
              <label class="field-row"><span>Name</span><input data-transit-name data-testid="transit-name" value="Crosstown"></label>
              <button class="action-btn" data-action="create-transit-line" data-testid="create-transit-line">Create line</button>
              <h3>Route</h3>
              <label class="field-row"><span>Line</span><select data-transit-line data-testid="transit-line"></select></label>
              <div class="route-editor"><label><span>From</span><select data-transit-origin data-testid="transit-origin"></select></label><label><span>To</span><select data-transit-destination data-testid="transit-destination"></select></label></div>
              <button class="action-btn" data-action="set-transit-route" data-testid="set-transit-route" aria-describedby="transit-route-help">Set initial route</button>
              <p id="transit-route-help" data-testid="transit-route-help" role="status" hidden></p>
              <label class="field-row"><span>Add stop</span><select data-transit-append-stop data-testid="transit-append-stop"></select></label><button class="action-btn" data-action="append-transit-stop" data-testid="append-transit-stop">Append stop</button>
              <label class="field-row"><span>Remove</span><select data-transit-remove-stop data-testid="transit-remove-stop"></select></label><button class="action-btn ghost" data-action="remove-transit-stop" data-testid="remove-transit-stop">Remove stop</button>
              <h3>Service</h3>
              <div class="transit-config"><label><span>Headway</span><input data-transit-headway data-testid="transit-headway" type="number" min="${TRANSIT_LIMITS.minHeadwayTicks}" max="${TRANSIT_LIMITS.maxHeadwayTicks}" step="1" required></label><label><span>Fare</span><input data-transit-fare data-testid="transit-fare" type="number" min="${TRANSIT_LIMITS.minFare}" max="${TRANSIT_LIMITS.maxFare}" step="0.01" required></label><label><span>Fleet</span><input data-transit-fleet data-testid="transit-fleet" type="number" min="0" max="${MAX_TRANSIT_FORM_FLEET}" step="1" required></label></div>
              <label class="toggle-row"><input data-transit-enabled data-testid="transit-enabled" type="checkbox"><span>Line running</span></label>
              <button class="action-btn" data-action="apply-transit-config" data-testid="apply-transit-config">Apply service settings</button>
              <div class="transit-inspect-actions"><button class="action-btn ghost" data-action="inspect-transit-line" data-testid="inspect-transit-line">Inspect line</button><select data-transit-vehicle data-testid="transit-vehicle"></select><button class="action-btn ghost" data-action="inspect-transit-vehicle" data-testid="inspect-transit-vehicle">Inspect vehicle</button></div>
              <div class="transit-summary" data-transit-summary data-testid="transit-summary">No transit lines.</div>
              <h3>Operations</h3>
              <h3>Fare settlement</h3>
              <button class="action-btn" type="button" data-action="sample-transit-fare">Check fare settlement</button>
              <p data-transit-fare-result data-testid="transit-fare-settlement" role="status">No snapshot sampled yet.</p>
              <div class="transit-operations" data-transit-operations data-testid="transit-operations-panel">No transit lines.</div>
            </div></section>
          <section class="dock-page" id="dock-economy" data-dock="economy" hidden><h2>Economy</h2><div data-economy-summary data-testid="economy-panel" class="economy-summary"></div></section>
          <section class="dock-page" id="dock-housing" data-dock="housing" hidden><h2>Housing</h2><div data-dock-host="housing"></div></section>
          <section class="dock-page" id="dock-budget" data-dock="budget" hidden><h2>Budget</h2>
            <div class="panel-section"><h3>Tax rates</h3>${taxRows}</div>
            <details class="panel-section" data-tax-scenario>
              <summary>Compare tax rates before applying</summary>
              <p class="legend">Compare current and proposed rates on today's occupied properties. This is an assessment, not a forecast. Applying changes rates, not cash.</p>
              <form data-tax-scenario-form>${taxScenarioRows}
                <button class="action-btn" type="submit">Compare rates</button>
                <button class="action-btn" type="button" data-action="apply-tax-scenario" disabled>Apply all rates</button>
                <button class="action-btn ghost" type="button" data-action="reset-tax-scenario">Reset draft</button>
              </form>
              <p role="status" data-tax-scenario-status></p>
              <div data-tax-scenario-summary data-testid="tax-scenario-summary"></div>
            </details>
            <div class="panel-section"><h3>Service funding</h3>${serviceBudgetRows}</div>
            <section class="panel-section" aria-labelledby="depot-reserve-heading">
              <h3 id="depot-reserve-heading">Transit depot operating reserve</h3>
              <p class="legend">Applies only to new bus depots and rail yards. Protects one settlement of existing base utility and civic costs, not a forecast of total expenses.</p>
              <button class="action-btn" type="button" data-action="refresh-depot-reserve">Refresh depot reserve</button>
              <p role="status" data-depot-reserve data-testid="depot-operating-reserve"></p>
            </section>
            <section class="panel-section" aria-labelledby="recent-cash-audit-heading">
              <h3 id="recent-cash-audit-heading">Recent cash audit</h3>
              <button class="action-btn" type="button" data-action="refresh-cash-audit">Refresh cash audit</button>
              <div data-cash-audit-result data-testid="recent-cash-audit"></div>
              <details data-testid="municipal-cash-statement">
                <summary>Municipal cash statement</summary>
                <div data-municipal-cash-statement></div>
              </details>
            </section>
          </section>
        </aside>
        <aside class="sidecar">
          <section class="inspector permit"><header class="permit-head"><h2>Inspector</h2></header><div id="inspector-content">Pick Inspect (I), then click a cell.</div></section>
          <section class="layers plate"><h2>${icon('layers')}Map layers</h2>
            <label class="layer-row"><span>Traffic</span><select id="overlay" data-testid="traffic-overlay"><option value="none">Off</option><option value="congestion">Congestion</option><option value="speed">Speed</option><option value="volume">Volume</option><option value="bottlenecks">Bottlenecks</option></select></label>
            <label class="layer-row"><span>Services</span><select id="service-overlay" data-testid="service-overlay"><option value="none">Off</option><option value="quality">Combined quality</option><option value="fire">Fire</option><option value="police">Police</option><option value="healthcare">Healthcare</option><option value="education">Education</option><option value="garbage">Waste</option><option value="landfill-readiness">Landfill closure readiness</option></select></label>
            <label class="layer-row"><span>Transit</span><select id="transit-overlay" data-testid="transit-overlay"><option value="none">Off</option><option value="routes">Routes / modes</option><option value="access">Stop access</option><option value="ridership">Ridership</option><option value="crowding">Crowding</option><option value="wait">Average wait</option><option value="reliability">Reliability</option><option value="mode-share">Mode share</option><option value="accessibility">Person accessibility</option></select></label>
            <label class="layer-row"><span>Economy</span><select id="economy-overlay" data-testid="economy-overlay"><option value="none">Off</option><option value="firm-health">Firm health</option><option value="jobs">Jobs</option><option value="production">Production stock</option><option value="shortages">Shortages</option><option value="freight-volume">Freight volume</option><option value="freight-routes">Freight routes</option><option value="logistics-delay">Logistics delay</option><option value="gateways">Gateways</option><option value="trade-flow">Trade flow</option></select></label>
            <div data-dock-host="layers"></div>
            <p id="overlay-legend" class="legend"></p>
          </section>
        </aside>
        <div class="build-dock">
          <div class="tool-caption" id="tool-caption" aria-live="polite"><strong data-tool-name>Inspect</strong><span data-tool-hint></span></div>
          <div class="build-bar plate">${toolGroups}</div>
        </div>
        <div id="notification" class="notification" role="status"></div>
      </main>
    </div>`;
  }

  private bindDock(): void {
    const drawer = this.required<HTMLElement>('[data-drawer]');
    this.root.querySelectorAll<HTMLButtonElement>('[data-dock-tab]').forEach((tab) => tab.addEventListener('click', () => {
      const target = tab.dataset.dockTab as DockTab;
      this.openDock(drawer.hidden || this.openDockTab !== target ? target : null);
    }));
  }

  /** Opens one drawer page, or closes the drawer when given null. */
  selectedMapCell(): CellCoord | null {
    return this.selected ? { x: this.selected.x, y: this.selected.y } : null;
  }

  private renderRoadAccessAudit(): void {
    const host = this.required<HTMLElement>('[data-road-access-audit]');
    const { counts, tick, gateways, alerts, unmappedParcelReferences } = collectRoadAccessAudit(this.core);
    const summary = document.createElement('p');
    summary.setAttribute('role','status');
    summary.textContent = `Tick ${tick} · ${gateways} live regional road connections. ${counts.connected} occupied parcels connected, ${counts.disconnected} in separate road components, ${counts.missing} without live recorded frontage, ${counts.noBaseline} with frontage but no regional baseline.`;
    const note = document.createElement('p');
    note.textContent = 'Sources: cadastral frontage, present roads and active regional gateways. Physical connectivity only; no journey time, turn permissions or accessibility rating.';
    const list = document.createElement('ul');
    for (const { id, x, y, reason } of alerts) {
      const item = document.createElement('li');
      const button = document.createElement('button');
      button.type = 'button';
      button.textContent = `Center on ${id}`;
      button.addEventListener('click', () => this.focusMapCell(x, y, true));
      item.append(reason === 'missing' ? 'No live frontage: ' : 'Different road component: ', button);
      list.append(item);
    }
    const coverage = document.createElement('p');
    coverage.textContent = `Showing ${alerts.length} of ${counts.disconnected + counts.missing} frontage alerts. ${unmappedParcelReferences} occupied parcel references were not found in the cadastre.`;
    host.replaceChildren(summary, note, coverage, list);
  }

  openDock(tab: DockTab | null): void {
    this.openDockTab = tab;
    if (tab === 'city') this.updateStreetCounts();
    const drawer = this.required<HTMLElement>('[data-drawer]');
    drawer.hidden = tab === null;
    this.root.querySelectorAll<HTMLElement>('[data-dock]').forEach((page) => { page.hidden = page.dataset.dock !== tab; });
    this.root.querySelectorAll<HTMLButtonElement>('[data-dock-tab]').forEach((button) => {
      const active = button.dataset.dockTab === tab;
      button.classList.toggle('active', active);
      button.setAttribute('aria-expanded', String(active));
    });
    if (tab === 'budget') {
      this.renderDepotOperatingReserve();
      this.renderRecentCashAudit();
      if (this.required<HTMLDetailsElement>("[data-tax-scenario]").open) this.resetTaxScenario();
    }
  }

  private readTaxScenario(): TaxRates {
    const rate = (zone: ZoneType): number => this.required<HTMLInputElement>(`[data-draft-tax="${zone}"]`).valueAsNumber / 100;
    return { residential: rate("residential"), commercial: rate("commercial"), industrial: rate("industrial") };
  }

  private resetTaxScenario(message = ""): void {
    const current = this.core.taxes.getRates();
    for (const zone of TAX_ZONES)
      this.required<HTMLInputElement>(`[data-draft-tax="${zone}"]`).value = String(current[zone] * 100);
    this.renderTaxScenario(current, false, message);
  }

  private renderTaxScenario(draft: TaxRates, comparing: boolean, message = ""): void {
    const host = this.required<HTMLElement>("[data-tax-scenario-summary]");
    const status = this.required<HTMLElement>("[data-tax-scenario-status]");
    const button = this.required<HTMLButtonElement>('[data-action="apply-tax-scenario"]');
    const quote = this.core.taxes.previewScenario(this.core.buildings.occupied(), draft);
    button.disabled = !quote || !comparing;
    if (!quote) {
      host.replaceChildren();
      status.textContent = "Enter all three rates between 0% and 25%.";
      return;
    }
    status.textContent = message || (comparing ? "Compared. Apply all rates to make them active." : "");
    const money = new Intl.NumberFormat("en-US", {style: "currency", currency: "USD"});
    const last = this.core.economy.lastSettlement.taxRevenue;
    const byUse = this.core.clock.tick >= 50 ? reconciledTaxCollection(this.core.taxRevenue, last) : null;
    const rows = document.createElement("dl");
    for (const zone of TAX_ZONES) {
      const name = document.createElement("dt");
      name.textContent = zone[0]!.toUpperCase() + zone.slice(1);
      const values = document.createElement("dd");
      values.textContent = `${quote.bases[zone].occupied} occupied · Taxable base ${money.format(quote.bases[zone].taxBase)} · Current ${money.format(quote.current[zone])}${comparing ? ` · Draft ${money.format(quote.proposed[zone])}` : ""}${byUse ? ` · Last collected ${money.format(byUse[zone])}` : ""}`;
      rows.append(name, values);
    }
    const total = document.createElement("p");
    total.textContent = `At tick ${this.core.clock.tick}: Current assessment ${money.format(quote.current.total)}${comparing ? ` · Draft assessment ${money.format(quote.proposed.total)}` : ""}.`;
    const history = document.createElement("p");
    history.textContent = this.core.clock.tick < 50
      ? "No recurring settlement recorded yet."
      : `Last recorded settlement collected ${money.format(last)}.${byUse ? "" : " The prior breakdown by use does not reconcile and is omitted."}`;
    host.replaceChildren(total, rows, history);
  }

  private renderDepotOperatingReserve(): void {
    const quote = this.core.transitDepotOperatingReserve();
    const currency = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" });
    const money = (value: number): string => currency.format(value);
    const prices = Object.values(TRANSIT_DEPOT_DEFINITIONS)
      .map(({ label, constructionCost }) => `${label}: ${money(constructionCost)}`)
      .join(" · ");
    this.required<HTMLElement>("[data-depot-reserve]").textContent =
      `At tick ${this.core.clock.tick}: ${money(quote.cash)} cash. Base utilities: ${money(quote.utilityCost)}. Funded civic services: ${money(quote.civicCost)}. Required reserve: ${money(quote.required)}. Cash above reserve: ${money(quote.headroom)}. ${prices}.`;
  }

  private renderRecentCashAudit(): void {
    const host = this.required<HTMLElement>("[data-cash-audit-result]");
    const audit = this.core.treasury.auditRecentCash();
    const currency = new Intl.NumberFormat("en-US", {
      style: "currency",
      currency: "USD",
    });
    const money = (amount: number): string => currency.format(amount);
    const heading = document.createElement("p");
    heading.textContent = `Sampled at tick ${this.core.clock.tick.toLocaleString("en-US")} · Current cash: ${money(audit.liveBalance)}`;
    const status = document.createElement("p");
    status.setAttribute("role", "status");
    this.renderMunicipalCashStatement(audit, money);
    if (audit.openingBalance === null || audit.closingBalance === null) {
      status.textContent = "No cash postings to reconcile yet.";
      host.replaceChildren(heading, status);
      return;
    }
    const problems = audit.postings.filter(
      ({ reconciles }) => reconciles === false,
    ).length;
    const opening =
      audit.openingSource === "previous-posting"
        ? "previous recorded balance"
        : "inferred from first posting";
    const checked =
      audit.postings.length - (audit.openingSource === "inferred" ? 1 : 0);
    status.textContent = `Checked ${checked} balance transition${checked === 1 ? "" : "s"} in ${audit.postings.length} of ${audit.totalPostings} postings. ${problems === 0 ? "No transition mismatches." : `${problems} transition mismatch${problems === 1 ? "" : "es"}.`} ${audit.liveBalanceMatches ? "The last posting matches current cash." : "The last posting differs from current cash."}`;
    const totals = document.createElement("p");
    totals.textContent = `Opening: ${money(audit.openingBalance)} (${opening}). In: ${money(audit.postedCredits)} · Out: ${money(audit.postedDebits)} · Net posted: ${money(audit.postedNet)} · Last recorded cash: ${money(audit.closingBalance)}.`;
    const details = document.createElement("details");
    const label = document.createElement("summary");
    label.textContent = "Show recent postings";
    const list = document.createElement("ol");
    list.reversed = true;
    list.start = audit.totalPostings;
    for (const entry of [...audit.postings].reverse()) {
      const line = document.createElement("li");
      const warning =
        entry.reconciles === false && entry.expectedBalance !== null
          ? ` · Expected ${money(entry.expectedBalance)}`
          : "";
      line.textContent = `${entry.reason} · ${money(entry.amount)} · Posted balance ${money(entry.balanceAfter)}${warning}`;
      list.append(line);
    }
    details.append(label, list);
    host.replaceChildren(heading, status, totals, details);
  }

  private renderMunicipalCashStatement(
    audit: ReturnType<SimulationCore["treasury"]["auditRecentCash"]>,
    money: (amount: number) => string,
  ): void {
    const host = this.required<HTMLElement>("[data-municipal-cash-statement]");
    const statement = summarizeMunicipalCash(audit);
    const note = document.createElement("p");
    note.textContent = statement.firstSequence === null
      ? "No posted activity to classify."
      : `Postings ${statement.firstSequence}–${statement.lastSequence} of ${audit.totalPostings}. ${statement.verified ? "Recorded transitions reconcile." : "Journal or current-cash mismatch; these are posted amounts only."}${statement.inferredOpening ? " Opening cash is inferred." : ""} This is a recent cash window, not separate fund balances or an adopted budget.`;
    const labels = {
      operations: "Recurring operations",
      "capital-receipts": "Capital-purpose receipts",
      "capital-works": "Capital construction",
      renewals: "Maintenance and renewals",
      unclassified: "Unclassified postings",
    };
    const list = document.createElement("dl");
    for (const { id, credits, debits, net, postings } of statement.categories) {
      const label = document.createElement("dt");
      const amount = document.createElement("dd");
      label.textContent = labels[id];
      amount.textContent = `In ${money(credits)} · Out ${money(debits)} · Net ${money(net)} · ${postings} postings`;
      list.append(label, amount);
    }
    // Prism reads the published snapshot used for housing rates and saved reports.
    const settlement = this.operatingGrade
      ? this.core.economySnapshot
      : this.core.economy.lastSettlement;
    const operating = document.createElement("p");
    operating.textContent = `Latest operating settlement snapshot: due ${money(settlement.facilityOperatingCost)} · paid ${money(settlement.paidOperatingCost)} · unpaid ${money(settlement.unpaidOperatingCost)}. This is a single settlement, not a sum across the cash window. Amounts are zero before the first settlement.`;
    host.replaceChildren(note, list, operating);
    if (this.operatingGrade) {
      const grade = this.operatingGrade(settlement);
      const descriptions = [
        "Unrated. No operating bill was due.",
        "Distressed. The city could not pay its full operating bill.",
        "Watch. Recurring income fell short by " + money(-settlement.netRecurringBalance) + ".",
        "Stable. Set aside another " + money(settlement.facilityOperatingCost - settlement.cashBalance) + " to cover one full bill.",
        "Strong. Recurring income covers costs and reserves cover another bill.",
        "Unavailable. The settlement cannot be reconciled.",
      ];
      const credit = document.createElement("p");
      credit.textContent = "Municipal operating credit — " + (descriptions[grade] ?? "Unavailable");
      host.append(credit);
    }
  }

  private bindTools(): void {
    this.root.querySelectorAll<HTMLButtonElement>('[data-tool]').forEach((button) => {
      button.addEventListener('click', (event) => {
        const tool = button.dataset.tool as ToolId;
        this.selectTool(tool);
        if (event.detail === 0 && tool.startsWith('zone-')) {
          this.zoneToolInvoker = button;
          this.renderer.canvas.focus({ preventScroll: true });
        }
      });
    });
  }

  private bindControls(): void {
    this.root.querySelector('[data-action="outside-road"]')?.addEventListener('click', () => this.focusOutsideRoad());
    const terrain = this.required<HTMLInputElement>("#local-terrain-raster");
    terrain.addEventListener("change", () => { void this.readTerrainRaster(terrain.files?.[0]); });
    this.required<HTMLButtonElement>('[data-action="download-terrain-example"]').addEventListener("click", () => {
      const width = 8, height = 8;
      const sample = {
        format: "civic-foundry-terrain-v1",
        width, height, metersPerCell: 30, seed: 57,
        elevationMeters: Array.from({ length: width * height }, (_, index) => index % width - 3),
        waterClass: Array.from({ length: width * height }, (_, index) => index % width === width - 1 ? "coast" : "none"),
      };
      const link = document.createElement("a");
      link.href = URL.createObjectURL(new Blob([JSON.stringify(sample, null, 2) + "\n"], { type: "application/json" }));
      link.download = "civic-foundry-terrain-example.json";
      link.click();
      window.setTimeout(() => URL.revokeObjectURL(link.href), 1000);
    });
    this.required<HTMLButtonElement>('[data-action="start-imported-city"]').addEventListener("click", () => this.startImportedCity());
    this.root.querySelector('[data-action="save"]')?.addEventListener('click', () => this.save());
    this.root.querySelector('[data-action="load"]')?.addEventListener('click', () => this.load());
    this.root.querySelector('[data-action="refresh-depot-reserve"]')?.addEventListener('click', () => this.renderDepotOperatingReserve());
    this.root.querySelector('[data-action="road-access-audit"]')?.addEventListener('click', () => this.renderRoadAccessAudit());
    this.root.querySelector('[data-action="refresh-cash-audit"]')?.addEventListener('click', () => this.renderRecentCashAudit());
    this.root.querySelectorAll<HTMLButtonElement>('[data-speed]').forEach((button) => button.addEventListener('click', () => {
      this.setSimulationSpeed(Number(button.dataset.speed) as SpeedMode);
    }));
    this.root.querySelectorAll<HTMLInputElement>('[data-tax]').forEach((input) => input.addEventListener('change', () => {
      const zone = input.dataset.tax as ZoneType;
      if (Number.isFinite(input.valueAsNumber)) this.core.taxes.setRate(zone, input.valueAsNumber / 100);
      input.value = String(this.core.taxes.getRate(zone) * 100);
      if (this.required<HTMLDetailsElement>("[data-tax-scenario]").open) this.resetTaxScenario();
    }));
    const taxScenario = this.required<HTMLDetailsElement>("[data-tax-scenario]");
    const taxForm = this.required<HTMLFormElement>("[data-tax-scenario-form]");
    taxScenario.addEventListener("toggle", () => { if (taxScenario.open) this.resetTaxScenario(); });
    taxForm.addEventListener("input", () => {
      this.required<HTMLButtonElement>('[data-action="apply-tax-scenario"]').disabled = true;
      this.required<HTMLElement>("[data-tax-scenario-status]").textContent = "Draft changed. Compare before applying.";
      this.required<HTMLElement>("[data-tax-scenario-summary]").replaceChildren();
    });
    taxForm.addEventListener("submit", (event) => {
      event.preventDefault();
      const draft = this.readTaxScenario();
      this.renderTaxScenario(draft, true);
    });
    this.required<HTMLButtonElement>('[data-action="reset-tax-scenario"]').addEventListener("click", () => this.resetTaxScenario());
    this.required<HTMLButtonElement>('[data-action="apply-tax-scenario"]').addEventListener("click", () => {
      const button = this.required<HTMLButtonElement>('[data-action="apply-tax-scenario"]');
      if (button.disabled || !this.core.taxes.applyScenario(this.readTaxScenario())) return;
      this.syncInputsFromCore();
      this.resetTaxScenario("Rates applied. Tax collections reflect these rates at the next settlement.");
      this.required<HTMLButtonElement>('[data-tax-scenario-form] [type="submit"]').focus();
    });
    this.required<HTMLSelectElement>('#overlay').addEventListener('change', (event) => {
      this.overlayMode = (event.currentTarget as HTMLSelectElement).value as TrafficOverlayMode;
      if (this.overlayMode !== 'none') { this.serviceOverlayMode = 'none'; this.transitOverlayMode = 'none'; this.economyOverlayMode = 'none'; this.required<HTMLSelectElement>('#service-overlay').value = 'none'; this.required<HTMLSelectElement>('#transit-overlay').value = 'none'; this.required<HTMLSelectElement>('#economy-overlay').value = 'none'; }
      this.updateOverlayLegend();
    });
    this.required<HTMLSelectElement>('#service-overlay').addEventListener('change', (event) => {
      this.serviceOverlayMode = (event.currentTarget as HTMLSelectElement).value as ServiceOverlayMode;
      if (this.serviceOverlayMode !== 'none') { this.overlayMode = 'none'; this.transitOverlayMode = 'none'; this.economyOverlayMode = 'none'; this.required<HTMLSelectElement>('#overlay').value = 'none'; this.required<HTMLSelectElement>('#transit-overlay').value = 'none'; this.required<HTMLSelectElement>('#economy-overlay').value = 'none'; }
      this.updateOverlayLegend();
    });
    this.required<HTMLSelectElement>('#transit-overlay').addEventListener('change', (event) => {
      this.transitOverlayMode = (event.currentTarget as HTMLSelectElement).value as TransitOverlayMode;
      if (this.transitOverlayMode !== 'none') { this.overlayMode = 'none'; this.serviceOverlayMode = 'none'; this.economyOverlayMode = 'none'; this.required<HTMLSelectElement>('#overlay').value = 'none'; this.required<HTMLSelectElement>('#service-overlay').value = 'none'; this.required<HTMLSelectElement>('#economy-overlay').value = 'none'; }
      this.updateOverlayLegend();
    });
    this.required<HTMLSelectElement>('#economy-overlay').addEventListener('change', (event) => {
      this.economyOverlayMode = (event.currentTarget as HTMLSelectElement).value as EconomyOverlayMode;
      if (this.economyOverlayMode !== 'none') { this.overlayMode = 'none'; this.serviceOverlayMode = 'none'; this.transitOverlayMode = 'none'; this.required<HTMLSelectElement>('#overlay').value = 'none'; this.required<HTMLSelectElement>('#service-overlay').value = 'none'; this.required<HTMLSelectElement>('#transit-overlay').value = 'none'; }
      this.updateOverlayLegend();
    });
    this.root.querySelectorAll<HTMLInputElement>('[data-service-budget]').forEach((input) => input.addEventListener('change', () => {
      const department = input.dataset.serviceBudget as ServiceDepartment;
      if (!Number.isFinite(input.valueAsNumber)) {
        input.value = String(this.core.services.getFunding(department));
        return;
      }
      const result = this.core.setServiceFunding(department, input.valueAsNumber);
      input.value = String(result);
      if (this.openDockTab === 'budget') this.renderDepotOperatingReserve();
      this.flash(`${department} funding set to ${result}%.`, 'ok');
    }));
    this.bindTransitControls();
    window.addEventListener('keydown', (event) => this.keydown(event));
    this.updateSpeedButtons();
    this.bindStreetPolicy();
  }

  private bindStreetPolicy(): void {
    const select = this.required<HTMLSelectElement>('[data-parking-rate]');
    select.addEventListener('change', () => {
      const rate = Number(select.value);
      try {
        this.core.setParkingMeterRate(rate);
        this.flash(rate === 0 ? 'Parking is now free citywide.' : `Parking meters set to ${rate}× the standard rate.`, 'ok');
      } catch (error) {
        this.flash(error instanceof Error ? error.message : 'Parking rate rejected', 'error');
      }
    });
  }

  private bindTransitControls(): void {
    this.required<HTMLButtonElement>('[data-action="sample-transit-fare"]').addEventListener('click', () => {
      this.required<HTMLElement>('[data-transit-fare-result]').textContent = transitFareSettlementText(this.core);
    });
    this.root.querySelector('[data-action="create-transit-line"]')?.addEventListener('click', () => {
      const mode = this.required<HTMLSelectElement>('[data-transit-mode]').value as TransitMode;
      const name = this.required<HTMLInputElement>('[data-transit-name]').value;
      const lineId = new TransitPanelController(this.core).createLine(mode, name);
      this.renderTransitPanel(lineId);
      this.flash(`Created ${mode} line.`, 'ok');
    });
    this.required<HTMLSelectElement>('[data-transit-line]').addEventListener('change', () => this.syncTransitLineInputs());
    this.root.querySelector('[data-action="set-transit-route"]')?.addEventListener('click', () => {
      const lineId = this.selectedTransitLineId();
      const origin = this.required<HTMLSelectElement>('[data-transit-origin]').value;
      const destination = this.required<HTMLSelectElement>('[data-transit-destination]').value;
      if (!lineId || !origin || !destination || origin === destination) { this.flash('Choose a line and two different compatible stops.', 'error'); return; }
      this.applyTransitCommand(new TransitPanelController(this.core).setLineStops(lineId, [origin, destination]), 'Route updated.');
    });
    this.root.querySelector('[data-action="append-transit-stop"]')?.addEventListener('click', () => {
      const lineId = this.selectedTransitLineId();
      const stopId = this.required<HTMLSelectElement>('[data-transit-append-stop]').value;
      if (!lineId || !stopId) { this.flash('Choose a line and stop.', 'error'); return; }
      this.applyTransitCommand(new TransitPanelController(this.core).appendStop(lineId, stopId), 'Stop appended.');
    });
    this.root.querySelector('[data-action="remove-transit-stop"]')?.addEventListener('click', () => {
      const lineId = this.selectedTransitLineId();
      const stopId = this.required<HTMLSelectElement>('[data-transit-remove-stop]').value;
      if (!lineId || !stopId) { this.flash('Choose a line and route stop.', 'error'); return; }
      this.applyTransitCommand(new TransitPanelController(this.core).removeStop(lineId, stopId), 'Stop removed.');
    });
    this.root.querySelector('[data-action="apply-transit-config"]')?.addEventListener('click', () => {
      const lineId = this.selectedTransitLineId();
      if (!lineId) { this.flash('Create or select a transit line first.', 'error'); return; }
      const headway = this.required<HTMLInputElement>('[data-transit-headway]');
      const fare = this.required<HTMLInputElement>('[data-transit-fare]');
      const fleet = this.required<HTMLInputElement>('[data-transit-fleet]');
      for (const [label, input] of [['Headway', headway], ['Fare', fare], ['Fleet', fleet]] as const) {
        if (!input.reportValidity()) { this.flash(`${label}: ${input.validationMessage}`, 'error'); return; }
      }
      const result = new TransitPanelController(this.core).applyLineConfig(lineId, {
        headwayTicks: headway.valueAsNumber,
        fare: fare.valueAsNumber,
        fleetLimit: fleet.valueAsNumber,
        enabled: this.required<HTMLInputElement>('[data-transit-enabled]').checked,
      });
      this.applyTransitCommand(result, 'Transit service settings applied.');
    });
    this.root.querySelector('[data-action="inspect-transit-line"]')?.addEventListener('click', () => {
      const lineId = this.selectedTransitLineId();
      if (lineId) this.renderInspection(inspectTransitLine(this.core, lineId));
    });
    this.root.querySelector('[data-action="inspect-transit-vehicle"]')?.addEventListener('click', () => {
      const vehicleId = this.required<HTMLSelectElement>('[data-transit-vehicle]').value;
      if (vehicleId) this.renderInspection(inspectTransitVehicle(this.core, vehicleId));
    });
  }

  private applyTransitCommand(result: Readonly<{ ok: boolean; reason?: string }>, success: string): void {
    this.flash(result.ok ? success : result.reason ?? 'Transit command failed.', result.ok ? 'ok' : 'error');
    this.renderTransitPanel(this.selectedTransitLineId() ?? undefined);
    this.updateOverlayLegend();
  }

  private selectedTransitLineId(): string | null {
    const value = this.root.querySelector<HTMLSelectElement>('[data-transit-line]')?.value ?? '';
    return value || null;
  }

  private renderTransitPanel(preferredLineId?: string): void {
    const currentLineId = preferredLineId ?? this.selectedTransitLineId();
    const lines = this.core.transit.listLines();
    const lineSelect = this.required<HTMLSelectElement>('[data-transit-line]');
    lineSelect.innerHTML = lines.length > 0 ? lines.map((line) => `<option value="${line.id}">${escapeHtml(line.name)} · ${line.mode}</option>`).join('') : '<option value="">No lines</option>';
    if (currentLineId && lines.some((line) => line.id === currentLineId)) lineSelect.value = currentLineId;
    this.syncTransitLineInputs();
  }

  private syncTransitLineInputs(): void {
    const lineId = this.selectedTransitLineId();
    const line = lineId ? this.core.transit.getLine(lineId) : undefined;
    const origin = this.required<HTMLSelectElement>('[data-transit-origin]');
    const destination = this.required<HTMLSelectElement>('[data-transit-destination]');
    const append = this.required<HTMLSelectElement>('[data-transit-append-stop]');
    const routeHelp = this.required('#transit-route-help');
    const compatible = line ? this.core.transit.listStops().filter((stop) =>
      stop.type === TRANSIT_MODE_DEFINITIONS[line.mode].stopType) : [];
    const options = (stops: typeof compatible, empty: string) => stops.length > 0
      ? stops.map((stop) => `<option value="${stop.id}">${stop.id} · ${stop.type} (${stop.x},${stop.y})</option>`).join('')
      : `<option value="">${empty}</option>`;
    origin.innerHTML = destination.innerHTML = options(compatible, 'No compatible stops');
    const defaultOrigin = line?.stopIds[0] ?? compatible[0]?.id;
    const existingDestination = line?.stopIds.at(-1);
    const defaultDestination = existingDestination && existingDestination !== defaultOrigin
      ? existingDestination : compatible.find(stop => stop.id !== defaultOrigin)?.id;
    origin.value = defaultOrigin ?? '';
    destination.value = defaultDestination ?? (compatible[0]?.id ?? '');
    const toAppend = compatible.filter(stop => !line?.stopIds.includes(stop.id));
    append.innerHTML = options(toAppend, 'No stops to append');
    append.disabled = toAppend.length === 0;
    const canSetRoute = compatible.length >= 2;
    origin.disabled = destination.disabled = !canSetRoute;
    this.required<HTMLButtonElement>('[data-action="set-transit-route"]').disabled = !canSetRoute;
    this.required<HTMLButtonElement>('[data-action="append-transit-stop"]').disabled = !canSetRoute || toAppend.length === 0;
    routeHelp.hidden = canSetRoute;
    routeHelp.textContent = !line ? 'Create a line to choose stops.' : canSetRoute ? '' :
      line.mode === 'metro' ? 'Place at least two metro stations for this line.' : 'Place at least two surface stops for this line.';
    const remove = this.required<HTMLSelectElement>('[data-transit-remove-stop]');
    if (!line) {
      this.required<HTMLInputElement>('[data-transit-headway]').value = '80';
      this.required<HTMLInputElement>('[data-transit-fare]').value = '2';
      this.required<HTMLInputElement>('[data-transit-fleet]').value = '2';
      this.required<HTMLInputElement>('[data-transit-enabled]').checked = false;
      remove.innerHTML = '<option value="">No route stops</option>';
      this.renderTransitStatus();
      return;
    }
    const operations = this.core.mobility.operations.peekLineWithVehicles(line.id, this.core.mobility.vehicles);
    this.required<HTMLInputElement>('[data-transit-headway]').value = String(line.headwayTicks);
    this.required<HTMLInputElement>('[data-transit-fare]').value = String(line.fare);
    this.required<HTMLInputElement>('[data-transit-fleet]').value = String(operations.fleetLimit);
    this.required<HTMLInputElement>('[data-transit-enabled]').checked = line.enabled;
    remove.innerHTML = line.stopIds.length > 0 ? line.stopIds.map((stopId, index) => `<option value="${stopId}">${index + 1}. ${stopId}</option>`).join('') : '<option value="">No route stops</option>';
    this.renderTransitStatus();
  }

  private transitUnitShortfall(): number {
    const lines = this.core.transit.listLines();
    const views = this.core.transitFleet.peekLineViews(lines.map((line) => line.id));
    return lines.reduce((sum, line) => sum + (views.get(line.id)?.shortfall ?? 0), 0);
  }

  private renderTransitStatus(): void {
    const state = collectTransitPanelState(this.core);
    const lineId = this.selectedTransitLineId();
    const line = state.lines.find((candidate) => candidate.id === lineId);
    const summary = this.required<HTMLElement>('[data-transit-summary]');
    summary.innerHTML = line ? `<strong>${escapeHtml(line.name)}</strong><span>${line.mode} · ${line.stopIds.length} stops · ${line.activeVehicles}/${line.fleetLimit} vehicles</span><span>Ridership ${line.ridership.toFixed(0)} · reliability ${Math.round(line.reliability * 100)}% · recovery ${Math.round(line.costRecovery * 100)}%</span><span>Fleet ${line.units} units${line.contractUnits > 0 ? ` (${line.contractUnits} contracted)` : ''}${line.unitsInMaintenance > 0 ? ` · ${line.unitsInMaintenance} in maintenance` : ''}${line.unitShortfall > 0 ? ` · ${line.unitShortfall} short: build a depot` : ''}</span><span>On time ${Math.round(line.onTimeShare * 100)}% · ${line.lateDepartures} late · ${line.missedSlots} missed · ${line.bunchedArrivals} bunched${line.leftBehindWeight > 0 ? ` · ${line.leftBehindWeight.toFixed(0)} riders left behind` : ''}</span><span>City transit share ${Math.round(state.modeShare * 100)}% · walk & cycle ${Math.round(state.activeModeShare * 100)}% · access ${Math.round(state.personAccessibility * 100)}% · wait ${state.meanWaitTicks.toFixed(1)} ticks</span>` : `No transit lines · ${state.stops.length} stops placed.`;
    const vehicleSelect = this.required<HTMLSelectElement>('[data-transit-vehicle]');
    const priorVehicle = vehicleSelect.value;
    const vehicles = this.core.mobility.vehicles.listVehicles();
    vehicleSelect.innerHTML = vehicles.length > 0 ? vehicles.map((vehicle) => `<option value="${vehicle.id}">${vehicle.id} · ${vehicle.mode}</option>`).join('') : '<option value="">No active vehicles</option>';
    if (vehicles.some((vehicle) => vehicle.id === priorVehicle)) vehicleSelect.value = priorVehicle;
    this.renderTransitOperationsPanel();
  }

  /** Read-only operations board under the transit editor; refreshed with the transit status so commands and ticks both show up. */
  private renderTransitOperationsPanel(): void {
    const panel = this.root.querySelector<HTMLElement>('[data-transit-operations]');
    if (panel) panel.innerHTML = new TransitOperationsPanel().render(collectTransitOperations(this.core));
  }

  private renderEconomyPanel(): void {
    const panel = this.root.querySelector<HTMLElement>('[data-economy-summary]');
    if (panel) panel.innerHTML = new EconomyPanel().render(this.core.economyDomain.snapshot(this.core.clock.tick, { includeStockSpoilage: true }), this.core.firmAccounts, this.core.skilledLabor.latest(), this.core.economyDomain.firms.list(), this.core.unemploymentDuration.snapshot());
  }

  private clearStreetTracking(): void {
    if (!this.streetPanel) return;
    delete this.streetPanel;
    this.renderer.trackJourney(null);
  }

  private renderInspection(inspection: Inspection): void {
    this.clearStreetTracking();
    this.inspector.innerHTML = `<h3>${escapeHtml(inspection.title)}</h3>${inspection.lines.map((line) => `<p>${escapeHtml(line)}</p>`).join('')}`;
  }

  private previewZone(end: CellCoord): void {
    const drag = this.zoneDrag;
    if (!drag) return;
    drag.end = end;
    const { cells, skipped } = this.tools.zoneArea(this.core, drag.start, end);
    this.previewPath = cells;
    const width = Math.abs(end.x - drag.start.x) + 1;
    const height = Math.abs(end.y - drag.start.y) + 1;
    const label = this.tools.activeTool.slice(5);
    this.required('[data-tool-name]').textContent = `${label} ${width} x ${height}`;
    this.required('[data-tool-hint]').textContent = `${cells.length} to zone, ${skipped} skipped. ${drag.pointer === null ? 'Enter' : 'Release'} to apply, Esc to cancel.`;
  }

  private cancelZone(): void {
    if (!this.zoneDrag) return;
    const { pointer } = this.zoneDrag;
    this.zoneDrag = null;
    this.previewPath = [];
    const canvas = this.renderer.canvas;
    if (pointer !== null && canvas.hasPointerCapture(pointer)) canvas.releasePointerCapture(pointer);
    const spec = TOOLS.find(([id]) => id === this.tools.activeTool);
    this.required('[data-tool-name]').textContent = spec?.[1] ?? this.tools.activeTool;
    this.required('[data-tool-hint]').textContent = spec?.[5] ?? '';
  }

  private restoreZoneToolFocus(): void {
    const invoker = this.zoneToolInvoker;
    this.zoneToolInvoker = null;
    if (document.activeElement === this.renderer.canvas) invoker?.focus({ preventScroll: true });
  }

  private cancelRoad(): void {
    const drag = this.roadDrag;
    if (!drag) return;
    this.roadDrag = null;
    this.previewPath = [];
    const canvas = this.renderer.canvas;
    if (canvas.hasPointerCapture(drag.pointer)) canvas.releasePointerCapture(drag.pointer);
  }

  private commitZone(end: CellCoord): void {
    const drag = this.zoneDrag;
    if (!drag) return;
    this.cancelZone();
    const { painted, skipped } = this.tools.applyZoneArea(this.core, drag.start, end);
    if (painted) this.onPlayerAction?.(this.tools.activeTool);
    this.selected = end;
    this.flash(painted ? `Zoned ${painted} cells. Skipped ${skipped}.` :
      'No changes. Check roads, water, occupancy, existing zoning or protected parcels.', painted ? 'ok' : 'error');
    this.renderInspector();
  }

  private bindCanvas(canvas: HTMLCanvasElement): void {
    canvas.addEventListener('contextmenu', (event) => event.preventDefault());
    canvas.addEventListener('wheel', (event) => {
      event.preventDefault();
      const rect = canvas.getBoundingClientRect();
      this.renderer.zoomBy(event.deltaY < 0 ? 1.12 : 0.89, event.clientX - rect.left, event.clientY - rect.top);
    }, { passive: false });
    const cancelPointer = (event: PointerEvent) => {
      if (this.zoneDrag?.pointer === event.pointerId) this.cancelZone();
      if (this.roadDrag?.pointer === event.pointerId) this.cancelRoad();
      if (this.panPointer?.id === event.pointerId) this.panPointer = null;
    };
    canvas.addEventListener('pointercancel', cancelPointer);
    canvas.addEventListener('lostpointercapture', cancelPointer);
    canvas.addEventListener('pointerdown', (event) => {
      if (this.zoneDrag?.pointer != null || this.roadDrag || this.panPointer) return;
      this.cancelZone();
      this.zoneToolInvoker = null;
      if (event.button >= 0 && event.button <= 2) this.renderer.cancelFocus();
      if (event.button === 1 || event.button === 2) {
        this.panPointer = { id: event.pointerId, x: event.clientX, y: event.clientY };
        canvas.setPointerCapture(event.pointerId);
        return;
      }
      if (event.button !== 0) return;
      const cell = this.renderer.canvasToCell(event.clientX, event.clientY, this.core);
      if (!cell) return;
      if (this.tools.activeTool.startsWith('zone-')) {
        this.zoneDrag = { start: cell, end: cell, pointer: event.pointerId };
        canvas.setPointerCapture(event.pointerId);
        this.previewZone(cell);
      } else if (this.tools.activeTool.startsWith('road-')) {
        this.roadDrag = { start: cell, pointer: event.pointerId };
        this.previewPath = [cell];
        canvas.setPointerCapture(event.pointerId);
      } else {
        this.applyCell(cell);
      }
    });
    canvas.addEventListener('pointermove', (event) => {
      if (this.zoneDrag?.pointer === event.pointerId) {
        const cell = this.renderer.canvasToCell(event.clientX, event.clientY, this.core);
        if (cell && (cell.x !== this.zoneDrag.end.x || cell.y !== this.zoneDrag.end.y)) this.previewZone(cell);
        return;
      }
      if (this.panPointer?.id === event.pointerId) {
        this.renderer.pan(event.clientX - this.panPointer.x, event.clientY - this.panPointer.y);
        this.panPointer.x = event.clientX;
        this.panPointer.y = event.clientY;
        return;
      }
      const drag = this.roadDrag;
      if (drag?.pointer !== event.pointerId) return;
      const cell = this.renderer.canvasToCell(event.clientX, event.clientY, this.core);
      if (cell) this.previewPath = manhattanPath(drag.start, cell);
    });
    canvas.addEventListener('pointerup', (event) => {
      // Pointer capture keeps releases coming to the canvas even over the HUD.
      // Only exposed terrain can finish a construction gesture.
      const cell = document.elementFromPoint(event.clientX, event.clientY) === canvas
        ? this.renderer.canvasToCell(event.clientX, event.clientY, this.core)
        : null;
      if (this.zoneDrag?.pointer === event.pointerId) {
        if (cell) this.commitZone(cell);
        else this.cancelZone();
        return;
      }
      if (this.panPointer?.id === event.pointerId) {
        this.panPointer = null;
        if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
        return;
      }
      const drag = this.roadDrag;
      if (drag?.pointer !== event.pointerId || event.button !== 0) return;
      this.cancelRoad();
      if (!cell) return;
      const path = manhattanPath(drag.start, cell);
      const result = this.tools.applyPath(this.core, path);
      this.flash(result.ok ? `Built ${path.length} road cells.` : result.reason ?? 'Road placement failed.', result.ok ? 'ok' : 'error');
    });
  }

  private applyCell(cell: CellCoord): void {
    this.selected = cell;
    if (this.tools.activeTool === 'inspect') {
      this.onPlayerAction?.('inspect');
      this.renderInspector();
      return;
    }
    const result = this.tools.applyCell(this.core, cell.x, cell.y);
    if (result.ok) this.onPlayerAction?.(this.tools.activeTool);
    const toolName = TOOLS.find(([id]) => id === this.tools.activeTool)?.[1] ?? this.tools.activeTool;
    this.flash(result.ok ? `${toolName} placed.` : result.reason ?? 'Action failed.', result.ok ? 'ok' : 'error');
    if (result.ok && (this.tools.activeTool === 'transit-stop' || this.tools.activeTool === 'transit-metro-station')) this.renderTransitPanel();
    this.renderInspector();
  }

  private focusMapCell(x: number, y: number, animate = false): void {
    this.renderer.focusCell(x, y, this.core, animate);
  }

  private centerMap(animate = false): void {
    this.focusMapCell(
      Math.floor(this.core.terrain.width / 2),
      Math.floor(this.core.terrain.height / 2),
      animate,
    );
  }

  startLivingCity(): void {
    const city = SimulationCore.createLivingCity();
    ++this.loadSequence;
    this.activateCity(city);
    this.refreshActivatedCity();
    this.focusMapCell(56, 36);
    this.flash('Market Street is running. Open City to find cars, walkers and buses.', 'ok');
  }

  private readonly nextTraveler = new Map<string, number>();

  private streetTargets(mode: string) {
    const core = this.core;
    const graph = core.transportationGraph;
    const targets: { cell: CellCoord; label: string; journey?: string }[] = [];
    if (mode === 'walk' || mode === 'cycle') {
      for (const { trace, index, status } of this.renderer.streetJourneys()) {
        const cell = trace.path[index];
        if (trace.mode === mode && cell)
          targets.push({ cell, label: `${trace.purpose} · ${status}`, journey: `${trace.id}/${mode}` });
      }
      return targets;
    }
    const travel = new Map(core.traffic.edgeMetrics.map(m => [m.edgeId, m.travelTimeTicks]));
    const add = (point: CellCoord | null, label: string) => {
      if (point) targets.push({ cell: { x: Math.round(point.x), y: Math.round(point.y) }, label });
    };
    if (mode === 'car') {
      for (const car of core.traffic.activeVehicles) {
        const edge = graph.getEdge(car.edgeIds[car.currentEdgeIndex] ?? '');
        if (!edge) continue;
        const halfway = (travel.get(edge.id) ?? edge.freeFlowTicks) / 2;
        const node = graph.getNode(car.status === 'queued' || car.edgeProgressTicks >= halfway ? edge.to : edge.from);
        if (node) add(node, `Car · ${car.purpose} · ${car.status}`);
      }
    } else if (mode === 'bus') {
      for (const bus of core.mobility.vehicles.listVehicles()) {
        if (bus.mode === 'metro' || bus.state === 'out_of_service') continue;
        add(locateTransitVehicle(bus, core.transit, graph, travel), `${core.transit.getLine(bus.lineId)?.name ?? bus.mode} · ${bus.state}`);
      }
    } else if (mode === 'freight') {
      for (const truck of core.economyDomain.freightVehicles.listVehicles())
        add(locateFreightVehicle(truck, graph, travel), 'Freight delivery');
    } else if (mode === 'service') {
      for (const unit of core.serviceVehicles.listVehicles()) {
        if (['idle', 'unavailable', 'recovering'].includes(unit.state)) continue;
        add(locateServiceVehicle(unit, graph, travel), `${unit.vehicleType} · ${unit.state}`);
      }
    }
    return targets;
  }

  private updateStreetCounts(): void {
    for (const [mode, label] of STREET_MODES) {
      const button = this.required<HTMLButtonElement>(`[data-find="${mode}"]`);
      const count = this.streetTargets(mode).length;
      button.textContent = `${label} (${count})`;
      button.disabled = !count;
    }
  }

  private findTraveler(mode: string): void {
    const targets = this.streetTargets(mode);
    if (!targets.length) {
      this.updateStreetCounts();
      this.flash('That trip has ended. Choose another active journey.', 'ok');
      return;
    }
    const index = (this.nextTraveler.get(mode) ?? 0) % targets.length;
    const target = targets[index];
    if (!target) return;
    this.nextTraveler.set(mode, index + 1);
    this.openDock(null);
    this.selectTool('inspect');
    this.selected = target.cell;
    if (this.renderer.zoom < 1.25) this.renderer.zoomBy(1.25 / this.renderer.zoom, 0, 0);
    this.focusMapCell(target.cell.x, target.cell.y, true);
    this.renderInspector();
    if (target.journey && this.streetPanel) {
      this.streetPanel.select.value = target.journey;
      this.streetPanel.select.dispatchEvent(new Event('change'));
    }
    this.renderer.canvas.focus();
    this.flash(`${target.label} · ${index + 1} of ${targets.length}`, 'ok');
  }

  private focusOutsideRoad(): void {
    const gates = this.core.economyDomain.trade
      .listGateways()
      .filter(({ x, y }) => this.core.roads.has(x, y));
    if (gates.length === 0) {
      this.flash(
        "No outside road connection. Build a road to the map edge.",
        "error",
      );
      return;
    }
    const index = this.nextConnection % gates.length;
    const gate = gates[index];
    if (!gate) return;
    this.nextConnection = index + 1;
    this.selected = { x: gate.x, y: gate.y };
    this.focusMapCell(gate.x, gate.y, true);
    this.renderInspector();
    this.flash(
      `Outside road connection ${index + 1} of ${gates.length}.`,
      "ok",
    );
  }

  private keydown(event: KeyboardEvent): void {
    if (event.altKey || event.ctrlKey || event.metaKey || event.isComposing) return;
    if (event.key === 'Escape') {
      this.renderer.cancelFocus();
      this.cancelZone();
      this.cancelRoad();
      this.restoreZoneToolFocus();
      return;
    }
    // Focused controls own Space and letter keys; do not hijack their native actions.
    if (event.target instanceof Element && event.target.closest('button, input, select, textarea, [contenteditable="true"], [role="textbox"]')) return;
    if (this.tools.activeTool.startsWith('zone-') && this.zoneDrag?.pointer == null) {
      if (event.key === 'Enter' && this.zoneDrag) {
        event.preventDefault();
        this.commitZone(this.zoneDrag.end);
        this.restoreZoneToolFocus();
        return;
      }
      const arrow = ['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp'].indexOf(event.key);
      if (event.shiftKey && arrow >= 0) {
        event.preventDefault();
        const rect = this.renderer.canvas.getBoundingClientRect();
        const start = this.selected ?? this.renderer.canvasToCell(rect.left + rect.width / 2, rect.top + rect.height / 2, this.core);
        if (!start) return;
        const { x, y } = this.zoneDrag?.end ?? start;
        const direction = (arrow + 4 - this.renderer.quarterTurns) % 4;
        const next = { x: x + (direction === 0 ? 1 : direction === 2 ? -1 : 0),
          y: y + (direction === 1 ? 1 : direction === 3 ? -1 : 0) };
        if (this.core.terrain.inBounds(next.x, next.y)) {
          this.zoneDrag ??= { start, end: start, pointer: null };
          this.previewZone(next);
        }
        return;
      }
    }
    const key = event.key.toLowerCase();
    const shortcut: Record<string, ToolId> = { i: 'inspect', r: 'road-local', c: 'road-collector', a: 'road-arterial', '1': 'zone-residential', '2': 'zone-commercial', '3': 'zone-industrial', '4': 'service-fire', '5': 'service-police', '6': 'service-clinic', '7': 'service-school', '8': 'service-landfill', '9': 'service-recycling', '0': 'service-hospital', p: 'power', w: 'water', g: 'landfill', t: 'transit-stop', m: 'transit-metro-station', d: 'transit-bus-depot', y: 'transit-rail-yard', b: 'bulldoze', s: 'traffic-signal' };
    if (shortcut[key]) this.selectTool(shortcut[key]);
    if (key === 'home') {
      event.preventDefault();
      this.centerMap(true);
    }
    if (key === 'q') this.renderer.rotate(-1);
    if (key === 'e') this.renderer.rotate(1);
    if (event.code === 'Space') {
      event.preventDefault();
      this.setSimulationSpeed(this.core.clock.speed === 0 ? 1 : 0);
    }
    const pan = 28;
    if (event.key === 'ArrowLeft') this.renderer.pan(pan, 0);
    if (event.key === 'ArrowRight') this.renderer.pan(-pan, 0);
    if (event.key === 'ArrowUp') this.renderer.pan(0, pan);
    if (event.key === 'ArrowDown') this.renderer.pan(0, -pan);
  }

  private selectTool(tool: ToolId): void {
    this.cancelZone();
    this.cancelRoad();
    this.zoneToolInvoker = null;
    this.tools.setTool(tool);
    this.root.querySelectorAll<HTMLElement>('[data-tool]').forEach((button) => {
      const active = button.dataset.tool === tool;
      button.classList.toggle('active', active);
      button.setAttribute('aria-pressed', String(active));
    });
    const spec = TOOLS.find(([id]) => id === tool);
    const name = this.root.querySelector<HTMLElement>('[data-tool-name]');
    const hint = this.root.querySelector<HTMLElement>('[data-tool-hint]');
    if (name) name.textContent = spec?.[1] ?? tool;
    if (hint) hint.textContent = spec?.[5] ?? '';
    this.root.querySelector<HTMLElement>('.build-dock')?.setAttribute('data-active-group', spec?.[3] ?? 'inspect');
  }

  private setSimulationSpeed(speed: SpeedMode): void {
    if (speed !== 0 && this.simulationPausedAfterFailure) {
      this.flash('Simulation paused after an error. Use Load to restore your last save.', 'error');
      return;
    }
    this.core.clock.setSpeed(speed);
    if (speed > 0) this.onPlayerAction?.("play");
    this.updateSpeedButtons();
  }

  private frame(time: number): void {
    // Keep one scheduled frame even if a failed tick leaves unreadable city state.
    requestAnimationFrame((next) => this.frame(next));
    const delta = Math.min(250, time - this.lastFrame);
    this.lastFrame = time;
    if (this.simulationPausedAfterFailure) return;
    if (this.core.clock.speed > 0 && !this.root.querySelector("#city-menu[open]")) {
      this.tickAccumulator += delta * 0.01 * this.core.clock.speed;
      const ticks = Math.floor(this.tickAccumulator);
      if (ticks > 0) {
        this.tickAccumulator -= ticks;
        try {
          this.core.step(ticks);
        } catch (error) {
          console.error('Civic Foundry simulation tick failed:', error);
          this.simulationPausedAfterFailure = true;
          this.tickAccumulator = 0;
          this.setSimulationSpeed(0);
          this.flash('Simulation paused after an error. Use Load to restore your last save.', 'error');
          return;
        }
        this.announceCrashes();
        if (this.nextRoadWorksEndTick !== null && this.core.clock.tick >= this.nextRoadWorksEndTick)
          this.bindRoadWorksControls();
      }
    }
    this.hud.update(collectHudMetrics(this.core));
    this.renderer.draw(this.core, this.overlayMode, this.selected, this.previewPath, this.serviceOverlayMode, this.transitOverlayMode, this.economyOverlayMode, undefined, undefined, this.tickAccumulator);
    this.updateStreetInspector();
    if (Math.floor(this.core.clock.tick / 10) !== this.lastTransitStatusTick) {
      this.lastTransitStatusTick = Math.floor(this.core.clock.tick / 10);
      if (this.openDockTab === 'city') this.updateStreetCounts();
      this.renderTransitStatus();
      this.renderEconomyPanel();
    }
    if (this.serviceOverlayMode === 'landfill-readiness') {
      const input = this.landfillLegendInput;
      if (input?.core !== this.core || input.tickGroup !== this.lastTransitStatusTick ||
          input.revision !== this.core.services.revision) this.updateOverlayLegend();
    }
    this.renderDebug();
    this.renderServiceAlerts();
  }

  private streetPanel?: {
    select: HTMLSelectElement;
    detail: HTMLElement;
    source?: ReturnType<GpuWorldRenderer['streetJourneys']>;
  };

  private updateStreetInspector(): void {
    const panel = this.streetPanel;
    if (!panel || !this.selected) return;
    const source = this.renderer.streetJourneys();
    if (panel.source === source) return;
    panel.source = source;
    const { select, detail } = panel;
    const { x, y } = this.selected;
    const current = select.value;
    const poses = source.filter(({ trace }) => trace.path.some(p => p.x === x && p.y === y));
    const keys = poses.map(({ trace }) => `${trace.id}/${trace.mode}`);
    if (select.length !== keys.length + 1 || keys.some((key, i) => select.options[i + 1]?.value !== key)) {
      select.replaceChildren(new Option('Track a journey', ''));
      poses.forEach(({ trace }, i) => select.add(new Option(`${trace.mode === 'walk' ? 'Walk' : 'Bike'} - ${trace.id}`, keys[i])));
      select.value = keys.includes(current) ? current : '';
      if (current && !select.value) this.renderer.trackJourney(null);
    }
    const pose = poses.find(({ trace }) => `${trace.id}/${trace.mode}` === select.value);
    select.disabled = !poses.length;
    if (!pose) {
      detail.textContent = poses.length ? `${poses.length} live journeys use this street.` : 'No live walking or cycling trips here.';
      return;
    }
    const { trace, index, status } = pose;
    detail.textContent = `${trace.purpose} \u00b7 ${trace.originBuildingId} \u2192 ${trace.destinationBuildingId} \u00b7 weight ${Number(trace.travelerWeight.toFixed(2))} \u00b7 ${status} \u00b7 cell ${index + 1}/${trace.path.length}`;
  }

  private renderInspector(): void {
    this.clearStreetTracking();
    this.roadWorksPanel = undefined;
    this.nextRoadWorksEndTick = null;
    if (!this.selected) {
      this.inspector.textContent = 'Pick Inspect (I), then click a cell.';
      return;
    }
    const inspection = inspectCell(this.core, this.selected.x, this.selected.y);
    this.renderInspection(inspection);
    if (this.core.roads.has(this.selected.x, this.selected.y)) {
      const select = document.createElement('select');
      select.setAttribute('aria-label', 'Track walking or cycling journey');
      const detail = document.createElement('p');
      this.streetPanel = { select, detail };
      select.addEventListener('change', () => {
        this.renderer.trackJourney(select.value || null);
        if (this.streetPanel) delete this.streetPanel.source;
        this.updateStreetInspector();
      });
      this.inspector.prepend(select, detail);
      this.updateStreetInspector();
    }
    const parcelId = this.tools.parcelIdAt(this.core, this.selected.x, this.selected.y);
    if (parcelId) {
      this.bindParcelJourney(parcelId);
      const details = document.createElement('section');
      details.dataset.parcelInspection = parcelId;
      details.hidden = true;
      this.inspector.append(details);
    }
    if (parcelId || inspection.kind === 'building') this.bindDevelopmentAuction(this.selected, parcelId ?? undefined);
    if (inspection.transitStopId) this.bindStopJourney(inspection.transitStopId);
    if (inspection.renewals?.length) this.bindFacilityRenewals(inspection.renewals);
    this.bindLandfillDecommission(this.selected.x, this.selected.y);
    this.bindServiceDistricts(this.selected);
    this.bindRoadMaintenance();
    this.bindRoadWorksControls();
    this.bindSignalTimingEditor();
    this.bindCurbRegulationEditor();
    this.bindPrivateCarTurnControls();
    if (inspection.kind === "utility") this.bindAlternatePowerIsolation();
    if (inspection.kind === 'terrain') this.bindTerrainSculptEditor();
    if (inspection.kind === 'building') this.bindMortgageRefinancing(this.selected);
  }

  private bindDevelopmentAuction(cell: CellCoord, parcelId?: string): void {
    const core = this.core;
    const panel = document.createElement('details');
    panel.dataset.testid = 'development-auction';
    const summary = document.createElement('summary');
    summary.textContent = 'Developer competition';
    const body = document.createElement('div');
    panel.append(summary, body);
    panel.addEventListener('toggle', () => {
      if (!panel.open || this.core !== core) return;
      const report = core.developmentAuctionAt(cell.x, cell.y, parcelId);
      body.replaceChildren();
      const line = (value: string) => {
        const p = document.createElement('p');
        p.textContent = value;
        body.append(p);
      };
      if (report?.commitment) {
        line(`Live commitment: ${report.commitment.developerId} · ${report.commitment.definitionId}`);
      }
      if (report?.tick == null) {
        line('No auction evidence yet. Recent bids are not retained after loading.');
        return;
      }
      line(`Last auction: tick ${report.tick} · ${report.bidCount} bids`);
      if (report.tentative) line(`Tentative winner: ${report.tentative.developerId} · ${report.tentative.definitionId}`);
      if (report.outcome) {
        line(`Admission: ${report.outcome.stage} · ${report.outcome.reason.replaceAll('-', ' ')}`);
        if (report.outcome.stage === 'cleared' && !report.commitment)
          line('No current commitment for this auction site.');
      }
      if (report.bids.length) {
        const list = document.createElement('ol');
        for (const bid of report.bids) {
          const row = document.createElement('li');
          row.textContent = `${bid.developerId} · ${bid.definitionId} · expected return ${(bid.expectedReturn * 100).toFixed(1)}% · equity $${Math.round(bid.requiredEquity).toLocaleString('en-US')}`;
          list.append(row);
        }
        body.append(list);
        if (report.bidCount > report.bids.length) line('Showing the first eight ranked bids.');
      }
    });
    this.inspector.append(panel);
  }

  private bindMortgageRefinancing(cell: CellCoord): void {
    const core = this.core;
    if (!core.mortgageRefinancePageAt(cell.x, cell.y, 0, false).total) return;
    const panel = document.createElement('details');
    panel.dataset.testid = 'mortgage-refinance';
    const title = document.createElement('summary');
    title.textContent = 'Mortgage refinance';
    const help = document.createElement('p');
    help.textContent = 'Replace the outstanding balance at a lower rate only when the same or earlier payoff is possible. No cash out or municipal funding.';
    const list = document.createElement('div');
    panel.append(title, help, list);
    const money = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' });
    const amount = (cents: number) => money.format(cents / 100);
    const rate = (partsPerMillion: number) => `${(partsPerMillion / 10_000).toFixed(2)}%`;
    let currentPage = 0;
    const renderPage = (requestedPage: number): void => {
      if (core !== this.core) return;
      const page = core.mortgageRefinancePageAt(cell.x, cell.y, requestedPage, true);
      currentPage = page.page;
      const status = document.createElement('p');
      status.setAttribute('role', 'status');
      status.textContent = page.total
        ? `${page.total.toLocaleString('en-US')} active loans · Page ${page.page + 1} of ${page.pageCount}`
        : 'No active loans remain at this property.';
      list.replaceChildren(status);
      for (const offer of page.quotes) {
        const row = document.createElement('div');
        const current = document.createElement('p');
        current.textContent = `${offer.loanId} · ${amount(offer.balance)} owed · ${rate(offer.currentRate)} · ${amount(offer.currentMonthlyPayment)} per month`;
        row.append(current);
        const terms = document.createElement('p');
        if (!offer.eligible) {
          terms.textContent = offer.reason;
          row.append(terms);
        } else {
          terms.textContent = `Offer: ${rate(offer.newRate)} · ${amount(offer.newMonthlyPayment)} per month · paid off by month ${offer.payoffMonths} · ${amount(offer.interestSaved)} projected interest saved`;
          const action = document.createElement('button');
          action.className = 'action-btn';
          action.type = 'button';
          action.textContent = `Refinance ${offer.loanId}`;
          action.addEventListener('click', () => {
            if (core !== this.core) return;
            const result = core.refinanceMortgageAt(cell.x, cell.y, offer);
            this.flash(result.ok ? 'Mortgage refinanced. No cash out.' : result.reason, result.ok ? 'ok' : 'error');
            this.renderInspector();
            const rendered = this.inspector.querySelector<HTMLDetailsElement>('[data-testid="mortgage-refinance"]');
            if (rendered) {
              rendered.open = true;
              rendered.querySelector('summary')?.focus();
            }
          });
          row.append(terms, action);
        }
        list.append(row);
      }
      if (page.pageCount > 1) {
        for (const [label, delta] of [['Previous loans', -1], ['Next loans', 1]] as const) {
          const button = document.createElement('button');
          button.className = 'action-btn';
          button.type = 'button';
          button.textContent = label;
          const target = page.page + delta;
          button.disabled = target < 0 || target >= page.pageCount;
          button.addEventListener('click', () => {
            renderPage(target);
            const status = list.querySelector<HTMLElement>('[role="status"]');
            status?.setAttribute('tabindex', '-1');
            status?.focus();
          });
          list.append(button);
        }
      }
    };
    panel.addEventListener('toggle', () => {
      if (panel.open) renderPage(currentPage);
    });
    this.inspector.append(panel);
  }

  private bindTerrainSculptEditor(): void {
    if (!this.selected) return;
    const core = this.core;
    const { x, y } = this.selected;
    const previous = this.terrainSculptDraft;
    let draft: TerrainSculptDraft = previous?.core === core && previous.x === x && previous.y === y
      ? previous.draft : { operation: 'raise', amountMeters: '1', radius: '0' };
    this.inspector.insertAdjacentHTML('beforeend', renderTerrainSculptEditor(core, x, y, draft));
    const form = this.inspector.querySelector<HTMLFormElement>('[data-terrain-sculpt-form]');
    const operation = form?.querySelector<HTMLSelectElement>('[data-terrain-field="operation"]');
    const amount = form?.querySelector<HTMLInputElement>('[data-terrain-field="amountMeters"]');
    const radius = form?.querySelector<HTMLInputElement>('[data-terrain-field="radius"]');
    const output = form?.querySelector<HTMLElement>('[data-terrain-quote]');
    const button = form?.querySelector<HTMLButtonElement>('[data-action="apply-terrain-sculpt"]');
    if (!form || !operation || !amount || !radius || !output || !button) return;
    let request = parseTerrainSculptRequest(x, y, draft);
    let quote = request ? core.quoteTerrainSculpt(request) : null;
    const readDraft = (): TerrainSculptDraft => ({ operation: operation.value, amountMeters: amount.value, radius: radius.value });
    const update = () => {
      draft = readDraft();
      this.terrainSculptDraft = { core, x, y, draft };
      request = parseTerrainSculptRequest(x, y, draft);
      quote = request ? core.quoteTerrainSculpt(request) : null;
      output.textContent = terrainSculptQuoteText(quote);
      button.disabled = !quote?.ok || !quote.affordable;
      amount.disabled = draft.operation === 'level';
      amount.required = !amount.disabled;
    };
    form.addEventListener('input', update);
    form.addEventListener('change', update);
    form.addEventListener('submit', (event) => {
      event.preventDefault();
      if (this.core !== core || this.selected?.x !== x || this.selected.y !== y) return;
      const current = readDraft();
      if (current.operation !== draft.operation || current.amountMeters !== draft.amountMeters || current.radius !== draft.radius) {
        update();
        this.flash('Review the updated earthworks quote.', 'error');
        return;
      }
      if (!request || !quote?.ok || !quote.affordable) return;
      try {
        const result = core.sculptTerrain(request, { revision: quote.revision, cost: quote.cost });
        this.flash(result.ok ? `Earthworks applied for $${result.cost.toFixed(2)}.` : result.reason ?? 'Earthworks rejected.', result.ok ? 'ok' : 'error');
      } catch {
        this.flash('Earthworks failed; terrain and funds were restored.', 'error');
      }
      this.renderInspector();
      const next = this.inspector.querySelector<HTMLButtonElement>('[data-action="apply-terrain-sculpt"]');
      if (next && !next.disabled) next.focus();
      else this.inspector.querySelector<HTMLElement>('#terrain-sculpt-heading')?.focus();
    });
  }

  private bindParcelJourney(originId: string): void {
    const form = document.createElement("form");
    form.setAttribute("aria-label", "Parcel journey estimate");
    const title = document.createElement("h4");
    title.textContent = "Estimate a parcel journey";
    const inputs = (["x", "y"] as const).map(axis => {
      const label = document.createElement("label");
      label.className = "field-row";
      const input = document.createElement("input");
      input.type = "number";
      input.required = true;
      input.min = "0";
      input.step = "1";
      input.max = String((axis === "x" ? this.core.terrain.width : this.core.terrain.height) - 1);
      input.dataset.testid = `parcel-journey-${axis}`;
      label.append(`Destination ${axis.toUpperCase()}`, input);
      return { label, input };
    });
    const button = document.createElement("button");
    button.type = "submit";
    button.className = "action-btn";
    button.textContent = "Estimate journey";
    const result = document.createElement("div");
    result.setAttribute("role", "status");
    result.setAttribute("aria-atomic", "true");
    result.dataset.testid = "parcel-journey-result";
    form.addEventListener("submit", event => {
      event.preventDefault();
      const x = Number(inputs[0]?.input.value);
      const y = Number(inputs[1]?.input.value);
      const destination = this.tools.parcelIdAt(this.core, x, y);
      const rows = destination ? inspectParcelJourney(this.core, originId, destination) : ["No parcel at the destination cell."];
      result.replaceChildren(...rows.map(line => {
        const paragraph = document.createElement("p");
        paragraph.textContent = line;
        return paragraph;
      }));
    });
    form.append(title, ...inputs.map(item => item.label), button, result);
    this.inspector.append(form);
  }

  private bindStopJourney(originId: string): void {
    const form = document.createElement("form");
    form.setAttribute("aria-label", "Transit journey estimate");
    const title = document.createElement("h4");
    title.textContent = "Plan a transit journey";
    form.append(title);
    const stops = this.core.transit
      .listStops()
      .filter((stop) => stop.id !== originId);
    if (stops.length === 0) {
      const hint = document.createElement("p");
      hint.textContent = "Place another stop to estimate a journey.";
      form.append(hint);
    } else {
      const selector = document.createElement("select");
      selector.dataset.testid = "stop-journey-destination";
      selector.append(new Option("Choose a destination", ""));
      for (const stop of stops) {
        const label = stop.type === "metro_station" ? "Metro" : "Stop";
        selector.append(new Option(`${label} (${stop.x}, ${stop.y})`, stop.id));
      }
      const label = document.createElement("label");
      label.className = "field-row";
      label.append("Destination", selector);
      const gradeFilter = document.createElement("input");
      gradeFilter.type = "checkbox";
      const gradeLabel = document.createElement("label");
      gradeLabel.className = "field-row";
      gradeLabel.append("Low-gradient stop approaches only", gradeFilter);
      const button = document.createElement("button");
      button.type = "submit";
      button.className = "action-btn";
      button.textContent = "Estimate journey";
      button.disabled = true;
      const result = document.createElement("div");
      result.setAttribute("role", "status");
      result.setAttribute("aria-atomic", "true");
      result.dataset.testid = "stop-journey-result";
      selector.addEventListener("change", () => {
        button.disabled = selector.value === "";
        result.replaceChildren();
      });
      gradeFilter.addEventListener("change", () => result.replaceChildren());
      form.addEventListener("submit", (event) => {
        event.preventDefault();
        if (!selector.value) return;
        const rows = inspectStopJourney(
          this.core,
          originId,
          selector.value,
          gradeFilter.checked,
        ).map((line) => {
          const paragraph = document.createElement("p");
          paragraph.textContent = line;
          return paragraph;
        });
        result.replaceChildren(...rows);
      });
      form.append(label, gradeLabel, button, result);
    }
    const interchangeButton = document.createElement("button");
    interchangeButton.type = "button";
    interchangeButton.className = "action-btn ghost";
    interchangeButton.textContent = "Check intermodal transfers";
    const interchangeResult = document.createElement("div");
    interchangeResult.setAttribute("role", "status");
    interchangeResult.dataset.testid = "intermodal-transfer-result";
    interchangeButton.addEventListener("click", () => {
      interchangeResult.replaceChildren(...intermodalTransferText(this.core, originId).map((line) => {
        const paragraph = document.createElement("p");
        paragraph.textContent = line;
        return paragraph;
      }));
    });
    form.append(interchangeButton, interchangeResult);
    this.inspector.append(form);
  }

  private bindServiceDistricts(cell: CellCoord): void {
    const core = this.core;
    const selectedId = core.serviceDistrictIdAt(cell.x, cell.y);
    if (selectedId === null) return;
    const details = document.createElement("details");
    details.dataset.testid = "service-districts";
    const summary = document.createElement("summary");
    summary.textContent = "Service district comparison";
    const label = document.createElement("label");
    label.className = "field-row";
    const selector = document.createElement("select");
    selector.dataset.testid = "service-district-select";
    label.append("Reported district", selector);
    const refresh = document.createElement("button");
    refresh.type = "button";
    refresh.className = "action-btn";
    refresh.textContent = "Refresh district report";
    const output = document.createElement("div");
    output.dataset.testid = "service-district-report";
    output.setAttribute("role", "status");
    output.setAttribute("aria-atomic", "true");
    const procurement = document.createElement("section");
    procurement.dataset.testid = "service-procurement";
    procurement.setAttribute("aria-label", "Capital procurement planning");
    const citywide = document.createElement("input");
    citywide.type = "checkbox";
    const scope = document.createElement("label");
    scope.append(citywide, " Include all districts");
    const queueOutput = document.createElement("div");
    const heading = document.createElement("h4");
    heading.textContent = "Capital procurement planning";
    procurement.append(heading, scope, queueOutput);
    const renderProcurement = (): void => {
      if (this.core !== core) return;
      const { total, items } = core.serviceProcurementQueue(citywide.checked ? undefined : selector.value);
      const meta = document.createElement("p");
      meta.setAttribute("role", "status");
      meta.textContent = total === 0
        ? "No assets currently eligible for renewal."
        : `Showing ${items.length} of ${total} eligible assets · Tick ${core.clock.tick}. Quotes are individual; no funds are reserved.`;
      const rows = document.createElement("ul");
      for (const { facility, label: facilityLabel, quote, operationalBenefit } of items) {
        const item = document.createElement("li");
        const inspect = document.createElement("button");
        inspect.type = "button";
        inspect.className = "action-btn";
        const kind = quote.asset === "building" ? "building overhaul" : "fleet replacement";
        inspect.textContent = `Inspect ${facilityLabel} (${facility.x}, ${facility.y})`;
        inspect.addEventListener("click", () => {
          if (this.core !== core || core.services.getAt(facility.x, facility.y)?.id !== facility.id) return;
          this.selectTool("inspect");
          this.selected = { x: facility.x, y: facility.y };
          this.focusMapCell(facility.x, facility.y, true);
          this.renderInspector();
          this.inspector.tabIndex = -1;
          this.inspector.focus();
        });
        const impact = document.createElement("p");
        const { before, after } = quote;
        const benefitText = operationalBenefit
          ? `Modeled capacity ${before.effectiveCapacity.toFixed(1)} → ${after.effectiveCapacity.toFixed(1)}; crewed vehicles ${before.vehiclesInService} → ${after.vehiclesInService}${after.vehiclesInService > 0 ? `; turnaround ${before.recoveryTicks} → ${after.recoveryTicks} ticks` : ""}.`
          : "No immediate modeled operating gain at current staffing and condition.";
        impact.textContent =
          `${kind} · ${quote.condition.toFixed(1)}% condition · ${quote.cost.toLocaleString("en-US", { style: "currency", currency: "USD" })} · ${quote.affordable ? "Affordable individually" : "Insufficient current funds"}. ${benefitText}`;
        item.append(impact, inspect);
        rows.append(item);
      }
      queueOutput.replaceChildren(meta, rows);
    };
    citywide.addEventListener("change", renderProcurement);
    let reports: ReturnType<SimulationCore["serviceDistrictReports"]> = [];
    let reportTick = core.clock.tick;
    const render = (): void => {
      renderProcurement();
      const report = reports.find((row) => row.districtId === selector.value);
      if (!report) {
        output.textContent = "No district report available.";
        return;
      }
      const index = reports.indexOf(report);
      const title = document.createElement("h4");
      title.textContent = `District ${index + 1} · tick ${reportTick.toLocaleString("en-US")}`;
      output.replaceChildren(
        title,
        ...describeServiceDistrict(report).map((line) => {
          const paragraph = document.createElement("p");
          paragraph.textContent = line;
          return paragraph;
        }),
      );
    };
    const getSnapshot = (): void => {
      if (this.core !== core) return;
      const selection = selector.value || selectedId;
      reports = core.serviceDistrictReports();
      reportTick = core.clock.tick;
      selector.replaceChildren(
        ...reports.map(
          (row, index) =>
            new Option(
              `District ${index + 1}${row.districtId === selectedId ? " (selected tile)" : ""}`,
              row.districtId,
            ),
        ),
      );
      selector.value = reports.some((row) => row.districtId === selection)
        ? selection
        : selectedId;
      render();
    };
    selector.addEventListener("change", render);
    refresh.addEventListener("click", getSnapshot);
    details.addEventListener("toggle", () => {
      if (details.open) getSnapshot();
    });
    details.append(summary, label, refresh, output, procurement);
    this.inspector.append(details);
  }

  private bindLandfillDecommission(x: number, y: number): void {
    const core = this.core;
    const site = core.services.getAt(x, y);
    if (site?.type !== 'landfill') return;
    const readiness = core.landfillDecommissionReadiness(site.id);
    const section = document.createElement('section');
    section.setAttribute('aria-label', 'Landfill decommission');
    const detail = document.createElement('p');
    detail.id = 'landfill-decommission-status';
    detail.textContent = readiness.reason ?? 'Empty site. Another reachable staffed landfill can replace its throughput.';
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'action-btn';
    button.dataset.testid = 'decommission-landfill';
    button.textContent = 'Decommission empty landfill';
    button.disabled = !readiness.ok;
    button.setAttribute('aria-describedby', detail.id);
    button.addEventListener('click', () => {
      if (core !== this.core) return;
      const result = core.decommissionEmptyLandfill(site.id);
      this.flash(result.ok ? 'Empty landfill decommissioned.' : result.reason ?? 'Cannot decommission landfill.', result.ok ? 'ok' : 'error');
      this.renderInspector();
      this.inspector.setAttribute('tabindex', '-1');
      this.inspector.focus();
    });
    section.append(detail, button);
    this.inspector.append(section);
  }

  private bindFacilityRenewals(quotes: readonly ServiceRenewalQuote[]): void {
    const core = this.core;
    const section = document.createElement('section');
    section.className = 'facility-renewal-editor';
    const title = document.createElement('h4');
    title.id = 'facility-renewal-heading';
    title.tabIndex = -1;
    title.textContent = 'Capital renewal';
    section.setAttribute('aria-labelledby', title.id);
    section.append(title);
    const money = (cost: number): string => cost.toLocaleString('en-US', {
      style: 'currency', currency: 'USD',
      minimumFractionDigits: Number.isInteger(cost) ? 0 : 2,
    });
    for (const quote of quotes) {
      const building = quote.asset === 'building';
      const action = building ? 'Overhaul building' : 'Replace fleet';
      const description = document.createElement('p');
      description.id = `service-renewal-${quote.asset}-detail`;
      if (!quote.eligible) {
        description.textContent = `${action}: available at ${quote.threshold}% condition or below.`;
        section.append(description);
        continue;
      }
      const {before, after} = quote;
      const effect = building
        ? `Effective capacity ${before.effectiveCapacity.toFixed(1)} → ${after.effectiveCapacity.toFixed(1)}.`
        : `Crewed vehicles ${before.vehiclesInService} → ${after.vehiclesInService}.`;
      const recovery = before.recoveryTicks !== after.recoveryTicks
        ? ` Future restocking: ${before.recoveryTicks} → ${after.recoveryTicks} ticks.` : '';
      description.textContent = `${effect}${recovery}${quote.affordable ? '' : ' Insufficient funds.'}`;
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'plate-btn';
      button.dataset.testid = `service-renewal-${quote.asset}`;
      button.setAttribute('aria-describedby', description.id);
      button.textContent = `${action} for ${money(quote.cost)}`;
      button.disabled = !quote.affordable;
      button.addEventListener('click', () => {
        if (core !== this.core) return;
        const result = core.renewServiceFacilityAsset(quote);
        const message = result.ok
          ? `${building ? 'Building overhauled' : 'Fleet replaced'} for ${money(result.cost)}.`
          : result.reason === 'quote changed'
            ? 'Renewal quote changed. Review the updated terms.'
            : `Renewal unavailable: ${result.reason}.`;
        this.flash(message, result.ok ? 'ok' : 'error');
        this.renderInspector();
        const replacement = this.inspector.querySelector<HTMLButtonElement>(`[data-testid="service-renewal-${quote.asset}"]`);
        (replacement && !replacement.disabled ? replacement : this.inspector.querySelector<HTMLElement>('#facility-renewal-heading'))?.focus();
      });
      section.append(description, button);
    }
    this.inspector.append(section);
  }

  /** The button commits only the amount shown in the inspector. */
  private bindRoadMaintenance(): void {
    if (!this.selected) return;
    const { x, y } = this.selected;
    const core = this.core;
    const quote = core.pavementMaintenanceAt(x, y);
    if (!quote || quote.cost === 0) return;
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'plate-btn';
    button.dataset.testid = 'resurface-road';
    button.textContent = `Resurface for $${quote.cost.toLocaleString()}`;
    button.addEventListener('click', () => {
      if (core !== this.core || core.pavementMaintenanceAt(x, y)?.cost !== quote.cost) {
        this.flash('Road maintenance price changed. Review the new quote.', 'error');
        this.renderInspector();
        return;
      }
      const result = core.resurfaceRoadAt(x, y);
      this.flash(result.ok ? `Pavement resurfaced for $${result.cost.toLocaleString()}.` : result.reason ?? 'Road resurfacing rejected.', result.ok ? 'ok' : 'error');
      this.renderInspector();
    });
    this.inspector.append(button);
  }

  private roadWorksPanel: HTMLElement | undefined;
  private nextRoadWorksEndTick: number | null = null;

  private bindRoadWorksControls(preferredFocus?: string): void {
    const prior = this.roadWorksPanel;
    const focused = document.activeElement;
    const focusId = preferredFocus ?? (focused instanceof HTMLButtonElement &&
      prior?.contains(focused) ? focused.dataset.workZoneSegment : undefined);
    const insertion = prior?.nextSibling ?? null;
    const previousDuration = prior?.querySelector("select")?.value ?? "30";
    prior?.remove();
    this.roadWorksPanel = undefined;
    this.nextRoadWorksEndTick = null;
    if (!this.selected) return;
    const { x, y } = this.selected;
    const core = this.core;
    const links = core.roadWorksAt(x, y);
    if (!links.length) return;
    const panel = document.createElement("section");
    panel.dataset.testid = "road-work-zones";
    panel.setAttribute("aria-label", "Temporary road works");
    const heading = document.createElement("h4");
    heading.textContent = "Temporary road works";
    const details = document.createElement("p");
    const remaining = Math.round(ROAD_WORK_ZONE.capacityMultiplier * 100);
    details.textContent = `Keeps ${remaining}% of approach capacity and adds ${ROAD_WORK_ZONE.traversalPenaltyTicks} ticks to the link cost. Roads remain open. No charge.`;
    const durationLabel = document.createElement("label");
    durationLabel.textContent = "Work zone duration";
    const duration = document.createElement("select");
    for (const value of [ROAD_WORK_ZONE.minimumTicks, 30, 60, ROAD_WORK_ZONE.maximumTicks])
      duration.add(new Option(`${value} simulation ticks`, String(value)));
    duration.value = previousDuration;
    durationLabel.append(duration);
    panel.append(heading, details, durationLabel);
    const gateway = core.economyDomain.trade.getGateway(`gateway:${x}:${y}`);
    const allowance = gateway ? core.gatewayImportWorkAllowance(gateway) : null;
    if (allowance !== null) {
      const shock = document.createElement("p");
      shock.textContent = `Supply shock: road works limit new imports to ${allowance} units per booking pass. Existing deliveries are unchanged.`;
      panel.append(shock);
      this.nextRoadWorksEndTick = core.transportation3R.nextRoadWorksExpiry(core.clock.tick);
    }

    for (const link of links) {
      const row = document.createElement("div");
      const status = document.createElement("p");
      status.textContent = `Toward (${link.x}, ${link.y}): ${link.endTick === null ? "no work zone" : `active until tick ${link.endTick}`}`;
      const action = document.createElement("button");
      action.type = "button";
      action.className = "plate-btn";
      action.dataset.workZoneSegment = link.segmentId;
      action.textContent = `${link.endTick === null ? "Start work" : "Clear work"} toward (${link.x}, ${link.y})`;
      action.addEventListener("click", () => {
        if (core !== this.core) return;
        const result = core.setRoadWorksAt(
          x, y, link.segmentId, link.endTick === null ? Number(duration.value) : null,
        );
        this.flash(result.ok ? (link.endTick === null ? "Temporary work zone started." : "Temporary work zone cleared.")
          : result.reason ?? "Could not change work zone.", result.ok ? "ok" : "error");
        this.bindRoadWorksControls(link.segmentId);
      });
      if (link.endTick !== null)
        this.nextRoadWorksEndTick = Math.min(this.nextRoadWorksEndTick ?? link.endTick, link.endTick);
      const preview = document.createElement("button");
      preview.type = "button";
      preview.className = "plate-btn";
      preview.textContent = `Preview closure toward (${link.x}, ${link.y})`;
      const outcome = document.createElement("p");
      outcome.setAttribute("role", "status");
      preview.addEventListener("click", () => {
        if (core !== this.core || this.selected?.x !== x || this.selected.y !== y) return;
        const result = core.previewRoadClosureAt(x, y, link.segmentId);
        if (!result) {
          outcome.textContent = "This road link is no longer available.";
          return;
        }
        const labels = result.directions.map((direction) => {
          switch (direction.status) {
            case "alternate": return `${direction.hops} road links by alternate path`;
            case "no-alternate": return "no alternate road path";
            case "already-blocked": return "direct road direction already unavailable";
            case "incomplete": return "unknown (search limit reached)";
          }
        });
        outcome.textContent = `Road topology at tick ${result.tick}, excluding turn rules and travel time. Outbound: ${labels[0]}. Inbound: ${labels[1]}.`;
      });
      row.append(status, action, preview, outcome);
      panel.append(row);
    }
    this.roadWorksPanel = panel;
    if (insertion?.parentNode === this.inspector) this.inspector.insertBefore(panel, insertion);
    else this.inspector.append(panel);
    if (focusId) Array.from(panel.querySelectorAll("button")).find((element) =>
      element.dataset.workZoneSegment === focusId)?.focus();
  }

  /** Appends the signal-timing editor (signal junctions only) and wires its buttons to the typed core command. */
  private bindSignalTimingEditor(): void {
    if (!this.selected) return;
    const editor = renderSignalTimingEditor(this.core, this.selected.x, this.selected.y);
    if (!editor) return;
    this.inspector.insertAdjacentHTML('beforeend', editor);
    this.inspector.querySelector<HTMLButtonElement>('[data-action="apply-signal-timing"]')
      ?.addEventListener('click', () => this.applySignalTimingEditor());
    this.inspector.querySelector<HTMLButtonElement>('[data-action="reset-signal-timing"]')
      ?.addEventListener('click', () => this.resetSignalTimingEditor());
  }

  private applySignalTimingEditor(): void {
    if (!this.selected) return;
    const read = (field: SignalTimingField): string =>
      this.inspector.querySelector<HTMLInputElement>(`[data-signal-timing-field="${field}"]`)?.value ?? '';
    const result = applySignalTimingDraft(this.core, this.selected.x, this.selected.y, {
      cycleTicks: read('cycleTicks'),
      horizontalThroughTicks: read('horizontalThroughTicks'),
      horizontalLeftTicks: read('horizontalLeftTicks'),
      verticalThroughTicks: read('verticalThroughTicks'),
      verticalLeftTicks: read('verticalLeftTicks'),
      phaseOffsetTicks: read('phaseOffsetTicks'),
    });
    this.flash(result.ok ? 'Signal timing applied.' : result.reason ?? 'Signal timing rejected.', result.ok ? 'ok' : 'error');
    this.renderInspector();
  }

  private resetSignalTimingEditor(): void {
    if (!this.selected) return;
    const result = resetSignalTimingDraft(this.core, this.selected.x, this.selected.y);
    this.flash(result.ok ? 'Signal timing reset to default.' : result.reason ?? 'Signal timing reset failed.', result.ok ? 'ok' : 'error');
    this.renderInspector();
  }

  private bindAlternatePowerIsolation(): void {
    const selected = this.selected;
    if (!selected) return;
    const view = this.core.utilities.alternatePowerIsolationAt(selected.x, selected.y);
    if (!view) return;
    const panel = document.createElement("section");
    panel.setAttribute("aria-label", "Alternate power feeder");
    const status = document.createElement("p");
    status.textContent = view.isolated
      ? "Alternate export isolated. Primary generation is unchanged."
      : view.alternateCount > 0
        ? "Alternate export enabled. Isolating it may interrupt service on independent feeders at the next utility pass."
        : "No alternate feeder frontage.";
    panel.append(status);
    if (view.isolated || view.alternateCount > 0) {
      const control = document.createElement("button");
      control.type = "button";
      control.className = "action-btn";
      control.dataset.testid = "alternate-feeder-toggle";
      control.textContent = view.isolated ? "Reconnect alternate export" : "Isolate alternate export";
      control.addEventListener("click", () => {
        const result = this.core.setAlternatePowerIsolationAt(selected.x, selected.y, !view.isolated);
        if (!result.ok) {
          this.flash(result.reason ?? "Feeder switch rejected.", "error");
          return;
        }
        this.flash("Feeder setting changed. Supply updates on the next utility pass.", "ok");
        this.renderInspector();
        this.inspector.querySelector<HTMLButtonElement>('[data-testid="alternate-feeder-toggle"]')?.focus();
      });
      panel.append(control);
    }
    this.inspector.append(panel);
  }

  private bindPrivateCarTurnControls(): void {
    const selected = this.selected;
    if (!selected) return;
    const turns = this.core.privateCarLeftTurnsAt(selected.x, selected.y);
    if (!turns.length) return;
    const panel = document.createElement("section");
    panel.setAttribute("aria-label", "Private-car left turns");
    panel.dataset.testid = "private-car-left-turn-controls";
    const title = document.createElement("h4");
    title.textContent = "Private-car left turns";
    const detail = document.createElement("p");
    detail.textContent =
      "Restrictions apply to newly planned car trips. Vehicles already en route and other modes are unchanged.";
    panel.append(title, detail);
    for (const turn of turns) {
      const label = document.createElement("label");
      label.className = "field-row";
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = turn.banned;
      input.dataset.turnId = turn.id;
      const description = document.createTextNode(
        ` Ban left from ${turn.from} to ${turn.to}`,
      );
      label.append(input, description);
      panel.append(label);
      input.addEventListener("change", () => {
        const result = this.core.setPrivateCarLeftTurnAt(
          selected.x,
          selected.y,
          turn.id,
          input.checked,
        );
        if (!result.ok) {
          input.checked = turn.banned;
          this.flash(result.reason ?? "Turn restriction rejected.", "error");
          return;
        }
        this.flash(
          input.checked ? "Left turn restricted." : "Left turn restored.",
          "ok",
        );
        this.renderInspector();
        Array.from(
          this.inspector.querySelectorAll<HTMLInputElement>(
            "input[data-turn-id]",
          ),
        )
          .find((control) => control.dataset.turnId === turn.id)
          ?.focus();
      });
    }
    this.inspector.append(panel);
  }

  /** Appends the curb-regulation editor and connects it to the typed core command. */
  private bindCurbRegulationEditor(): void {
    if (!this.selected) return;
    const editor = renderCurbRegulationEditor(this.core, this.selected.x, this.selected.y);
    if (!editor) return;
    this.inspector.insertAdjacentHTML('beforeend', editor);
    this.inspector.querySelector<HTMLButtonElement>('[data-action="apply-curb-regulation"]')
      ?.addEventListener('click', () => this.applyCurbRegulationEditor());
    this.inspector.querySelector<HTMLButtonElement>('[data-action="reset-curb-regulation"]')
      ?.addEventListener('click', () => this.resetCurbRegulationEditor());
  }

  private applyCurbRegulationEditor(): void {
    if (!this.selected) return;
    const draft = this.inspector.querySelector<HTMLSelectElement>('[data-curb-regulation-field="regulation"]')?.value ?? '';
    const result = applyCurbRegulationDraft(this.core, this.selected.x, this.selected.y, draft);
    this.flash(result.ok ? 'Curb regulation applied.' : result.reason ?? 'Curb regulation rejected.', result.ok ? 'ok' : 'error');
    this.renderInspector();
  }

  private resetCurbRegulationEditor(): void {
    if (!this.selected) return;
    const result = resetCurbRegulationDraft(this.core, this.selected.x, this.selected.y);
    this.flash(result.ok ? 'Curb regulation reset to default.' : result.reason ?? 'Curb regulation reset failed.', result.ok ? 'ok' : 'error');
    this.renderInspector();
  }

  private renderDebug(): void {
    const pathfinding = this.root.querySelector<HTMLElement>('[data-debug="pathfinding"]');
    const traffic = this.root.querySelector<HTMLElement>('[data-debug="traffic"]');
    const routing = this.core.transportation3R.dynamicRouting.diagnostics;
    if (pathfinding) pathfinding.textContent = `Routes: ${routing.requests} · cache ${routing.cacheHits}/${routing.requests} · cost epoch ${this.core.transportation3R.dynamicRouting.costEpoch}`;
    if (traffic) traffic.textContent = `Edges ${this.core.transportationGraph.edges.length} · active ${this.core.traffic.activeVehicles.length} · completed ${this.core.traffic.completedTrips} · failed ${this.core.traffic.failedTrips}`;
  }

  private updateOverlayLegend(): void {
    this.landfillLegendInput = this.serviceOverlayMode === 'landfill-readiness'
      ? { core: this.core, tickGroup: Math.floor(this.core.clock.tick / 10), revision: this.core.services.revision }
      : undefined;
    const labels: Record<TrafficOverlayMode, string> = {
      none: 'Overlay off.',
      congestion: 'Congestion: numeric road delay, 0% free-flow → 100% severe.',
      speed: 'Speed: actual cells/second; lower is slower.',
      volume: 'Volume: weighted vehicles currently on each edge.',
      bottlenecks: 'Bottlenecks: highest congestion × traffic-volume edges.',
    };
    this.overlayLegend.textContent = this.economyOverlayMode !== 'none' ? mapEconomyOverlay(this.core, this.economyOverlayMode).legend
      : this.transitOverlayMode !== 'none' ? mapTransitOverlay(this.core, this.transitOverlayMode).legend
      : this.serviceOverlayMode !== 'none' ? mapServiceOverlay(this.core, this.serviceOverlayMode).legend
      : labels[this.overlayMode];
  }

  private renderServiceAlerts(): void {
    const waiting = this.core.serviceDispatch.listJobs().filter((job) => job.status === 'waiting').length;
    const conditions: Array<[string, boolean, string]> = [
      ['waiting-jobs', waiting > 0, `${waiting} public-service call${waiting === 1 ? '' : 's'} waiting for dispatch.`],
      ['school-overcrowding', this.core.educationSnapshot.overcrowdedStudents > 0, `${this.core.educationSnapshot.overcrowdedStudents} students lack effective school seats.`],
      ['service-quality', this.core.neighborhoodSnapshot.citywideServiceQuality < 0.55, `Service quality is ${Math.round(this.core.neighborhoodSnapshot.citywideServiceQuality * 100)}%; inspect the service overlay for the weakest department.`],
      ['waste-backlog', this.core.garbageSnapshot.backlog > 25, `Waste backlog is ${this.core.garbageSnapshot.backlog.toFixed(0)}; add collection/processing capacity or improve access.`],
      ['transit-crowding', this.core.mobilitySnapshot.crowding > 0.9, `Transit crowding is ${Math.round(this.core.mobilitySnapshot.crowding * 100)}%; increase fleet or reduce headways.`],
      ['transit-fleet-short', this.transitUnitShortfall() > 0, `Transit lines are ${this.transitUnitShortfall()} vehicles short: the contract operator is full, so build a bus depot or rail yard.`],
      ['transit-reliability', this.core.transit.listLines().length > 0 && this.core.mobilitySnapshot.reliability < 0.6, `Transit reliability is ${Math.round(this.core.mobilitySnapshot.reliability * 100)}%; inspect delayed lines and road congestion.`],
    ];
    for (const [key, active] of conditions) if (!active) this.activeAlertKeys.delete(key);
    // Background warnings wait for player feedback and previous warnings to finish.
    // Mark an alert as announced only when we actually display it.
    if (this.notification.classList.contains('visible')) return;
    const next = conditions.find(([key, active]) => active && !this.activeAlertKeys.has(key));
    if (!next) return;
    this.activeAlertKeys.add(next[0]);
    this.flash(next[2], 'error');
  }

  private updateSpeedButtons(): void {
    this.root.querySelectorAll<HTMLElement>('[data-speed]').forEach((button) => button.classList.toggle('active', Number(button.dataset.speed) === this.core.clock.speed));
  }

  private async save(): Promise<void> {
    if (this.simulationPausedAfterFailure) {
      this.flash('Save was kept unchanged. Use Load to recover from the simulation error.', 'error');
      return;
    }
    const json = JSON.stringify(serializeCore(this.core));
    const tick = this.core.clock.tick;
    const sequence = ++this.saveSequence;
    this.fallbackSave = json;
    this.sessionOnlySave = true;
    try {
      const payload = await encodeBrowserCitySave(json);
      if (sequence !== this.saveSequence) return;
      if (payload.startsWith(GZIP_SAVE_PREFIX)) {
        // Keep any existing plain save readable by older builds.
        localStorage.setItem(COMPRESSED_STORAGE_KEY, payload);
      } else {
        localStorage.setItem(STORAGE_KEY, payload);
        localStorage.removeItem(COMPRESSED_STORAGE_KEY);
      }
      this.sessionOnlySave = false;
      this.flash(formatSavedMessage(tick), 'ok');
    } catch {
      if (sequence === this.saveSequence) this.flash('Browser storage could not save the city. This copy is available until you close or reload the game.', 'error');
    }
  }

  private setTerrainDraft(draft: TerrainRasterDraft | null, message: string): void {
    this.terrainImportDraft = draft;
    this.required<HTMLElement>("[data-terrain-import-status]").textContent = message;
    this.required<HTMLButtonElement>('[data-action="start-imported-city"]').disabled = draft === null;
  }

  private async readTerrainRaster(file: File | undefined): Promise<void> {
    const sequence = ++this.terrainImportSequence;
    this.setTerrainDraft(null, file ? "Checking the local raster…" : "");
    if (!file) return;
    try {
      if (file.size > TERRAIN_RASTER_MAX_BYTES) throw new Error("Terrain raster exceeds the 1 MiB size limit.");
      const text = await file.text();
      if (sequence !== this.terrainImportSequence) return;
      const draft = parseTerrainRaster(text);
      this.setTerrainDraft(
        draft,
        `${draft.width} × ${draft.height} cells at ${draft.metersPerCell} m per cell · ${draft.waterCells} water cells. Ready to start a new city.`,
      );
    } catch (error) {
      if (sequence === this.terrainImportSequence)
        this.setTerrainDraft(null, error instanceof Error ? error.message : "Could not read the terrain raster.");
    }
  }

  private startImportedCity(): void {
    const draft = this.terrainImportDraft;
    if (draft === null) return;
    try {
      const candidate = new SimulationCore({
        seed: draft.seed,
        startingFunds: 250_000,
        scenarioWorld: draft.scenario,
      });
      const terrain = candidate.terrain;
      let connectedBoundary = false;
      for (let x = 0; x < terrain.width && !connectedBoundary; x++)
        connectedBoundary = terrain.isBuildable(x, 0) || terrain.isBuildable(x, terrain.height - 1);
      for (let y = 0; y < terrain.height && !connectedBoundary; y++)
        connectedBoundary = terrain.isBuildable(0, y) || terrain.isBuildable(terrain.width - 1, y);
      if (!connectedBoundary)
        throw new Error("Terrain needs at least one buildable edge cell to add a regional road.");
      candidate.clock.setSpeed(0);
      // Cancel a concurrently decoding existing save without changing its data.
      this.loadSequence++;
      this.activateCity(candidate);
      this.refreshActivatedCity();
      this.setTerrainDraft(null, "Imported city started. Your previous save was not replaced.");
      this.flash("Imported city started, paused. Connect a road at a buildable edge.", "ok");
    } catch (error) {
      this.setTerrainDraft(null, error instanceof Error ? error.message : "Could not start the imported city.");
    }
  }

  private activateCity(candidate: SimulationCore): void {
    this.cancelZone();
    this.cancelRoad();
    this.core = candidate;
    this.nextTraveler.clear();
    this.lastTransitStatusTick = -1;
    this.onPlayerAction?.("city-changed");
    if (this.simulationPausedAfterFailure) this.core.clock.setSpeed(0);
    this.simulationPausedAfterFailure = false;
    this.activeAlertKeys.clear();
    this.tickAccumulator = 0;
    this.nextConnection = 0;
    this.selected = null;
    ++this.terrainImportSequence;
    this.required<HTMLInputElement>("#local-terrain-raster").value = "";
    this.setTerrainDraft(null, "");
    this.centerMap();
  }

  private refreshActivatedCity(): void {
    this.required<HTMLElement>('[data-transit-fare-result]').textContent = 'No snapshot sampled yet.';
    this.required<HTMLElement>("[data-road-access-audit]").replaceChildren();
    this.syncInputsFromCore();
    if (this.required<HTMLDetailsElement>("[data-tax-scenario]").open) this.resetTaxScenario();
    this.renderTransitPanel();
    this.renderEconomyPanel();
    if (this.openDockTab === "budget") {
      this.renderDepotOperatingReserve();
      this.renderRecentCashAudit();
    }
    this.renderInspector();
  }

  private async load(): Promise<void> {
    const sequence = ++this.loadSequence;
    const saveAtStart = this.saveSequence;
    try {
      let json = this.fallbackSave;
      let loadedLegacy = false;
      if (!this.sessionOnlySave) {
        try {
          const current = localStorage.getItem(COMPRESSED_STORAGE_KEY) ?? localStorage.getItem(STORAGE_KEY);
          const legacy = current === null ? localStorage.getItem(LEGACY_STORAGE_KEY) : null;
          if (current !== null) json = current;
          else if (legacy !== null) { json = legacy; loadedLegacy = true; }
        } catch { /* use fallback */ }
      }
      if (!json) throw new Error('No save exists');
      const parsed: unknown = JSON.parse(await decodeBrowserCitySave(json));
      if (sequence !== this.loadSequence || saveAtStart !== this.saveSequence) return;
      const candidate = hydrateCore(parsed);
      this.activateCity(candidate);
      if (loadedLegacy) {
        const migrated = JSON.stringify(serializeCore(this.core));
        this.fallbackSave = migrated;
        try { localStorage.setItem(STORAGE_KEY, migrated); } catch { /* fallback retained */ }
      }
      this.refreshActivatedCity();
      this.flash(formatLoadedMessage(this.core.clock.tick), 'ok');
    } catch (error) {
      if (sequence !== this.loadSequence || saveAtStart !== this.saveSequence) return;
      this.flash(error instanceof Error ? error.message : 'Load failed', 'error');
    }
  }

  private syncInputsFromCore(): void {
    const parkingRate = this.root.querySelector<HTMLSelectElement>('[data-parking-rate]');
    if (parkingRate) parkingRate.value = String(this.core.transportation3R.parking.meterRateMultiplier);
    this.root.querySelectorAll<HTMLInputElement>('[data-tax]').forEach((input) => {
      input.value = String(this.core.taxes.getRate(input.dataset.tax as ZoneType) * 100);
    });
    this.root.querySelectorAll<HTMLInputElement>('[data-service-budget]').forEach((input) => {
      input.value = String(this.core.services.getFunding(input.dataset.serviceBudget as ServiceDepartment));
    });
    this.updateSpeedButtons();
    this.renderTransitPanel();
  }

  /** Major and severe crashes close lanes and pull responders, so tell the player. */
  private announceCrashes(): void {
    const fresh = this.core.transportation3R.incidents.active().filter((incident) => {
      const severity = crashSeverityForIncident(incident);
      return incident.startTick > this.lastAnnouncedCrashTick && (severity === 'major' || severity === 'severe');
    });
    const latest = fresh.at(-1);
    if (!latest) return;
    this.lastAnnouncedCrashTick = Math.max(...fresh.map((incident) => incident.startTick));
    const severity = crashSeverityForIncident(latest);
    this.flash(severity === 'severe' ? 'Severe crash: road closed, responders dispatched' : 'Crash: lanes blocked, responders dispatched', 'error');
  }

  private flash(message: string, kind: 'ok' | 'error'): void {
    this.notification.textContent = message;
    this.notification.dataset.kind = kind;
    this.notification.classList.toggle('visible', false);
    void this.notification.offsetWidth; // restart the slide-in for back-to-back messages
    this.notification.classList.toggle('visible', true);
    window.clearTimeout(this.notificationTimer);
    this.notificationTimer = window.setTimeout(() => this.notification.classList.toggle('visible', false), 2800);
  }

  private required<T extends Element = HTMLElement>(selector: string): T {
    const element = this.root.querySelector<T>(selector);
    if (!element) throw new Error(`Missing UI element: ${selector}`);
    return element;
  }
}

function manhattanPath(start: CellCoord, end: CellCoord): CellCoord[] {
  const cells: CellCoord[] = [];
  const sx = Math.sign(end.x - start.x) || 1;
  for (let x = start.x; x !== end.x; x += sx) cells.push({ x, y: start.y });
  cells.push({ x: end.x, y: start.y });
  const sy = Math.sign(end.y - start.y) || 1;
  for (let y = start.y + sy; sy > 0 ? y <= end.y : y >= end.y; y += sy) cells.push({ x: end.x, y });
  return cells;
}
