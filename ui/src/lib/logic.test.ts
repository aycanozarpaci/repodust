import { describe, expect, it } from 'vitest';
import { formatSize } from './format';
import { DAY, selectedIds } from './selection';
import { ageAtY, buildLayers, cutY, stepAge } from './strata';
import type { Finding, Kind, Project, Safety } from './types';

const NOW = 2_000 * DAY;
let id = 0;

function finding(size: number, safety: Safety = 'safe', kind: Kind = 'build'): Finding {
  return {
    id: ++id, source: 'project', rule: 'r', ecosystem: 'node', kind, safety, reasons: [], label: '', targets: [],
    size, shared: 0, files: 1, modified: null, rebuild: null, official: null, keepDir: false,
  };
}

function project(age: number | null, ...findings: Finding[]): Project {
  return { name: `p${age}`, path: `/p${age}`, isGit: true, lastActive: age === null ? null : NOW - age * DAY, findings };
}

const NONE = new Set<Kind>();

describe('selection', () => {
  it('selects only safe findings older than the threshold', () => {
    const old = finding(1), review = finding(1, 'review'), locked = finding(1, 'protected'), fresh = finding(1), undated = finding(1);
    const projects = [project(90, old, review, locked), project(5, fresh), project(null, undated)];
    expect([...selectedIds(projects, NOW, 30, NONE, new Map())]).toEqual([old.id]);
  });

  it('keeps manual choices when the line moves and never selects protected findings', () => {
    const review = finding(1, 'review'), locked = finding(1, 'protected'), old = finding(1);
    const projects = [project(90, review, locked, old)];
    const manual = new Map([[review.id, true], [locked.id, true], [old.id, false]]);
    expect([...selectedIds(projects, NOW, 30, NONE, manual)]).toEqual([review.id]);
    expect([...selectedIds(projects, NOW, 400, NONE, manual)]).toEqual([review.id]);
  });

  it('leaves hidden kinds out', () => {
    const deps = finding(1, 'safe', 'dependencies'), build = finding(1);
    expect([...selectedIds([project(90, deps, build)], NOW, 30, new Set<Kind>(['dependencies']), new Map())]).toEqual([build.id]);
  });
});

describe('core sample', () => {
  const layers = buildLayers(
    [project(200, finding(600)), project(3, finding(300)), project(40, finding(100)), project(null, finding(50)), project(40, finding(1))],
    NOW, NONE, 400,
  );

  it('gets older from top to bottom, fills the height and keeps small layers visible', () => {
    expect(layers.map((l) => l.age)).toEqual([null, 3, 40, 40, 200]);
    const last = layers.at(-1)!;
    expect(last.y + last.h).toBeCloseTo(400);
    expect(Math.min(...layers.map((l) => l.h))).toBeGreaterThanOrEqual(3);
  });

  it('puts the line right at the threshold and can be reversed', () => {
    for (const age of [3, 40, 200, 201]) expect(ageAtY(layers, cutY(layers, age, 400), 400)).toBe(age);
    expect(cutY(layers, 9999, 400)).toBe(400);
  });

  it('steps between distinct ages with the keyboard and stops at the ends', () => {
    expect(stepAge(layers, 3, 1)).toBe(40);
    expect(stepAge(layers, 200, 1)).toBe(201);
    expect(stepAge(layers, 201, 1)).toBe(201);
    expect(stepAge(layers, 40, -1)).toBe(3);
    expect(stepAge(layers, 3, -1)).toBe(3);
  });

  it('handles an empty scan', () => {
    expect(buildLayers([], NOW, NONE, 400)).toEqual([]);
    expect(ageAtY([], 10, 400)).toBe(1);
  });
});

it('formats sizes for the language', () => {
  expect(formatSize(1536 * 1024 * 1024, 'tr')).toBe('1,5 GB');
  expect(formatSize(1536 * 1024 * 1024, 'en')).toBe('1.5 GB');
  expect(formatSize(350 * 1024 * 1024, 'tr')).toBe('350 MB');
  expect(formatSize(0, 'tr')).toBe('0 B');
});
