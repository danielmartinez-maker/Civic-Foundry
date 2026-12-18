import type { SoilClass, SurfaceWaterClass, TerrainFieldSnapshot, TerrainPhysicalSample, VegetationClass } from './TerrainTypes.ts';

const SOILS = new Set<SoilClass>(['rock','gravel','sand','loam','clay','alluvium','peat','fill_disturbed']);
const VEGETATION = new Set<VegetationClass>(['none','grass','forest','scrub','wetland']);
const WATER = new Set<SurfaceWaterClass>(['none','lake','river','coast']);
const MAX_BUILDABLE_SLOPE = 0.70;

function validDimension(value: number): boolean { return Number.isInteger(value) && Number.isFinite(value) && value > 0; }
function requireFinite(name: string, value: number): void { if (!Number.isFinite(value)) throw new Error(`${name} must be finite`); }
function deriveBuildable(sample: TerrainPhysicalSample): boolean {
  return sample.buildable && sample.surfaceWater === 'none' && sample.slope <= MAX_BUILDABLE_SLOPE;
}
function normalizeSample(sample: TerrainPhysicalSample): TerrainPhysicalSample {
  const numeric: Array<readonly [string, number]> = [
    ['elevationMeters', sample.elevationMeters], ['slope', sample.slope], ['aspectRadians', sample.aspectRadians],
    ['soilDepthMeters', sample.soilDepthMeters], ['bearingCapacityKpa', sample.bearingCapacityKpa],
    ['bedrockDepthMeters', sample.bedrockDepthMeters], ['groundwaterDepthMeters', sample.groundwaterDepthMeters],
    ['contaminationIndex', sample.contaminationIndex], ['landPreparationMultiplier', sample.landPreparationMultiplier],
  ];
  for (const [name, value] of numeric) requireFinite(name, value);
  if (!SOILS.has(sample.soilClass)) throw new Error('invalid soil class');
  if (!VEGETATION.has(sample.vegetationClass)) throw new Error('invalid vegetation class');
  if (!WATER.has(sample.surfaceWater)) throw new Error('invalid surface water class');
  if (sample.slope < 0 || sample.soilDepthMeters < 0 || sample.bearingCapacityKpa <= 0 || sample.bedrockDepthMeters < 0 || sample.groundwaterDepthMeters < 0) throw new Error('invalid terrain physical value');
  if (sample.contaminationIndex < 0 || sample.contaminationIndex > 1) throw new Error('contaminationIndex must be within [0, 1]');
  if (sample.landPreparationMultiplier <= 0) throw new Error('landPreparationMultiplier must be positive');
  return Object.freeze({ ...sample, buildable: deriveBuildable(sample) });
}

export class TerrainField {
  readonly width: number;
  readonly height: number;
  readonly metersPerCell: number;
  private samples: readonly TerrainPhysicalSample[];
  private buildablePermissions: readonly boolean[];

  private constructor(width: number, height: number, metersPerCell: number, samples: readonly TerrainPhysicalSample[], permissions: readonly boolean[]) {
    this.width = width; this.height = height; this.metersPerCell = metersPerCell; this.samples = samples; this.buildablePermissions = permissions;
  }

  static fromSamples(width: number, height: number, metersPerCell: number, samples: readonly TerrainPhysicalSample[], permissions: readonly boolean[] = samples.map(sample => sample.buildable)): TerrainField {
    if (!validDimension(width) || !validDimension(height)) throw new Error('invalid terrain dimensions');
    if (!Number.isFinite(metersPerCell) || metersPerCell <= 0) throw new Error('metersPerCell must be positive and finite');
    if (samples.length !== width * height) throw new Error('terrain sample count does not match dimensions');
    if (permissions.length !== samples.length || Array.from(permissions).some(value => typeof value !== 'boolean')) throw new Error('invalid terrain buildability permissions');
    return new TerrainField(width, height, metersPerCell, Object.freeze(samples.map((sample, index) => normalizeSample({ ...sample, buildable: permissions[index] ?? false }))), Object.freeze([...permissions]));
  }

  inBounds(x: number, y: number): boolean { return Number.isInteger(x) && Number.isInteger(y) && x >= 0 && y >= 0 && x < this.width && y < this.height; }
  getPhysical(x: number, y: number): TerrainPhysicalSample {
    if (!this.inBounds(x,y)) throw new Error(`terrain coordinate out of bounds: ${x},${y}`);
    return this.samples[y * this.width + x]!;
  }
  isBuildable(x: number, y: number): boolean { return this.inBounds(x,y) && this.getPhysical(x,y).buildable; }
  preparationMultiplierAt(x: number, y: number): number { return this.getPhysical(x,y).landPreparationMultiplier; }
  buildabilityPermissionsSnapshot(): readonly boolean[] { return this.buildablePermissions; }
  restoreBuildabilityPermissions(input: unknown): void {
    if (!Array.isArray(input) || input.length !== this.samples.length || Array.from(input).some(value => typeof value !== 'boolean')) throw new Error('invalid terrain buildability permissions');
    const permissions: boolean[] = input.map(value => value === true);
    for (const [index, sample] of this.samples.entries()) if (deriveBuildable({ ...sample, buildable: permissions[index] ?? false }) !== sample.buildable) throw new Error('terrain buildability permissions disagree with physical terrain');
    this.buildablePermissions = Object.freeze(permissions);
  }
  /** Immutable backing references only; persistence snapshots remain isolated data. */
  captureCheckpoint(): TerrainField {
    const checkpoint = new TerrainField(this.width, this.height, this.metersPerCell, this.samples, this.buildablePermissions);
    Object.freeze(checkpoint);
    return checkpoint;
  }
  replaceStateFrom(candidate: TerrainField): void {
    if (candidate.width !== this.width || candidate.height !== this.height || candidate.metersPerCell !== this.metersPerCell) throw new Error('terrain replacement dimensions differ');
    this.samples = candidate.samples;
    this.buildablePermissions = candidate.buildablePermissions;
  }
  restoreCheckpoint(checkpoint: TerrainField): void { this.replaceStateFrom(checkpoint); }
  snapshotAuthoritative(): TerrainFieldSnapshot {
    return Object.freeze({ width:this.width, height:this.height, metersPerCell:this.metersPerCell, samples:Object.freeze(this.samples.map((sample) => ({ ...sample }))) });
  }
  static restore(snapshot: TerrainFieldSnapshot): TerrainField { return TerrainField.fromSamples(snapshot.width, snapshot.height, snapshot.metersPerCell, snapshot.samples); }
}
