import type { Stats } from '@aura/shared';

export const EMPTY_STATS: Stats = { totalSeconds: 0, sessions: 0, daily: {} };

export function localDateKey(date = new Date()): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

/** True for a real calendar date in YYYY-MM-DD form (rejects e.g. 2026-13-01 or 2026-02-30). */
export function isValidDateKey(key: string): boolean {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(key);
  if (!match) return false;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (month < 1 || month > 12 || day < 1 || day > 31) return false;
  const date = new Date(year, month - 1, day);
  return date.getFullYear() === year && date.getMonth() === month - 1 && date.getDate() === day;
}

export function sanitizeStats(value: unknown): Stats {
  if (!value || typeof value !== 'object') return { ...EMPTY_STATS, daily: {} };
  const raw = value as Partial<Stats>;
  const daily: Record<string, number> = {};
  if (raw.daily && typeof raw.daily === 'object') {
    for (const [key, seconds] of Object.entries(raw.daily)) {
      if (isValidDateKey(key) && typeof seconds === 'number' && Number.isFinite(seconds) && seconds > 0) {
        daily[key] = Math.round(seconds);
      }
    }
  }
  return {
    totalSeconds: typeof raw.totalSeconds === 'number' && raw.totalSeconds > 0 ? Math.round(raw.totalSeconds) : 0,
    sessions: typeof raw.sessions === 'number' && raw.sessions > 0 ? Math.round(raw.sessions) : 0,
    daily,
  };
}

/** Adds a finished play session; returns a new Stats object (does not mutate the input). */
export function addPlaySession(stats: Stats, seconds: number, date = new Date()): Stats {
  const safeSeconds = Math.max(0, Math.round(seconds));
  if (safeSeconds <= 0) return stats;
  const key = localDateKey(date);
  return {
    totalSeconds: stats.totalSeconds + safeSeconds,
    sessions: stats.sessions + 1,
    daily: { ...stats.daily, [key]: (stats.daily[key] ?? 0) + safeSeconds },
  };
}

/** Seconds played during the current ISO week (Monday..Sunday, local time). */
export function secondsThisWeek(stats: Stats, now = new Date()): number {
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const weekday = (start.getDay() + 6) % 7; // Monday = 0
  start.setDate(start.getDate() - weekday);
  let total = 0;
  for (let i = 0; i < 7; i += 1) {
    const day = new Date(start);
    day.setDate(start.getDate() + i);
    if (day > now) break;
    total += stats.daily[localDateKey(day)] ?? 0;
  }
  return total;
}
