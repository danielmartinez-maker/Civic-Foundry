import type { Building } from "../../simulation/buildings/BuildingSystem.ts";
import type { AssetManifestEntry } from "./AssetTypes.ts";

export type ConstructionVisualStage =
  "site" | "foundation" | "structure" | "facade" | "complete";

export function constructionProgress(
  building: Pick<
    Building,
    "status" | "constructionStartedTick" | "completionTick"
  >,
  tick: number,
): number {
  if (building.status === "occupied") return 1;
  const duration = Math.max(
    1,
    building.completionTick - building.constructionStartedTick,
  );
  return Math.max(
    0,
    Math.min(1, (tick - building.constructionStartedTick) / duration),
  );
}

export function constructionStageFor(
  building: Pick<
    Building,
    "status" | "constructionStartedTick" | "completionTick"
  >,
  tick: number,
): ConstructionVisualStage {
  if (building.status === "occupied") return "complete";
  const progress = constructionProgress(building, tick);
  if (progress < 0.15) return "site";
  if (progress < 0.35) return "foundation";
  if (progress < 0.7) return "structure";
  return "facade";
}

export function craneHeight(entry: AssetManifestEntry): number | undefined {
  if (
    entry.category !== "construction" ||
    (entry.constructionStage !== "structure" &&
      entry.constructionStage !== "facade")
  )
    return undefined;
  return entry.intensity === "high"
    ? 140
    : entry.intensity === "medium"
      ? 102
      : undefined;
}

// Source pixels relative to the building anchor. The trolley tracks the Blender jib along +Y.
export function hoistPose(height: number, frame: number) {
  const t = frame % 240;
  const ease = (start: number, duration: number) => {
    const u = Math.max(0, Math.min(1, (t - start) / duration));
    return u * u * (3 - 2 * u);
  };
  const travel = 14 + 38 * (ease(60, 60) - ease(180, 60));
  const drop =
    10 + 38 * (1 - ease(0, 60)) + 16 * (ease(120, 30) - ease(150, 30));
  return { x: 52 - travel, y: -height + travel / 2, drop };
}
