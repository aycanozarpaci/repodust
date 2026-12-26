import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import { api } from './api';
import { formatDate, formatNumber, formatSize } from './format';
import { dictionaries } from './i18n';
import { selectedIds } from './selection';
import type {
  Bootstrap, CleanResult, Disk, DockerUsage, Finding, Kind, Lang, Mode, Progress, Project, ScanReport, Settings, Text,
} from './types';

export type View = 'projects' | 'caches' | 'history' | 'settings';

const SYSTEM_LANG: Lang = navigator.language.toLowerCase().startsWith('tr') ? 'tr' : 'en';

const DEFAULTS: Settings = {
  language: null, theme: null, wholeComputer: false, roots: [], exclude: [], mode: 'trash', ageDays: 30,
};

class Store {
  boot = $state.raw<Bootstrap | null>(null);
  settings = $state<Settings>({ ...DEFAULTS });
  disks = $state.raw<Disk[]>([]);
  view = $state<View>('projects');
  phase = $state<'start' | 'scanning' | 'results'>('start');
  notice = $state<string | null>(null);

  progress = $state.raw<Progress | null>(null);
  report = $state.raw<ScanReport | null>(null);
  projects = $state.raw<Project[]>([]);
  hidden = new SvelteSet<Kind>();
  /** Selections the user changed by hand; they stay when the line moves. */
  overrides = new SvelteMap<number, boolean>();

  caches = $state.raw<Finding[] | null>(null);
  cachesLoading = $state(false);
  cacheSelection = new SvelteSet<number>();
  docker = $state.raw<DockerUsage[] | null>(null);

  lang = $derived<Lang>(this.settings.language ?? SYSTEM_LANG);
  t = $derived(dictionaries[this.lang]);
  now = $derived(this.report?.finishedAt ?? Math.floor(Date.now() / 1000));
  selected = $derived(selectedIds(this.projects, this.now, this.settings.ageDays, this.hidden, this.overrides));

  size = (bytes: number) => formatSize(bytes, this.lang);
  number = (n: number) => formatNumber(n, this.lang);
  date = (seconds: number) => formatDate(seconds, this.lang);
  text = (t: Text | null | undefined) => t?.[this.lang] ?? '';
  rule = (id: string) => this.boot?.rules[id];
  ecosystem = (id: string) => this.text(this.boot?.ecosystems[id]) || id;

  async load() {
    const boot = await api.bootstrap();
    this.settings = boot.settings;
    // On first launch the known project folders start out selected; the user can remove them.
    if (boot.settings.roots.length === 0 && !boot.settings.wholeComputer) {
      this.settings.roots = [...boot.suggested];
      this.settings.wholeComputer = boot.suggested.length === 0;
    }
    this.disks = boot.disks;
    this.boot = boot;
  }

  async save(change: Partial<Settings> = {}) {
    Object.assign(this.settings, change);
    try {
      await api.saveSettings($state.snapshot(this.settings));
    } catch (e) {
      this.notice = `${this.t.saveFailed}: ${e}`;
    }
  }

  async scan() {
    this.view = 'projects';
    this.phase = 'scanning';
    this.progress = null;
    this.notice = null;
    await this.save();
    try {
      const report = await api.scanProjects((p) => (this.progress = p));
      this.overrides.clear();
      this.report = report;
      this.projects = report.projects;
      this.phase = 'results';
      if (report.cancelled) this.notice = this.t.scanStopped;
    } catch {
      this.phase = this.report ? 'results' : 'start';
      this.notice = this.t.scanFailed;
    }
  }

  async scanCaches() {
    if (this.cachesLoading) return;
    this.cachesLoading = true;
    this.notice = null;
    try {
      // Docker can be slow to answer; the cache list must not wait for it.
      void api.dockerUsage().then((d) => (this.docker = d));
      this.caches = await api.scanCaches();
      this.cacheSelection.clear();
    } catch {
      this.notice = this.t.scanFailed;
    } finally {
      this.cachesLoading = false;
    }
  }

  applyCleaned(result: CleanResult) {
    this.projects = result.projects;
    if (this.caches) this.caches = result.caches;
    this.disks = result.disks;
    const alive = new Set(result.caches.map((f) => f.id));
    for (const id of [...this.cacheSelection]) if (!alive.has(id)) this.cacheSelection.delete(id);
    if (result.historyError) this.notice = `${this.t.historyFailed}: ${result.historyError}`;
  }

  setMode(mode: Mode) {
    void this.save({ mode });
  }

  excludeProject(project: Project) {
    this.projects = this.projects.filter((p) => p !== project);
    void this.save({ exclude: [...this.settings.exclude, project.path] });
  }

  toggleKind(kind: Kind) {
    if (!this.hidden.delete(kind)) this.hidden.add(kind);
  }
}

export const store = new Store();
