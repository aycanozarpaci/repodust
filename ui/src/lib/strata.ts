// The core sample: every project is a layer. Today on top, oldest at the bottom; thickness follows size.
import { ageInDays, visibleFindings } from './selection';
import type { Kind, Project } from './types';

export const KINDS: Kind[] = ['dependencies', 'build', 'cache', 'toolchain', 'dead'];

export interface Layer {
  project: Project;
  /** Null when unknown; stays at the very top. */
  age: number | null;
  size: number;
  y: number;
  h: number;
  parts: { kind: Kind; x0: number; x1: number }[];
}

const MIN_THICKNESS = 3;

export function buildLayers(projects: Project[], now: number, hidden: ReadonlySet<Kind>, height: number): Layer[] {
  const rows = projects
    .map((project) => {
      const byKind = new Map<Kind, number>();
      for (const f of visibleFindings(project, hidden)) {
        if (f.safety !== 'protected') byKind.set(f.kind, (byKind.get(f.kind) ?? 0) + f.size);
      }
      const size = [...byKind.values()].reduce((a, b) => a + b, 0);
      return { project, age: ageInDays(project, now), byKind, size };
    })
    .filter((r) => r.size > 0)
    .sort((a, b) => (a.age ?? -1) - (b.age ?? -1) || b.size - a.size);
  if (rows.length === 0 || height <= 0) return [];

  // Small projects get a minimum thickness so they stay visible; the rest of the height is shared by size.
  const floor = Math.min(MIN_THICKNESS, height / rows.length);
  const spare = height - floor * rows.length;
  const total = rows.reduce((a, r) => a + r.size, 0);
  let y = 0;
  return rows.map(({ project, age, byKind, size }) => {
    const h = floor + (spare * size) / total;
    let x = 0;
    const parts = KINDS.filter((k) => byKind.get(k)).map((kind) => {
      const x0 = x;
      x += byKind.get(kind)! / size;
      return { kind, x0, x1: x };
    });
    const layer = { project, age, size, y, h, parts };
    y += h;
    return layer;
  });
}

/** Where the line sits: on top of the first layer past the threshold, or at the bottom when none is. */
export function cutY(layers: Layer[], ageDays: number, height: number): number {
  return layers.find((l) => l.age !== null && l.age >= ageDays)?.y ?? height;
}

/** The threshold when the line is dropped at `y`: the age of the project below the nearest boundary. */
export function ageAtY(layers: Layer[], y: number, height: number): number {
  let best = { distance: Math.abs(y - height), age: oldestAge(layers) + 1 };
  layers.forEach((l, i) => {
    // Layers of the same age are selected together and cannot be cut apart.
    if (l.age === null || layers[i - 1]?.age === l.age) return;
    const distance = Math.abs(y - l.y);
    if (distance < best.distance) best = { distance, age: l.age };
  });
  return best.age;
}

/** For the keyboard: moves the line to the next distinct age. A `direction` of 1 means older. */
export function stepAge(layers: Layer[], current: number, direction: 1 | -1): number {
  const ages = [...new Set(layers.flatMap((l) => (l.age === null ? [] : [l.age])))].sort((a, b) => a - b);
  ages.push(oldestAge(layers) + 1);
  if (direction === 1) return ages.find((a) => a > current) ?? ages.at(-1)!;
  return ages.findLast((a) => a < current) ?? ages[0]!;
}

function oldestAge(layers: Layer[]): number {
  return layers.reduce((max, l) => Math.max(max, l.age ?? 0), 0);
}

/** The slight wave of a layer boundary. Derived from its index so it looks the same on every draw. */
export function boundary(index: number, x: number, amplitude: number): number {
  const phase = index * 2.399;
  return amplitude * (0.65 * Math.sin(x * 0.045 + phase) + 0.35 * Math.sin(x * 0.11 + phase * 1.7));
}
