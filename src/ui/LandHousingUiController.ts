import type { GameApp } from '../app/GameApp.ts';
import { mapLandHousingOverlay, type LandHousingOverlayMode, type LandHousingOverlaySnapshot } from '../rendering/LandHousingOverlayLayer.ts';
import { DevelopmentPolicyPanel } from './DevelopmentPolicyPanel.ts';
import { LandHousingPanel, HouseholdsPeoplePanel, RealEstateFinancePanel, collectHouseholdsPeople, collectRealEstateFinance, captureHousingComparison, renderHousingComparison, type HousingComparison } from './LandHousingPanel.ts';

const EXISTING_OVERLAY_SELECTORS = ['#overlay', '#service-overlay', '#transit-overlay', '#economy-overlay', '#urban-fabric-overlay'] as const;

function sameKey(
  previous: readonly unknown[],
  current: readonly unknown[],
): boolean {
  return (
    previous.length === current.length &&
    previous.every((value, index) => value === current[index])
  );
}

export class LandHousingUiController {
  private readonly panel: HTMLElement;
  private readonly peoplePanel: HTMLElement;
  private readonly financePanel: HTMLElement;
  private readonly policyHost: HTMLElement;
  private readonly comparisonOutput: HTMLElement;
  private readonly comparisonStatus: HTMLElement;
  private readonly pinBaseline: HTMLButtonElement;
  private readonly clearBaseline: HTMLButtonElement;
  private housingBaseline: { core: GameApp['core']; sample: HousingComparison } | null = null;
  private readonly select: HTMLSelectElement;
  private readonly overlayCanvas: HTMLCanvasElement;
  private readonly overlayContext: CanvasRenderingContext2D;
  private readonly worldCanvas: HTMLCanvasElement;
  private readonly legend: HTMLElement;
  private readonly panelRenderer = new LandHousingPanel();
  private readonly peopleRenderer = new HouseholdsPeoplePanel();
  private readonly financeRenderer = new RealEstateFinancePanel();
  private readonly policyRenderer = new DevelopmentPolicyPanel();
  private mode: LandHousingOverlayMode = 'none';
  private synchronizing = false;
  private lastPanelBucket = -1;
  private lastCore: GameApp['core'] | null = null;

  private dataKey: readonly unknown[] = [];
  private viewKey: readonly unknown[] = [];
  private overlaySnapshot: LandHousingOverlaySnapshot | null = null;

  constructor(private readonly app: GameApp, private readonly root: HTMLElement) {
    const layersHost = this.required<HTMLElement>('[data-dock-host="layers"]');
    const row = document.createElement('label');
    row.className = 'layer-row';
    row.dataset.landHousingSection = '';
    row.innerHTML = `<span>Housing</span>
      <select data-testid="land-housing-overlay" aria-label="Land and housing overlay">
        <option value="none">Off</option>
        <option value="affordability">Housing affordability</option>
        <option value="occupancy">Residential occupancy</option>
        <option value="tenure">Owner / renter tenure</option>
        <option value="relocation-pressure">Relocation pressure</option>
        <option value="redevelopment-pressure">Redevelopment pressure</option>
      </select>`;
    layersHost.append(row);
    const housingHost = this.required<HTMLElement>('[data-dock-host="housing"]');
    housingHost.innerHTML = `<div data-testid="land-housing-panel" class="economy-summary"></div>
      <section class="economy-summary" aria-label="Housing comparison">
        <h3>Housing comparison</h3>
        <button type="button" data-testid="pin-housing-baseline">Pin baseline</button>
        <button type="button" data-testid="clear-housing-baseline" disabled>Clear baseline</button>
        <p role="status" data-testid="housing-comparison-status">Pin a baseline to compare changes in this city.</p>
        <div data-testid="housing-comparison"></div>
      </section>
      <div data-testid="households-people-panel" class="economy-summary"></div>
      <div data-testid="real-estate-finance-panel" class="economy-summary"></div>
      <div data-policy-host></div>`;
    this.panel = this.required('[data-testid="land-housing-panel"]');
    this.comparisonOutput = this.required('[data-testid="housing-comparison"]');
    this.comparisonStatus = this.required('[data-testid="housing-comparison-status"]');
    this.pinBaseline = this.required('[data-testid="pin-housing-baseline"]');
    this.clearBaseline = this.required('[data-testid="clear-housing-baseline"]');
    this.pinBaseline.addEventListener('click', () => {
      const core = this.app.core;
      const sample = captureHousingComparison(core.clock.tick, core.housingRelocationSnapshot);
      this.housingBaseline = { core, sample };
      this.comparisonStatus.textContent = `Baseline pinned at tick ${sample.tick}. This comparison is kept for this city session only.`;
      this.pinBaseline.textContent = 'Replace baseline';
      this.clearBaseline.disabled = false;
      this.updateComparison();
    });
    this.clearBaseline.addEventListener('click', () => {
      this.resetComparison('Baseline cleared. Pin another baseline to compare changes.');
      this.pinBaseline.focus();
    });
    this.peoplePanel = this.required('[data-testid="households-people-panel"]');
    this.financePanel = this.required('[data-testid="real-estate-finance-panel"]');
    this.policyHost = this.required('[data-policy-host]');
    this.select = this.required<HTMLSelectElement>('[data-testid="land-housing-overlay"]');
    this.legend = this.required('#overlay-legend');
    this.worldCanvas = this.required<HTMLCanvasElement>('#world');

    const canvasWrap = this.worldCanvas.parentElement;
    if (!canvasWrap?.classList.contains('canvas-wrap')) throw new Error('Missing canvas wrapper');
    this.overlayCanvas = document.createElement('canvas');
    this.overlayCanvas.dataset.testid = 'land-housing-overlay-canvas';
    this.overlayCanvas.setAttribute('aria-hidden', 'true');
    Object.assign(this.overlayCanvas.style, {
      position: 'absolute',
      inset: '0',
      width: '100%',
      height: '100%',
      pointerEvents: 'none',
    });
    const hint = canvasWrap.querySelector('.canvas-hint');
    canvasWrap.insertBefore(this.overlayCanvas, hint);
    const context = this.overlayCanvas.getContext('2d');
    if (!context) throw new Error('Canvas 2D is unavailable for land/housing overlay');
    this.overlayContext = context;

    this.policyHost.innerHTML = this.policyRenderer.render(this.app.core.developmentPolicySnapshot);
    this.bindOverlayControls();
    this.bindPolicyControls();
    this.renderPanel();
    this.lastCore = this.app.core;
    this.lastPanelBucket = Math.floor(this.app.core.clock.tick / 10);
    this.renderOverlay();
    requestAnimationFrame(() => this.frame());
  }

  renderPanel(): void {
    this.panel.innerHTML = this.panelRenderer.render(
      this.app.core.landHousingMarketSnapshot,
      this.app.core.housingChoiceSnapshot,
      this.app.core.housingTenureSnapshot,
      this.app.core.housingRelocationSnapshot,
      this.app.core.redevelopmentPressureSnapshot,
      this.app.core.redevelopmentExecutionSnapshot,
      { ...this.app.core.realEstate.summary(), units: this.app.core.residentialUnitStock(), owners: this.app.core.realEstate.kindCounts(), markets: this.app.core.propertyMarkets.summary(), mortgages: this.app.core.mortgages.summary(), development: this.app.core.developmentFinance.summary(this.app.core.clock.tick), planning: this.app.core.planning.summary(this.app.core.clock.tick), redevelopment: this.app.core.redevelopmentSafeguards.summary() },
      this.app.core.peopleSummary(),
    );
    const core = this.app.core;
    this.peoplePanel.innerHTML = this.peopleRenderer.render(collectHouseholdsPeople(core));
    this.financePanel.innerHTML = this.financeRenderer.render(collectRealEstateFinance(core));
    this.updateComparison();
  }

  private updateComparison(): void {
    const baseline = this.housingBaseline;
    if (!baseline) return;
    const core = this.app.core;
    if (core !== baseline.core || core.clock.tick < baseline.sample.tick) {
      this.resetComparison('Baseline cleared after loading a city. Pin a new baseline to compare changes.');
      return;
    }
    const current = captureHousingComparison(core.clock.tick, core.housingRelocationSnapshot);
    this.comparisonOutput.innerHTML = renderHousingComparison(baseline.sample, current);
  }

  private resetComparison(message: string): void {
    this.housingBaseline = null;
    this.comparisonOutput.replaceChildren();
    this.comparisonStatus.textContent = message;
    this.pinBaseline.textContent = 'Pin baseline';
    this.clearBaseline.disabled = true;
  }

  renderOverlay(): void {
    const core = this.app.core;
    const renderer = this.app.renderer;
    const rect = this.worldCanvas.getBoundingClientRect();
    const dpr = Math.max(1, window.devicePixelRatio || 1);
    const origin =
      this.mode === "none" ? null : renderer.worldToCanvas(0, 0, core);
    const viewKey = [
      rect.width,
      rect.height,
      dpr,
      renderer.zoom,
      renderer.quarterTurns,
      origin?.x,
      origin?.y,
    ];
    const dataKey =
      this.mode === "none"
        ? ["none"]
        : this.mode === "redevelopment-pressure"
          ? [
              core,
              this.mode,
              core.buildings.legacyRevision,
              core.redevelopmentPressureSnapshot,
            ]
          : [
              core,
              this.mode,
              core.buildings.legacyRevision,
              core.housingChoiceSnapshot,
              core.housingRelocationSnapshot,
            ];
    const dataChanged = !sameKey(this.dataKey, dataKey);
    if (!dataChanged && sameKey(this.viewKey, viewKey)) return;

    this.viewKey = viewKey;
    this.dataKey = dataKey;
    if (dataChanged)
      this.overlaySnapshot =
        this.mode === "none" ? null : mapLandHousingOverlay(core, this.mode);
    this.resizeOverlay(rect.width, rect.height, dpr);
    this.overlayContext.clearRect(0, 0, rect.width, rect.height);
    if (!this.overlaySnapshot) return;

    const tileWidth = renderer.tileWidth;
    const tileHeight = renderer.tileHeight;
    const fontSize = Math.max(8, tileWidth * 0.14);
    for (const item of this.overlaySnapshot.cells) {
      const center = renderer.worldToCanvas(item.x, item.y, core);
      // Include the label/stroke margin as well as the diamond so text near
      // the viewport edge is not dropped before the browser can clip it.
      const halfWidth = Math.max(
        tileWidth / 2,
        tileWidth >= 40 ? (fontSize * item.label.length) / 2 + 2 : 0,
      );
      const halfHeight = Math.max(
        tileHeight / 2,
        tileWidth >= 40 ? fontSize + 2 : 0,
      );
      if (
        center.x + halfWidth < 0 ||
        center.x - halfWidth > rect.width ||
        center.y + halfHeight < 0 ||
        center.y - halfHeight > rect.height
      )
        continue;
      const polygon = renderer.tilePolygon(item.x, item.y, core);
      const normalized = Math.max(0, Math.min(1, item.value));
      const hue =
        this.mode === "affordability"
          ? Math.round(normalized * 120)
          : this.mode === "occupancy"
            ? Math.round(210 - normalized * 170)
            : this.mode === "tenure"
              ? Math.round(215 + normalized * 65)
              : Math.round(45 - normalized * 45);
      const insetPolygon = polygon.map((point) => ({
        x: center.x + (point.x - center.x) * 0.92,
        y: center.y + (point.y - center.y) * 0.92,
      }));

      this.overlayContext.save();
      this.overlayContext.fillStyle = `hsla(${hue}, 82%, 52%, ${0.2 + normalized * 0.42})`;
      this.overlayContext.beginPath();
      this.overlayContext.moveTo(insetPolygon[0]!.x, insetPolygon[0]!.y);
      for (let i = 1; i < insetPolygon.length; i += 1)
        this.overlayContext.lineTo(insetPolygon[i]!.x, insetPolygon[i]!.y);
      this.overlayContext.closePath();
      this.overlayContext.fill();
      if (tileWidth >= 40) {
        this.overlayContext.fillStyle = "#ffffff";
        this.overlayContext.strokeStyle = "rgba(0,0,0,.72)";
        this.overlayContext.lineWidth = 2;
        this.overlayContext.font = `700 ${fontSize}px system-ui`;
        this.overlayContext.textAlign = "center";
        this.overlayContext.textBaseline = "middle";
        this.overlayContext.strokeText(item.label, center.x, center.y);
        this.overlayContext.fillText(item.label, center.x, center.y);
      }
      this.overlayContext.restore();
    }
  }

  private bindPolicyControls(): void {
    this.required<HTMLButtonElement>('[data-action="apply-development-policy"]').addEventListener('click', () => {
      const status = this.required<HTMLElement>('[data-policy-status]');
      try {
        const controls = this.root.querySelectorAll<HTMLInputElement>('[data-testid="development-policy-controls"] input');
        for (const input of Array.from(controls)) {
          if (!Number.isFinite(input.valueAsNumber)) {
            status.textContent = 'A number is required for every development policy field.';
            input.focus();
            return;
          }
          if (!input.checkValidity()) {
            status.textContent = input.validationMessage;
            input.focus();
            return;
          }
        }
        const state = this.app.core.setDevelopmentPolicy({
          densityBonus: Number(this.required<HTMLSelectElement>('[data-policy="densityBonus"]').value) as 0 | 1,
          affordableHousingShare: Number(this.required<HTMLInputElement>('[data-policy="affordableHousingShare"]').value) / 100,
          developmentFeeRate: Number(this.required<HTMLInputElement>('[data-policy="developmentFeeRate"]').value) / 100,
          permittingCostReduction: Number(this.required<HTMLInputElement>('[data-policy="permittingCostReduction"]').value) / 100,
          redevelopmentAffordableFloor: Number(this.required<HTMLInputElement>('[data-policy="redevelopmentAffordableFloor"]').value) / 100,
          lowerIncomeRelocationProtection: Number(this.required<HTMLInputElement>('[data-policy="lowerIncomeRelocationProtection"]').value) / 100,
        });
        this.syncPolicyControls();
        this.renderPanel();
        this.renderOverlay();
        status.textContent = `Policy applied: ${Math.round(state.affordableHousingShare * 100)}% affordable share · ${Math.round(state.redevelopmentAffordableFloor * 100)}% redevelopment floor · ${Math.round(state.lowerIncomeRelocationProtection * 100)}% lower-income relocation protection.`;
      } catch (error) {
        status.textContent = error instanceof Error ? error.message : 'Policy update failed.';
      }
    });
  }

  private syncPolicyControls(): void {
    const state = this.app.core.developmentPolicySnapshot;
    this.required<HTMLSelectElement>('[data-policy="densityBonus"]').value = String(state.densityBonus);
    this.required<HTMLInputElement>('[data-policy="affordableHousingShare"]').value = String(Math.round(state.affordableHousingShare * 100));
    this.required<HTMLInputElement>('[data-policy="developmentFeeRate"]').value = String(Math.round(state.developmentFeeRate * 100));
    this.required<HTMLInputElement>('[data-policy="permittingCostReduction"]').value = String(Math.round(state.permittingCostReduction * 100));
    this.required<HTMLInputElement>('[data-policy="redevelopmentAffordableFloor"]').value = String(Math.round(state.redevelopmentAffordableFloor * 100));
    this.required<HTMLInputElement>('[data-policy="lowerIncomeRelocationProtection"]').value = String(Math.round(state.lowerIncomeRelocationProtection * 100));
  }

  private bindOverlayControls(): void {
    this.select.addEventListener('change', () => {
      this.mode = this.select.value as LandHousingOverlayMode;
      if (this.mode !== 'none') {
        this.synchronizing = true;
        for (const selector of EXISTING_OVERLAY_SELECTORS) {
          const control = this.required<HTMLSelectElement>(selector);
          if (control.value === 'none') continue;
          control.value = 'none';
          control.dispatchEvent(new Event('change', { bubbles: true }));
        }
        this.synchronizing = false;
      }
      this.legend.textContent = mapLandHousingOverlay(this.app.core, this.mode).legend;
      this.renderOverlay();
    });

    for (const selector of EXISTING_OVERLAY_SELECTORS) {
      this.required<HTMLSelectElement>(selector).addEventListener('change', (event) => {
        if (this.synchronizing) return;
        const control = event.currentTarget as HTMLSelectElement;
        if (control.value === 'none' || this.mode === 'none') return;
        this.mode = 'none';
        this.select.value = 'none';
        this.renderOverlay();
      });
    }
  }

  private frame(): void {
    const currentCore = this.app.core;
    const bucket = Math.floor(currentCore.clock.tick / 10);
    if (currentCore !== this.lastCore || bucket !== this.lastPanelBucket) {
      const coreChanged = currentCore !== this.lastCore;
      this.lastCore = currentCore;
      this.lastPanelBucket = bucket;
      this.renderPanel();
      if (coreChanged) this.syncPolicyControls();
    }
    if (this.mode !== 'none') this.renderOverlay();
    requestAnimationFrame(() => this.frame());
  }

  private resizeOverlay(
    cssWidth: number,
    cssHeight: number,
    dpr: number,
  ): void {
    const width = Math.max(1, Math.round(cssWidth * dpr));
    const height = Math.max(1, Math.round(cssHeight * dpr));
    if (
      this.overlayCanvas.width !== width ||
      this.overlayCanvas.height !== height
    ) {
      this.overlayCanvas.width = width;
      this.overlayCanvas.height = height;
    }
    this.overlayContext.setTransform(dpr, 0, 0, dpr, 0, 0);
  }

  private required<T extends Element = HTMLElement>(selector: string): T {
    const element = this.root.querySelector<T>(selector);
    if (!element) throw new Error(`Missing UI element: ${selector}`);
    return element;
  }
}
