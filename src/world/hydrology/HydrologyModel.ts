import type { TerrainField } from "../terrain/TerrainField.ts";
import type {
  HydrologySample,
  HydrologySnapshot,
  ChannelSegment,
  WatershedRecord,
} from "./HydrologyTypes.ts";
import { DrainageGraph } from "./DrainageGraph.ts";
import { buildWatersheds } from "./WatershedModel.ts";

export type HydrologySurvey = Readonly<{
  watershedId: string;
  nextCell: Readonly<{ x: number; y: number }> | null;
  outlet: Readonly<{ x: number; y: number }>;
  contributingAreaM2: number;
  basinAreaM2: number;
  channelCount: number;
  channelLengthMeters: number;
  downstreamDistanceMeters: number;
}>;

function clamp01(value: number): number {
  return Math.max(0, Math.min(1, value));
}
function validateArray(
  name: string,
  values: readonly number[],
  count: number,
): void {
  if (
    values.length !== count ||
    values.some((value) => !Number.isFinite(value))
  )
    throw new Error(`invalid hydrology ${name}`);
}
function channelProximity(
  width: number,
  height: number,
  channels: readonly ChannelSegment[],
): Uint8Array {
  const proximity = new Uint8Array(width * height);
  for (const channel of channels) {
    for (const endpoint of [channel.fromIndex, channel.toIndex]) {
      const x = endpoint % width;
      const y = Math.floor(endpoint / width);
      for (let dy = -2; dy <= 2; dy++) {
        const targetY = y + dy;
        if (targetY < 0 || targetY >= height) continue;
        for (let dx = -2; dx <= 2; dx++) {
          const targetX = x + dx;
          if (targetX < 0 || targetX >= width) continue;
          const value = 3 - Math.max(Math.abs(dx), Math.abs(dy));
          const index = targetY * width + targetX;
          if (value > proximity[index]!) proximity[index] = value;
        }
      }
    }
  }
  return proximity;
}

export class HydrologyModel {
  readonly width: number;
  readonly height: number;
  private conditionedElevation: readonly number[];
  private receiver: readonly (number | null)[];
  private watershedRecords: readonly WatershedRecord[];
  private channelRecords: readonly ChannelSegment[];
  private accumulation: readonly number[];
  private watershedByCell: readonly string[];
  private susceptibility: readonly number[];

  private constructor(
    snapshot: HydrologySnapshot,
    shareImmutableState = false,
  ) {
    this.width = snapshot.width;
    this.height = snapshot.height;
    this.conditionedElevation = shareImmutableState
      ? snapshot.conditionedElevationMeters
      : Object.freeze(snapshot.conditionedElevationMeters.slice());
    this.receiver = shareImmutableState
      ? snapshot.receiver
      : Object.freeze(snapshot.receiver.slice());
    this.watershedRecords = shareImmutableState
      ? snapshot.watersheds
      : Object.freeze(
          snapshot.watersheds.map((item) => Object.freeze({ ...item })),
        );
    this.channelRecords = shareImmutableState
      ? snapshot.channels
      : Object.freeze(
          snapshot.channels.map((item) => Object.freeze({ ...item })),
        );
    this.accumulation = shareImmutableState
      ? snapshot.flowAccumulation
      : Object.freeze(snapshot.flowAccumulation.slice());
    this.watershedByCell = shareImmutableState
      ? snapshot.watershedIds
      : Object.freeze(snapshot.watershedIds.slice());
    this.susceptibility = shareImmutableState
      ? snapshot.floodSusceptibility
      : Object.freeze(snapshot.floodSusceptibility.slice());
  }

  /** Cache identity follows backing state, including restoration of an older state. */
  get stateIdentity(): object {
    return this.conditionedElevation;
  }
  captureCheckpoint(): HydrologyModel {
    const checkpoint = new HydrologyModel(
      {
        width: this.width,
        height: this.height,
        conditionedElevationMeters: this.conditionedElevation,
        receiver: this.receiver,
        watersheds: this.watershedRecords,
        channels: this.channelRecords,
        flowAccumulation: this.accumulation,
        watershedIds: this.watershedByCell,
        floodSusceptibility: this.susceptibility,
      },
      true,
    );
    Object.freeze(checkpoint);
    return checkpoint;
  }
  replaceStateFrom(candidate: HydrologyModel): void {
    if (candidate.width !== this.width || candidate.height !== this.height)
      throw new Error("hydrology replacement dimensions differ");
    this.conditionedElevation = candidate.conditionedElevation;
    this.receiver = candidate.receiver;
    this.watershedRecords = candidate.watershedRecords;
    this.channelRecords = candidate.channelRecords;
    this.accumulation = candidate.accumulation;
    this.watershedByCell = candidate.watershedByCell;
    this.susceptibility = candidate.susceptibility;
  }
  restoreCheckpoint(checkpoint: HydrologyModel): void {
    this.replaceStateFrom(checkpoint);
  }

  static build(
    terrain: TerrainField,
    conditionedElevation: Float64Array,
  ): HydrologyModel {
    const count = terrain.width * terrain.height;
    if (conditionedElevation.length !== count)
      throw new Error("hydrology elevation dimensions do not match terrain");
    for (const value of conditionedElevation)
      if (!Number.isFinite(value))
        throw new Error("conditioned elevation must be finite");
    const water = new Uint8Array(count);
    for (let y = 0; y < terrain.height; y++)
      for (let x = 0; x < terrain.width; x++)
        if (terrain.getPhysical(x, y).surfaceWater !== "none")
          water[y * terrain.width + x] = 1;
    const graph = DrainageGraph.build(
      terrain.width,
      terrain.height,
      conditionedElevation,
      water,
    );
    const computed = buildWatersheds(graph, terrain.metersPerCell);
    let minElevation = Infinity;
    let maxElevation = -Infinity;
    for (const value of conditionedElevation) {
      minElevation = Math.min(minElevation, value);
      maxElevation = Math.max(maxElevation, value);
    }
    const range = Math.max(1e-9, maxElevation - minElevation);
    let maxAccumulation = 1;
    for (const value of computed.flowAccumulation)
      maxAccumulation = Math.max(maxAccumulation, value);
    const proximity = channelProximity(
      terrain.width,
      terrain.height,
      computed.channels,
    );
    const susceptibility: number[] = [];
    for (let index = 0; index < count; index++) {
      const accumulationFactor =
        Math.log1p(computed.flowAccumulation[index]!) /
        Math.log1p(maxAccumulation);
      const lowlandFactor =
        1 - (conditionedElevation[index]! - minElevation) / range;
      const channelFactor =
        proximity[index] === 3
          ? 1
          : proximity[index] === 2
            ? 0.65
            : proximity[index] === 1
              ? 0.3
              : 0;
      susceptibility.push(
        Number(
          clamp01(
            accumulationFactor * 0.52 +
              lowlandFactor * 0.3 +
              channelFactor * 0.18,
          ).toFixed(6),
        ),
      );
    }
    return new HydrologyModel({
      width: terrain.width,
      height: terrain.height,
      conditionedElevationMeters: Object.freeze(
        Array.from(conditionedElevation),
      ),
      receiver: graph.snapshotReceivers(),
      watersheds: computed.watersheds,
      channels: computed.channels,
      flowAccumulation: computed.flowAccumulation,
      watershedIds: computed.watershedIds,
      floodSusceptibility: Object.freeze(susceptibility),
    });
  }

  sampleAt(x: number, y: number): HydrologySample {
    if (
      !Number.isInteger(x) ||
      !Number.isInteger(y) ||
      x < 0 ||
      y < 0 ||
      x >= this.width ||
      y >= this.height
    )
      throw new Error(`hydrology coordinate out of bounds: ${x},${y}`);
    const index = y * this.width + x;
    return Object.freeze({
      conditionedElevationMeters: this.conditionedElevation[index]!,
      watershedId: this.watershedByCell[index]!,
      flowAccumulation: this.accumulation[index]!,
      floodSusceptibility: this.susceptibility[index]!,
    });
  }
  channels(): readonly ChannelSegment[] {
    return Object.freeze(this.channelRecords.map((item) => ({ ...item })));
  }
  /** Derived from the live receiver graph; malformed legacy topology is unavailable. */
  surveyAt(
    x: number,
    y: number,
    metersPerCell: number,
  ): HydrologySurvey | null {
    if (
      !Number.isInteger(x) ||
      !Number.isInteger(y) ||
      x < 0 ||
      y < 0 ||
      x >= this.width ||
      y >= this.height ||
      !Number.isFinite(metersPerCell) ||
      metersPerCell <= 0
    )
      return null;
    const index = y * this.width + x,
      count = this.width * this.height;
    const id = this.watershedByCell[index];
    const matches = this.watershedRecords.filter((record) => record.id === id);
    const record = matches[0];
    if (
      matches.length !== 1 ||
      !record ||
      !Number.isInteger(record.outletIndex) ||
      record.outletIndex < 0 ||
      record.outletIndex >= count
    )
      return null;
    const basinCells = this.watershedByCell.reduce(
      (total, value) => total + (value === id ? 1 : 0),
      0,
    );
    const contribution = this.accumulation[index];
    if (
      record.memberCount !== basinCells ||
      record.upstreamAreaCells !== basinCells ||
      contribution === undefined ||
      !Number.isSafeInteger(contribution) ||
      contribution < 1 ||
      contribution > basinCells ||
      this.accumulation[record.outletIndex] !== basinCells
    )
      return null;
    const cell = (value: number) =>
      Object.freeze({
        x: value % this.width,
        y: Math.floor(value / this.width),
      });
    const distance = (from: number, to: number) =>
      Math.hypot(
        (to % this.width) - (from % this.width),
        Math.floor(to / this.width) - Math.floor(from / this.width),
      ) * metersPerCell;
    const visited = new Set<number>();
    let current = index,
      downstreamDistanceMeters = 0;
    while (true) {
      if (visited.has(current) || this.watershedByCell[current] !== id)
        return null;
      visited.add(current);
      const next = this.receiver[current];
      if (next === null) break;
      if (
        next === undefined ||
        !Number.isInteger(next) ||
        next < 0 ||
        next >= count ||
        Math.abs((next % this.width) - (current % this.width)) > 1 ||
        Math.abs(
          Math.floor(next / this.width) - Math.floor(current / this.width),
        ) > 1
      )
        return null;
      downstreamDistanceMeters += distance(current, next);
      current = next;
    }
    if (current !== record.outletIndex) return null;
    const channels = this.channelRecords
      .filter((channel) => this.watershedByCell[channel.fromIndex] === id)
      .sort(
        (a, b) =>
          a.fromIndex - b.fromIndex ||
          a.toIndex - b.toIndex ||
          (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
      );
    let channelLengthMeters = 0;
    const fromCells = new Set<number>(),
      channelIds = new Set<string>();
    for (const channel of channels) {
      if (
        fromCells.has(channel.fromIndex) ||
        channelIds.has(channel.id) ||
        this.receiver[channel.fromIndex] !== channel.toIndex ||
        this.watershedByCell[channel.toIndex] !== id ||
        channel.fromIndex === channel.toIndex ||
        Math.abs(
          (channel.fromIndex % this.width) - (channel.toIndex % this.width),
        ) > 1 ||
        Math.abs(
          Math.floor(channel.fromIndex / this.width) -
            Math.floor(channel.toIndex / this.width),
        ) > 1
      )
        return null;
      fromCells.add(channel.fromIndex);
      channelIds.add(channel.id);
      channelLengthMeters += distance(channel.fromIndex, channel.toIndex);
    }
    const cellArea = metersPerCell ** 2;
    if (
      ![
        contribution * cellArea,
        basinCells * cellArea,
        downstreamDistanceMeters,
        channelLengthMeters,
      ].every(Number.isFinite)
    )
      return null;
    const next = this.receiver[index];
    return Object.freeze({
      watershedId: record.id,
      nextCell: next === null || next === undefined ? null : cell(next),
      outlet: cell(record.outletIndex),
      contributingAreaM2: contribution * cellArea,
      basinAreaM2: basinCells * cellArea,
      channelCount: channels.length,
      channelLengthMeters,
      downstreamDistanceMeters,
    });
  }
  watersheds(): readonly WatershedRecord[] {
    return Object.freeze(this.watershedRecords.map((item) => ({ ...item })));
  }
  snapshotAuthoritative(): HydrologySnapshot {
    return Object.freeze({
      width: this.width,
      height: this.height,
      conditionedElevationMeters: Object.freeze(
        this.conditionedElevation.slice(),
      ),
      receiver: Object.freeze(this.receiver.slice()),
      watersheds: this.watersheds(),
      channels: this.channels(),
      flowAccumulation: Object.freeze(this.accumulation.slice()),
      watershedIds: Object.freeze(this.watershedByCell.slice()),
      floodSusceptibility: Object.freeze(this.susceptibility.slice()),
    });
  }
  static restore(snapshot: HydrologySnapshot): HydrologyModel {
    if (
      !Number.isInteger(snapshot.width) ||
      snapshot.width <= 0 ||
      !Number.isInteger(snapshot.height) ||
      snapshot.height <= 0
    )
      throw new Error("invalid hydrology dimensions");
    const count = snapshot.width * snapshot.height;
    validateArray(
      "conditioned elevation",
      snapshot.conditionedElevationMeters,
      count,
    );
    validateArray("flow accumulation", snapshot.flowAccumulation, count);
    validateArray("flood susceptibility", snapshot.floodSusceptibility, count);
    if (
      snapshot.receiver.length !== count ||
      snapshot.watershedIds.length !== count
    )
      throw new Error("invalid hydrology cell arrays");
    for (const receiver of snapshot.receiver)
      if (
        receiver !== null &&
        (!Number.isInteger(receiver) || receiver < 0 || receiver >= count)
      )
        throw new Error("invalid hydrology receiver");
    for (const value of snapshot.floodSusceptibility)
      if (value < 0 || value > 1)
        throw new Error("invalid flood susceptibility");
    return new HydrologyModel(snapshot);
  }
}
