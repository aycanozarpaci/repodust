// Pure functions that decide what is selected. Independent of the interface, so they are tested separately.
import type { Finding, Kind, Project } from './types';

export const DAY = 86_400;

/** Days since the project was last touched. Without a date it counts as newest and is not selected automatically. */
export function ageInDays(project: Project, now: number): number | null {
  return project.lastActive === null ? null : Math.max(0, Math.floor((now - project.lastActive) / DAY));
}

export function visibleFindings(project: Project, hidden: ReadonlySet<Kind>): Finding[] {
  return project.findings.filter((f) => !hidden.has(f.kind));
}

/** Safe findings below the cut line, plus whatever the user switched on or off by hand. */
export function selectedIds(
  projects: Project[],
  now: number,
  ageDays: number,
  hidden: ReadonlySet<Kind>,
  overrides: ReadonlyMap<number, boolean>,
): Set<number> {
  const out = new Set<number>();
  for (const project of projects) {
    const age = ageInDays(project, now);
    for (const f of visibleFindings(project, hidden)) {
      if (f.safety === 'protected') continue;
      const automatic = f.safety === 'safe' && age !== null && age >= ageDays;
      if (overrides.get(f.id) ?? automatic) out.add(f.id);
    }
  }
  return out;
}

export function sumSize(findings: Iterable<Finding>): number {
  let total = 0;
  for (const f of findings) total += f.size;
  return total;
}
