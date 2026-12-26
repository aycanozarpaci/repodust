// The same fields as crates/core/src/model.rs and src-tauri/src/lib.rs.

export type Lang = 'tr' | 'en';
export type Text = Record<Lang, string>;
export type Kind = 'dependencies' | 'build' | 'cache' | 'toolchain' | 'dead';
export type Safety = 'safe' | 'review' | 'protected';
export type Mode = 'trash' | 'permanent';

export type Reason =
  | { code: 'trackedByGit'; files: number }
  | { code: 'unreadable'; entries: number }
  | { code: 'gitUnreadable'; detail: string }
  | { code: 'foreignFiles' | 'mountInside' | 'nestedRepo' | 'deliverable' | 'userData' | 'secret' | 'missingSource' | 'missingWorkspace'; path: string }
  | { code: 'brokenVenv'; home: string }
  | { code: 'openInTool'; file: string }
  | { code: 'isRepository' | 'notIgnored' | 'noGit' | 'noLockfile' | 'orphan' | 'ruleNote' };

export interface Target {
  path: string;
  size: number;
  shared: number;
  files: number;
}

export interface Finding {
  id: number;
  source: 'project' | 'global';
  rule: string;
  ecosystem: string;
  kind: Kind;
  safety: Safety;
  reasons: Reason[];
  label: string;
  targets: Target[];
  size: number;
  shared: number;
  files: number;
  modified: number | null;
  rebuild: string | null;
  keepDir: boolean;
}

export interface Project {
  name: string;
  path: string;
  isGit: boolean;
  lastActive: number | null;
  findings: Finding[];
}

export interface ScanReport {
  roots: string[];
  projects: Project[];
  dirsVisited: number;
  dirsDenied: number;
  elapsedMs: number;
  finishedAt: number;
  cancelled: boolean;
}

export interface Progress {
  dirs: number;
  found: number;
  bytes: number;
  current: string;
  byKind: Partial<Record<Kind, number>>;
}

export interface Settings {
  language: Lang | null;
  theme: 'light' | 'dark' | null;
  wholeComputer: boolean;
  roots: string[];
  exclude: string[];
  mode: Mode;
  ageDays: number;
}

export interface Disk {
  mount: string;
  name: string;
  total: number;
  free: number;
}

export interface RuleInfo {
  title: Text;
  note: Text | null;
  review: Text | null;
  official: string | null;
}

export interface Bootstrap {
  version: string;
  os: 'windows' | 'macos' | 'linux';
  settings: Settings;
  suggested: string[];
  whole: string[];
  disks: Disk[];
  rules: Record<string, RuleInfo>;
  ecosystems: Record<string, Text>;
}

export type Status =
  | 'done'
  | 'partial'
  | 'inUse'
  | 'denied'
  | 'changed'
  | 'refused'
  | 'missing'
  | 'noTrash'
  | 'failed'
  | 'cancelled';

export interface Outcome {
  id: number;
  rule: string;
  path: string;
  status: Status;
  freed: number;
  detail: string | null;
}

export interface CleanProgress {
  done: number;
  total: number;
  freed: number;
  current: string;
}

export interface CleanResult {
  outcomes: Outcome[];
  projects: Project[];
  caches: Finding[];
  disks: Disk[];
  historyError: string | null;
}

export interface HistoryEntry {
  at: number;
  mode: Mode;
  freed: number;
  items: Outcome[];
}

export interface DockerUsage {
  kind: 'images' | 'containers' | 'volumes' | 'buildCache';
  total: number;
  reclaimable: number;
  command: string | null;
}
