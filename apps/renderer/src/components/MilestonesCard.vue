<script setup lang="ts">
import { computed } from 'vue';
import AuraIcon from './AuraIcon.vue';
import { state } from '../app/store';

interface Milestone {
  id: string;
  icon: string;
  title: string;
  hint: string;
  done: boolean;
  progress: number;
  tile: string;
  ink: string;
}

const milestones = computed<Milestone[]>(() => {
  const total = state.stats.totalSeconds;
  const five = 5 * 3600;
  const ten = 10 * 3600;

  const make = (base: Omit<Milestone, 'done' | 'progress'>, current: number, goal: number): Milestone => ({
    ...base,
    done: current >= goal,
    progress: Math.max(0, Math.min(1, current / goal)),
  });

  const hoursLeft = (goal: number) => {
    const left = Math.max(0, goal - total);
    const h = Math.floor(left / 3600);
    const m = Math.ceil((left % 3600) / 60);
    return h > 0 ? `Осталось ${h} ч ${m} мин` : `Осталось ${m} мин`;
  };

  return [
    make(
      {
        id: 'first',
        icon: 'play',
        title: 'Первый шаг',
        hint: 'Зайти на сервер впервые',
        tile: 'linear-gradient(135deg, #ff9a72, #e6507a)',
        ink: '#fff',
      },
      state.stats.sessions,
      1,
    ),
    make(
      {
        id: 'five',
        icon: 'clock',
        title: 'Пять часов',
        hint: hoursLeft(five),
        tile: 'linear-gradient(135deg, #ffe9b8, #f2c14e)',
        ink: '#6a3f10',
      },
      total,
      five,
    ),
    make(
      {
        id: 'ten',
        icon: 'crown',
        title: 'Десять часов',
        hint: hoursLeft(ten),
        tile: 'linear-gradient(135deg, #b7a8ff, #8e7bf5)',
        ink: '#fff',
      },
      total,
      ten,
    ),
  ];
});
</script>

<template>
  <div class="milestones">
    <div v-for="m in milestones" :key="m.id" class="ms-row" :class="{ done: m.done }">
      <span class="tile" :style="{ background: m.tile, color: m.ink }">
        <AuraIcon :name="m.done && m.id !== 'first' ? 'check' : m.icon" :size="17" :stroke="2.1" />
        <span v-if="m.done" class="done-dot"><AuraIcon name="check" :size="8" :stroke="3" /></span>
      </span>
      <div class="text">
        <strong>{{ m.title }}</strong>
        <span>{{ m.done ? 'Достижение получено' : m.hint }}</span>
      </div>
      <span class="state">
        <template v-if="m.done"><AuraIcon name="check" :size="15" :stroke="2.4" /></template>
        <template v-else>{{ Math.round(m.progress * 100) }}%</template>
      </span>
    </div>
  </div>
</template>

<style scoped>
.milestones {
  display: flex;
  flex-direction: column;
  gap: 9px;
}
.ms-row {
  display: flex;
  align-items: center;
  gap: 12px;
  height: 66px;
  padding: 0 16px 0 12px;
  border-radius: 21px;
  background: linear-gradient(120deg, rgba(92, 37, 52, 0.6), rgba(55, 20, 32, 0.72));
  border: 1px solid var(--stroke);
  box-shadow: 0 16px 30px -26px rgba(0, 0, 0, 0.8), inset 0 1px 0 rgba(255, 255, 255, 0.04);
  transition: transform 0.24s var(--ease), border-color 0.24s ease, background 0.24s ease;
}
.ms-row:hover {
  transform: translateX(3px);
  border-color: var(--stroke-strong);
  background: linear-gradient(120deg, rgba(105, 43, 59, 0.68), rgba(61, 23, 35, 0.78));
}
.tile {
  position: relative;
  flex: none;
  width: 42px;
  height: 42px;
  display: grid;
  place-items: center;
  border-radius: 14px;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.3), 0 10px 18px -12px rgba(0, 0, 0, 0.6);
}
.ms-row:not(.done) .tile {
  filter: saturate(0.72) brightness(0.86);
  opacity: 0.85;
}
.done-dot {
  position: absolute;
  right: -3px;
  bottom: -3px;
  width: 15px;
  height: 15px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  background: var(--mint);
  color: #143d30;
  border: 2px solid #3a1522;
}
.text {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.text strong {
  font-size: 13.5px;
  font-weight: 800;
  letter-spacing: -0.01em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.text span {
  font-size: 11.5px;
  font-weight: 500;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.state {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 30px;
  height: 26px;
  padding: 0 8px;
  border-radius: 999px;
  background: rgba(255, 233, 226, 0.08);
  color: var(--muted);
  font-size: 11px;
  font-weight: 800;
}
.ms-row.done .state {
  background: rgba(111, 214, 176, 0.16);
  color: var(--mint);
}
</style>
