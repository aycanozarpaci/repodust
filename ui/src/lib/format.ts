import type { Lang } from './types';

const UNITS = ['B', 'KB', 'MB', 'GB', 'TB'];

export function formatSize(bytes: number, lang: Lang): string {
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit++;
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1;
  return `${value.toLocaleString(lang, { minimumFractionDigits: digits, maximumFractionDigits: digits })} ${UNITS[unit]}`;
}

export const formatNumber = (n: number, lang: Lang) => n.toLocaleString(lang);

export const formatDate = (seconds: number, lang: Lang) =>
  new Date(seconds * 1000).toLocaleString(lang, { dateStyle: 'medium', timeStyle: 'short' });

/** Shortens the middle of a path; its start (disk) and end (folder) stay readable. */
export function shortenPath(path: string, max = 64): string {
  if (path.length <= max) return path;
  const head = Math.floor(max * 0.35);
  return `${path.slice(0, head)}…${path.slice(path.length - (max - head - 1))}`;
}
