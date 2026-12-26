import { Channel, invoke } from '@tauri-apps/api/core';
import type {
  Bootstrap, CleanProgress, CleanResult, DockerUsage, Finding, HistoryEntry, Mode, Progress, ScanReport, Settings,
} from './types';

function channel<T>(handler: (message: T) => void): Channel<T> {
  const c = new Channel<T>();
  c.onmessage = handler;
  return c;
}

export const api = {
  bootstrap: () => invoke<Bootstrap>('bootstrap'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  scanProjects: (onProgress: (p: Progress) => void) =>
    invoke<ScanReport>('scan_projects', { onProgress: channel(onProgress) }),
  scanCaches: () => invoke<Finding[]>('scan_caches'),
  dockerUsage: () => invoke<DockerUsage[] | null>('docker_usage'),
  cancel: () => invoke<void>('cancel'),
  clean: (ids: number[], mode: Mode, onProgress: (p: CleanProgress) => void) =>
    invoke<CleanResult>('clean_findings', { ids, mode, onProgress: channel(onProgress) }),
  history: () => invoke<HistoryEntry[]>('read_history'),
  pickFolder: () => invoke<string | null>('pick_folder'),
  reveal: (path: string) => invoke<void>('reveal', { path }),
};
