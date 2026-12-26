// English is the reference: other languages must provide the same keys, and the type check enforces it.
import type { Kind, Reason, Safety, Status } from '../types';

export const en = {
  nav: { projects: 'Projects', caches: 'Caches', history: 'History', settings: 'Settings' },
  diskFree: (mount: string, free: string) => `${mount} ${free} free`,

  startTitle: 'Where should we look?',
  startLead: 'RepoDust only reads while scanning. Nothing is removed until you confirm.',
  wholeComputer: 'Whole computer',
  chosenFolders: 'Only folders I choose',
  addFolder: 'Add folder',
  startScan: 'Start scan',
  noFolderYet: 'You have not picked a folder yet.',

  scanning: 'Scanning',
  foldersVisited: (n: string) => `${n} folders visited`,
  foundSoFar: 'found',
  stop: 'Stop',
  rescan: 'Scan again',
  changeFolders: 'Change locations',
  scanFailed: 'Could not start the scan. If another task is running, wait for it to finish.',
  scanStopped: 'The scan was stopped early, so this list may be incomplete.',
  scanSummary: (dirs: string, seconds: string) => `${dirs} folders, ${seconds} s`,
  denied: (n: string) => `${n} folders could not be read because of permissions.`,

  today: 'Today',
  oldest: 'Oldest',
  cutLabel: (age: string) => `Older than ${age}`,
  cutNothing: 'Nothing selected',
  cutHelp: 'Drag the line: projects below it are selected.',
  cutAria: 'Selection line: projects untouched for longer than this are selected',

  search: 'Search projects',
  sortBy: 'Sort by',
  sort: { size: 'Size', age: 'Date', name: 'Name' },
  selectAll: 'Select all',
  nothingFound: 'No leftovers taking up space were found.',
  nothingFoundHint: 'You can add another folder and scan again.',
  noMatch: 'No project matches this search.',
  copies: (n: number) => `+${n} more ${n === 1 ? 'folder' : 'folders'}`,
  restoreWith: 'Restore command',
  officialCommand: 'Official command',
  copy: 'Copy',
  copied: 'Copied',
  reveal: 'Show folder',
  exclude: 'Always skip this project',
  sharedNote: (size: string) => `${size} is shared with other folders and will not be freed.`,
  files: (n: string) => `${n} files`,
  contentsOnly: 'The folder stays, its contents are cleared.',

  selected: 'selected',
  selectionProjects: (folders: number, projects: number) =>
    `${folders} ${folders === 1 ? 'folder' : 'folders'} in ${projects} ${projects === 1 ? 'project' : 'projects'}`,
  selectionCaches: (n: number) => `${n} cache ${n === 1 ? 'folder' : 'folders'}`,
  resetSelection: 'Undo manual changes',
  clearSelection: 'Clear selection',
  selectSafe: 'Select safe ones',
  clean: 'Clean up',

  cachesTitle: 'Machine-wide caches',
  cachesLead: 'Shared by package managers, build tools and editors. Anything removed is downloaded again when needed.',
  cachesLoading: 'Measuring caches',
  cachesEmpty: 'No known developer caches were found.',
  dockerTitle: 'Docker',
  dockerLead: 'RepoDust does not delete Docker data. Copy the command and run it in a terminal.',
  dockerKind: { images: 'Images', containers: 'Containers', volumes: 'Volumes', buildCache: 'Build cache' },
  dockerRow: (free: string, total: string) => `${free} of ${total} can be freed`,
  dockerVolumes: 'Volumes may hold databases, so no command is suggested.',
  dockerWindows: 'On Windows, the Docker disk does not shrink by itself afterwards.',

  dialogTitle: (size: string) => `Remove ${size}`,
  dialogReview: (n: number) => `${n} ${n === 1 ? 'item was' : 'items were'} marked for a closer look:`,
  modeTrash: 'Move to trash',
  modeTrashHint: 'You can restore it. Space is freed when you empty the trash.',
  modePermanent: 'Delete permanently',
  modePermanentHint: 'Space is freed right away. This cannot be undone.',
  cancel: 'Cancel',
  close: 'Close',
  cleaning: 'Cleaning up',
  cleanedTrash: (size: string) => `${size} moved to trash`,
  cleanedPermanent: (size: string) => `${size} freed`,
  cleanedNothing: 'Nothing was removed',
  cleanedSome: (n: number) => `${n} ${n === 1 ? 'folder' : 'folders'} could not be removed:`,
  cleanFailed: 'Could not start the cleanup',
  historyFailed: 'Could not write to history',

  historyTitle: 'History',
  historyTotal: (size: string) => `You have cleaned up ${size} so far.`,
  historyEmpty: 'You have not cleaned anything yet. Past cleanups are listed here.',
  historyItems: (n: number) => `${n} ${n === 1 ? 'folder' : 'folders'}`,

  settingsTitle: 'Settings',
  language: 'Language',
  theme: 'Appearance',
  system: 'Match system',
  light: 'Light',
  dark: 'Dark',
  defaultMode: 'How to remove',
  excluded: 'Skipped folders',
  excludedEmpty: 'No folders are skipped.',
  remove: 'Remove',
  neverTitle: 'Never removed',
  neverItems: [
    'Folders that contain files tracked by git',
    'Source code, config files and lockfiles',
    'System folders and personal folders such as Documents and Desktop',
    'Folders a program is using right now',
  ],
  saveFailed: 'Could not save settings',

  age: (days: number | null) => {
    if (days === null) return 'no date';
    if (days === 0) return 'today';
    if (days === 1) return 'yesterday';
    if (days < 60) return `${days} days ago`;
    if (days < 730) return `${Math.floor(days / 30)} months ago`;
    return `${Math.floor(days / 365)} years ago`;
  },
  olderThan: (days: number) => {
    if (days === 1) return '1 day';
    if (days < 60) return `${days} days`;
    if (days < 730) return `${Math.floor(days / 30)} months`;
    return `${Math.floor(days / 365)} years`;
  },

  kind: { dependencies: 'Packages', build: 'Build output', cache: 'Cache', toolchain: 'Tool versions', dead: 'Unusable' } as Record<Kind, string>,
  safety: { safe: 'Safe', review: 'Look first', protected: 'Protected' } as Record<Safety, string>,

  reason: (r: Reason): string => {
    switch (r.code) {
      case 'trackedByGit': return `Git tracks ${r.files} files in this folder, so it is part of the project.`;
      case 'isRepository': return 'This folder is a git repository of its own.';
      case 'gitUnreadable': return 'Git data could not be read, so this could not be confirmed as safe.';
      case 'notIgnored': return '.gitignore does not cover this folder. It may contain files added by hand.';
      case 'noGit': return 'The project does not use git. Files you put here by hand would be lost.';
      case 'noLockfile': return 'No package list was found. You may not get the same versions back.';
      case 'nestedRepo': return `Contains a separate git repository: ${r.path || '.git'}`;
      case 'deliverable': return `Contains a package ready to ship: ${r.path}`;
      case 'userData': return `Contains a data file: ${r.path}`;
      case 'secret': return `Contains a key or environment file: ${r.path}`;
      case 'foreignFiles': return `Contains something the tool did not create, possibly your own file: ${r.path}`;
      case 'mountInside': return `Another disk or folder is mounted inside; removing this would empty it too: ${r.path}`;
      case 'brokenVenv': return `Broken: the Python it depends on is not on this computer (${r.home}).`;
      case 'missingSource': return `The source folder no longer exists: ${r.path}`;
      case 'missingWorkspace': return `The project folder no longer exists: ${r.path}`;
      case 'orphan': return 'The project that used these packages is gone.';
      case 'openInTool': return 'The project looks open in an editor. Close it first.';
      case 'unreadable': return `${r.entries} entries could not be read, so the size may be too low.`;
      case 'ruleNote': return '';
    }
  },

  status: (s: Status, detail: string | null): string => {
    switch (s) {
      case 'done': return 'Removed';
      case 'partial': return 'Partly removed. The rest is in use, or you lack permission to remove it.';
      case 'inUse': return detail && !detail.includes('os error') ? `${detail} is using it. Close it and try again.` : 'A program is using it. Close it and try again.';
      case 'denied': return 'You do not have permission to remove it.';
      case 'changed': return 'It changed after the scan. Scan again.';
      case 'refused': return 'Protected folder, left alone.';
      case 'missing': return 'Already gone.';
      case 'noTrash': return 'Could not be moved to trash. You can try deleting permanently.';
      case 'failed': return detail ?? 'Unknown error.';
      case 'cancelled': return 'Skipped because you stopped.';
    }
  },
};

export type Dictionary = typeof en;
