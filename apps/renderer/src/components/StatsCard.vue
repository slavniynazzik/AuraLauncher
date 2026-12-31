<script setup lang="ts">
import { computed } from 'vue';
import AuraIcon from './AuraIcon.vue';
import { formatHours } from '../app/format';
import { state } from '../app/store';
import { secondsThisWeek } from '../app/stats';

const WEEK_GOAL_SECONDS = 10 * 3600;
const RADIUS = 82;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

const weekSeconds = computed(() => secondsThisWeek(state.stats));
const progress = computed(() => Math.max(0, Math.min(1, weekSeconds.value / WEEK_GOAL_SECONDS)));
const totalHours = computed(() => formatHours(state.stats.totalSeconds));
const dash = computed(() => `${(progress.value * CIRCUMFERENCE).toFixed(2)} ${CIRCUMFERENCE.toFixed(2)}`);
const daysPlayed = computed(() => Object.values(state.stats.daily).filter((s) => s > 0).length);
const weekLabel = computed(() => `${formatHours(weekSeconds.value, 1)} из 10 ч`);

const minis = computed(() => [
  {
    icon: 'flame',
    value: `${formatHours(weekSeconds.value, 1)} ч`,
    label: 'За неделю',
    bg: 'linear-gradient(135deg, #ff9a72, #e6507a)',
    color: '#fff',
  },
  {
    icon: 'gamepad',
    value: String(state.stats.sessions),
    label: 'Забегов',
    bg: 'linear-gradient(135deg, #fff0d2, #f2c14e)',
    color: '#6a3f10',
  },
  {
    icon: 'star',
    value: String(daysPlayed.value),
    label: 'Дней в игре',
    bg: 'linear-gradient(135deg, #b9abff, #8e7bf5)',
    color: '#fff',
  },
]);
</script>

<template>
  <section class="stats-card">
    <div class="ring-wrap">
      <span class="blob b1" />
      <span class="blob b2" />
      <span class="blob b3" />

      <svg class="ring" viewBox="0 0 220 220" aria-hidden="true">
        <defs>
          <linearGradient id="statsRing" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stop-color="#FFB07A" />
            <stop offset="0.45" stop-color="#F0645C" />
            <stop offset="0.78" stop-color="#E6507A" />
            <stop offset="1" stop-color="#9A83F7" />
          </linearGradient>
        </defs>
        <circle cx="110" cy="110" :r="RADIUS" fill="none" stroke="rgba(255,236,230,0.08)" stroke-width="16" />
        <circle
          cx="110"
          cy="110"
          :r="RADIUS"
          fill="none"
          stroke="url(#statsRing)"
          stroke-width="16"
          stroke-linecap="round"
          :stroke-dasharray="dash"
          transform="rotate(-90 110 110)"
          class="arc"
        />
      </svg>

      <div class="center">
        <span>Всего часов</span>
        <div class="value"><strong>{{ totalHours }}</strong><em>ч</em></div>
        <small>за всё время</small>
      </div>
    </div>

    <div class="week">
      <span>Цель недели</span>
      <b>{{ weekLabel }}</b>
    </div>
    <div class="track"><span :style="{ width: `${Math.round(progress * 100)}%` }" /></div>

    <div class="minis">
      <div v-for="m in minis" :key="m.label" class="mini">
        <span class="mini-ico" :style="{ background: m.bg, color: m.color }">
          <AuraIcon :name="m.icon" :size="18" :stroke="2" />
        </span>
        <strong>{{ m.value }}</strong>
        <span class="mini-label">{{ m.label }}</span>
      </div>
    </div>
  </section>
</template>

<style scoped>
.stats-card {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 18px 18px 20px;
  border-radius: 28px;
  background:
    radial-gradient(90% 70% at 50% 0%, rgba(118, 52, 70, 0.6) 0%, transparent 70%),
    linear-gradient(165deg, rgba(80, 32, 46, 0.72), rgba(44, 15, 26, 0.88));
  border: 1px solid var(--stroke);
  box-shadow: var(--shadow-card), inset 0 1px 0 rgba(255, 255, 255, 0.06);
  overflow: hidden;
}
.ring-wrap {
  position: relative;
  width: 214px;
  height: 214px;
  display: grid;
  place-items: center;
}
.ring {
  position: relative;
  z-index: 2;
  width: 100%;
  height: 100%;
  filter: drop-shadow(0 10px 22px rgba(240, 85, 92, 0.25));
}
.arc {
  transition: stroke-dasharray 0.7s var(--ease);
}
.blob {
  position: absolute;
  border-radius: 50%;
  filter: blur(22px);
  opacity: 0.6;
  z-index: 1;
  animation: float 7s ease-in-out infinite;
}
.b1 {
  width: 92px;
  height: 92px;
  background: #f0645c;
  left: 22px;
  top: 38px;
}
.b2 {
  width: 88px;
  height: 88px;
  background: #8e7bf5;
  right: 16px;
  bottom: 28px;
  animation-delay: -2.4s;
}
.b3 {
  width: 74px;
  height: 74px;
  background: #f2c14e;
  right: 34px;
  top: 20px;
  opacity: 0.42;
  animation-delay: -4.2s;
}
@keyframes float {
  0%,
  100% {
    transform: translate3d(0, 0, 0) scale(1);
  }
  50% {
    transform: translate3d(4px, -6px, 0) scale(1.06);
  }
}
.center {
  position: absolute;
  z-index: 3;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1px;
  pointer-events: none;
}
.center span {
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--faint);
}
.center .value {
  display: flex;
  align-items: baseline;
  gap: 4px;
  color: #fff8f2;
}
.center strong {
  font-size: 34px;
  line-height: 1.1;
  font-weight: 800;
  letter-spacing: -0.04em;
  text-shadow: 0 8px 22px rgba(20, 4, 10, 0.45);
}
.center em {
  font-style: normal;
  font-size: 15px;
  font-weight: 700;
  color: var(--muted);
}
.center small {
  font-size: 10.5px;
  font-weight: 500;
  color: var(--faint);
}
.week {
  width: 100%;
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  margin-top: 6px;
  padding: 0 4px;
  font-size: 11.5px;
}
.week span {
  color: var(--faint);
  font-weight: 600;
}
.week b {
  color: var(--text);
  font-weight: 800;
}
.track {
  width: 100%;
  height: 4px;
  margin-top: 7px;
  border-radius: 999px;
  background: rgba(255, 233, 226, 0.08);
  overflow: hidden;
}
.track span {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: linear-gradient(90deg, #ffb07a, #f0645c 55%, #9a83f7);
  transition: width 0.7s var(--ease);
}
.minis {
  width: 100%;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 6px;
  margin-top: 18px;
}
.mini {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 3px;
  text-align: center;
  min-width: 0;
}
.mini-ico {
  width: 46px;
  height: 46px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  margin-bottom: 4px;
  box-shadow: 0 12px 22px -12px rgba(0, 0, 0, 0.65), inset 0 1px 0 rgba(255, 255, 255, 0.35);
}
.mini strong {
  font-size: 14px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: var(--text);
  white-space: nowrap;
}
.mini-label {
  font-size: 10.5px;
  font-weight: 500;
  color: var(--faint);
  white-space: nowrap;
}
</style>
