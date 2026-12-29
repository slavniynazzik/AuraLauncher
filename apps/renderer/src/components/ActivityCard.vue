<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import AuraIcon from './AuraIcon.vue';
import { formatClock, formatDuration } from '../app/format';
import { isBusy, play, setPage, state, stopGame } from '../app/store';

const now = ref(Date.now());
let timer: ReturnType<typeof setInterval> | null = null;

onMounted(() => {
  timer = setInterval(() => {
    now.value = Date.now();
  }, 1000);
});
onBeforeUnmount(() => {
  if (timer) clearInterval(timer);
});

const status = computed(() => state.launch.status);
const active = computed(() => isBusy());
const running = computed(() => status.value === 'running');

const percent = computed(() => {
  const progress = state.launch.progress;
  if (!progress || progress.total <= 0) return 0;
  return Math.max(0, Math.min(100, Math.round((progress.current / progress.total) * 100)));
});

const elapsed = computed(() => {
  const since = state.launch.runningSince;
  return since ? Math.max(0, Math.floor((now.value - since) / 1000)) : 0;
});

const icon = computed(() => {
  switch (status.value) {
    case 'running':
      return 'gamepad';
    case 'error':
      return 'alert';
    case 'preparing':
    case 'downloading':
    case 'launching':
      return 'download';
    default:
      return 'shield';
  }
});

const title = computed(() => {
  switch (status.value) {
    case 'preparing':
    case 'downloading':
    case 'launching':
      return state.launch.message || 'Подготовка к запуску…';
    case 'running':
      return 'Игра запущена';
    case 'stopping':
      return 'Остановка игры…';
    case 'error':
      return 'Запуск не удался';
    default:
      return 'Клиент готов к запуску';
  }
});

const subtitle = computed(() => {
  const version = state.server?.version ?? state.config.version;
  switch (status.value) {
    case 'running':
      return state.launch.address ?? `AuraCraft · ${version}`;
    case 'error':
      return state.launch.error ?? 'Подробности — в логе запуска';
    case 'preparing':
    case 'downloading':
    case 'launching':
      return state.launch.progress?.label ?? `AuraCraft · ${version}`;
    case 'stopping':
      return 'Завершаем процесс Minecraft…';
    default:
      return `AuraCraft · ${version}`;
  }
});

const rightHint = computed(() => {
  if (running.value) return `В игре ${formatClock(elapsed.value)}`;
  if (status.value === 'downloading') return `${percent.value}%`;
  if (status.value === 'preparing' || status.value === 'launching') return 'Проверка файлов…';
  if (status.value === 'error') return 'Есть ошибка';
  return state.stats.totalSeconds > 0 ? `Наиграно ${formatDuration(state.stats.totalSeconds)}` : 'Файлы проверяются при запуске';
});

function primary(): void {
  if (active.value) void stopGame();
  else void play();
}
</script>

<template>
  <section class="activity" :class="`activity--${status}`">
    <div class="tile" :class="{ spinning: ['preparing', 'downloading', 'launching'].includes(status) }">
      <AuraIcon :name="icon" :size="30" :stroke="1.9" />
    </div>

    <div class="act-info">
      <strong class="info-title">{{ title }}</strong>
      <div class="info-meta">
        <span class="mini-chip">{{ state.mode === 'demo' ? 'Демо-режим' : 'AuraCraft' }}</span>
        <span class="sub" :title="subtitle">{{ subtitle }}</span>
      </div>
    </div>

    <div class="right">
      <div class="right-text">
        <span class="right-main">{{ rightHint }}</span>
        <span v-if="status === 'downloading' && state.launch.progress" class="right-sub">
          {{ state.launch.progress.current }} / {{ state.launch.progress.total }} файлов
        </span>
        <span v-else-if="status === 'idle'" class="right-sub">Java {{ state.config.javaMajor }} · {{ state.settings.memoryMb }} МБ</span>
        <span v-else-if="status === 'error'" class="right-sub">Откройте лог, чтобы узнать причину</span>
        <span v-else-if="status === 'running'" class="right-sub">{{ state.profile?.name ?? 'Игрок' }}</span>
      </div>

      <button v-if="status === 'error'" class="icon-btn" title="Открыть лог" aria-label="Открыть лог" @click="setPage('downloads')">
        <AuraIcon name="news" :size="17" />
      </button>
      <button
        class="round-btn"
        :class="{ stop: active }"
        :disabled="status === 'stopping'"
        :title="active ? 'Остановить' : 'Играть'"
        :aria-label="active ? 'Остановить' : 'Играть'"
        @click="primary"
      >
        <AuraIcon :name="active ? 'stop' : 'play'" :size="18" />
      </button>
    </div>

    <div v-if="status === 'downloading' || status === 'preparing' || status === 'launching'" class="progress">
      <span :style="{ width: `${percent}%` }" />
    </div>
  </section>
</template>

<style scoped>
.activity {
  position: relative;
  display: flex;
  align-items: center;
  gap: 16px;
  min-height: 108px;
  padding: 16px 20px 16px 16px;
  border-radius: 26px;
  background:
    radial-gradient(90% 140% at 0% 0%, rgba(240, 100, 92, 0.28) 0%, transparent 55%),
    linear-gradient(120deg, rgba(112, 44, 60, 0.72) 0%, rgba(64, 24, 36, 0.82) 55%, rgba(48, 17, 28, 0.9) 100%);
  border: 1px solid var(--stroke);
  box-shadow: var(--shadow-card), inset 0 1px 0 rgba(255, 255, 255, 0.06);
  overflow: hidden;
}
.tile {
  flex: none;
  width: 76px;
  height: 76px;
  display: grid;
  place-items: center;
  border-radius: 22px;
  background: var(--grad-cream);
  color: #6a2233;
  box-shadow: 0 16px 30px -16px rgba(20, 4, 10, 0.7), inset 0 1px 0 #fff;
}
.activity--error .tile {
  background: linear-gradient(135deg, #ffd9d2, #ffb3aa);
  color: #8c2434;
}
.activity--running .tile {
  background: linear-gradient(135deg, #c9f6e0, #8fe6bd);
  color: #1f5a45;
}
/* Not ".info": that name is a Vuetify colour utility class (background-color: theme.info !important). */
.act-info {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.info-title {
  font-size: 16.5px;
  line-height: 24px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.info-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  min-height: 26px;
}
.mini-chip {
  flex: none;
  padding: 4px 10px;
  border-radius: 999px;
  background: rgba(255, 233, 226, 0.1);
  border: 1px solid var(--stroke);
  font-size: 10.5px;
  line-height: 16px;
  font-weight: 700;
  color: rgba(255, 236, 230, 0.86);
  white-space: nowrap;
}
.sub {
  min-width: 0;
  font-size: 11.5px;
  font-weight: 500;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.right {
  flex: none;
  display: flex;
  align-items: center;
  gap: 14px;
  max-width: 46%;
}
.right-text {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 8px;
  min-width: 0;
  text-align: right;
}
.right-main {
  font-size: 13px;
  line-height: 24px;
  font-weight: 800;
  color: var(--text);
  white-space: nowrap;
}
.right-sub {
  font-size: 11px;
  line-height: 26px;
  font-weight: 500;
  color: var(--faint);
  white-space: nowrap;
  max-width: 210px;
  overflow: hidden;
  text-overflow: ellipsis;
}
.round-btn {
  flex: none;
  width: 44px;
  height: 44px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 50%;
  background: var(--grad-accent);
  color: #fff;
  cursor: pointer;
  /* The play glyph inside the 24×24 icon grid is already optically centred
     (its triangle centroid sits at x = 12); extra padding shifts it right. */
  box-shadow: 0 14px 24px -10px rgba(240, 85, 92, 0.85), inset 0 1px 0 rgba(255, 255, 255, 0.35);
  transition: transform 0.2s var(--ease), filter 0.2s ease;
}
.round-btn:hover:not(:disabled) {
  transform: translateY(-2px) scale(1.04);
  filter: brightness(1.06);
}
.round-btn:active:not(:disabled) {
  transform: scale(0.95);
}
.round-btn.stop {
  background: rgba(255, 233, 226, 0.12);
  color: #ffe2da;
  box-shadow: inset 0 0 0 1px var(--stroke-strong);
}
.round-btn:disabled {
  opacity: 0.55;
  cursor: default;
  transform: none;
}
.progress {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 3px;
  background: rgba(30, 8, 16, 0.35);
}
.progress span {
  display: block;
  height: 100%;
  background: linear-gradient(90deg, #ffd7a6, #ff8a6e);
  transition: width 0.35s ease;
  box-shadow: 0 0 12px rgba(255, 154, 110, 0.7);
}
</style>
