import type { Stats } from '@aura/shared';

export function localDateKey(date = new Date()): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

/** Seconds played during the current week (Monday..today, local time). */
export function secondsThisWeek(stats: Stats, now = new Date()): number {
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const weekday = (start.getDay() + 6) % 7; // Monday = 0
  start.setDate(start.getDate() - weekday);
  let total = 0;
  for (let i = 0; i < 7; i += 1) {
    const day = new Date(start);
    day.setDate(start.getDate() + i);
    if (day.getTime() > now.getTime()) break;
    total += stats.daily[localDateKey(day)] ?? 0;
  }
  return total;
}
