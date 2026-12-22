import { describe, expect, it } from 'vitest';
import {
  EMPTY_STATS,
  addPlaySession,
  localDateKey,
  sanitizeStats,
  secondsThisWeek,
} from '../src/main/stats';

describe('localDateKey', () => {
  it('formats the local date as YYYY-MM-DD', () => {
    expect(localDateKey(new Date(2026, 0, 5))).toBe('2026-01-05');
    expect(localDateKey(new Date(2026, 11, 31))).toBe('2026-12-31');
  });
});

describe('sanitizeStats', () => {
  it('falls back to empty stats for garbage input', () => {
    expect(sanitizeStats(null)).toEqual({ ...EMPTY_STATS, daily: {} });
    expect(sanitizeStats('nope')).toEqual({ ...EMPTY_STATS, daily: {} });
    expect(sanitizeStats({ totalSeconds: -5, sessions: Number.NaN, daily: [] })).toEqual({
      totalSeconds: 0,
      sessions: 0,
      daily: {},
    });
  });

  it('keeps valid entries and drops invalid daily keys', () => {
    const stats = sanitizeStats({
      totalSeconds: 3700.6,
      sessions: 2.4,
      daily: { '2026-12-20': 120.4, '2026-12-21': -1, bad: 10, '2026-13-01': 5, '2026-12-19': 42.6 },
    });
    expect(stats).toEqual({
      totalSeconds: 3701,
      sessions: 2,
      daily: { '2026-12-20': 120, '2026-12-19': 43 },
    });
  });
});

describe('addPlaySession', () => {
  it('adds time, increments sessions and does not mutate the input', () => {
    const before = { totalSeconds: 100, sessions: 1, daily: { '2026-12-20': 100 } };
    const after = addPlaySession(before, 30, new Date(2026, 11, 20, 22, 0));
    expect(before).toEqual({ totalSeconds: 100, sessions: 1, daily: { '2026-12-20': 100 } });
    expect(after).toEqual({ totalSeconds: 130, sessions: 2, daily: { '2026-12-20': 130 } });
  });

  it('ignores non-positive durations', () => {
    expect(addPlaySession(EMPTY_STATS, 0)).toBe(EMPTY_STATS);
    expect(addPlaySession(EMPTY_STATS, -10)).toBe(EMPTY_STATS);
  });
});

describe('secondsThisWeek', () => {
  it('sums Monday..today in local time', () => {
    // 2026-12-23 is a Wednesday.
    const now = new Date(2026, 11, 23, 18, 0);
    const stats = {
      totalSeconds: 1000,
      sessions: 3,
      daily: {
        '2026-12-21': 60,
        '2026-12-22': 120,
        '2026-12-23': 240,
        '2026-12-20': 999, // previous Sunday
        '2026-12-24': 999, // future
      },
    };
    expect(secondsThisWeek(stats, now)).toBe(420);
  });

  it('returns 0 with no data', () => {
    expect(secondsThisWeek({ ...EMPTY_STATS, daily: {} }, new Date(2026, 11, 23))).toBe(0);
  });
});
