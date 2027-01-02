<script setup lang="ts">
import { computed, nextTick, onMounted, onBeforeUnmount, ref, watch } from 'vue';
import AuraIcon from '../components/AuraIcon.vue';
import { invoke } from '@tauri-apps/api/core';
import { cleanError, showToast, isBusy, play, setPage, state, stopGame } from '../app/store';

const updater = ref('');
const checking = computed(() => !updater.value || updater.value === 'Проверка GitHub…' || updater.value === 'Перезапуск лаунчера…');
const updateReady = computed(() => updater.value.includes('Обновление готово к установке.'));
let timer: ReturnType<typeof setTimeout> | undefined;
let closed = false;
async function checkUpdates(refresh = false) {
  clearTimeout(timer);
  if (refresh) updater.value = 'Проверка GitHub…';
  try {
    updater.value = await invoke<string>('update_status', { refresh });
    if (!closed && updater.value === 'Проверка GitHub…') {
      timer = setTimeout(() => checkUpdates(), 1500);
    }
  } catch (e) { updater.value = cleanError(e); }
}
async function syncPack() {
  try { await invoke('sync_client_files'); }
  catch (e) { showToast(cleanError(e), 'error'); }
}
onMounted(() => checkUpdates());
onBeforeUnmount(() => { closed = true; clearTimeout(timer); });

const logEl = ref<HTMLElement | null>(null);

const status = computed(() => state.launch.status);
const active = computed(() => isBusy());
const guestLocked = computed(() => !state.profile && !active.value);

const percent = computed(() => {
  const progress = state.launch.progress;
  if (!progress || progress.total <= 0) return 0;
  return Math.max(0, Math.min(100, Math.round((progress.current / progress.total) * 100)));
});

const statusIcon = computed(() => {
  if (guestLocked.value) return 'user';
  switch (status.value) {
    case 'preparing':
    case 'downloading':
    case 'launching':
      return 'download';
    case 'running':
      return 'gamepad';
    case 'stopping':
      return 'refresh';
    case 'error':
      return 'alert';
    default:
      return 'shield';
  }
});

const spinning = computed(() => ['preparing', 'downloading', 'launching', 'stopping'].includes(status.value));

const primaryLabel = computed(() => {
  if (guestLocked.value) return 'Войти в аккаунт';
  if (active.value) return status.value === 'running' ? 'Остановить игру' : 'Отменить запуск';
  return status.value === 'error' ? 'Повторить запуск' : 'Запустить игру';
});

const statusTitle = computed(() => {
  if (guestLocked.value) return 'Требуется вход в аккаунт';
  return state.launch.message;
});

const statusSubtitle = computed(() => {
  if (guestLocked.value) return 'Войдите или зарегистрируйтесь на главной, чтобы запустить игру.';
  const progress = state.launch.progress;
  if (progress) {
    const percentPart = progress.total > 0 ? ` · ${percent.value}%` : '';
    return `${progress.label}: ${progress.current} / ${progress.total}${percentPart}`;
  }
  if (status.value === 'running' && state.launch.address) return `Подключение: ${state.launch.address}`;
  return `Версия ${state.server?.version ?? state.config.version} · Java ${state.config.javaMajor} · ${state.settings.memoryMb} МБ памяти`;
});

const steps = [
  'Проверяем сессию и данные сервера',
  'Сверяем моды и ресурспаки с манифестом сервера',
  'Находим или скачиваем Java (Temurin JRE)',
  'Сверяем библиотеки, Fabric Loader, ассеты и клиент по SHA-1',
  'Подключаем authlib-injector, если настроен API',
  'Запускаем Minecraft и подключаемся к серверу',
];

function toggle(): void {
  if (guestLocked.value) {
    setPage('home');
    return;
  }
  if (active.value) void stopGame();
  else void play();
}

function scrollToBottom(): void {
  void nextTick(() => {
    const el = logEl.value;
    if (el) el.scrollTop = el.scrollHeight;
  });
}

function time(ts: number): string {
  return new Date(ts).toLocaleTimeString('ru-RU', { hour12: false });
}

watch(() => state.logs.length, scrollToBottom);
onMounted(scrollToBottom);
</script>

<template>
  <div class="downloads-page">
    <header class="page-head">
      <div>
        <span class="eyebrow">Загрузки</span>
        <h1>Запуск и журнал</h1>
        <p>Здесь видно, что происходит при подготовке к игре, и что пишет сам Minecraft.</p>
      </div>
    </header>

    <section class="status-card" :class="[`st--${status}`, { active }]">
      <div class="status-top">
        <span class="status-ico"><AuraIcon :name="statusIcon" :size="26" :class="{ spin: spinning }" /></span>
        <div class="status-copy">
          <span class="eyebrow">Состояние</span>
          <h2>{{ statusTitle }}</h2>
          <p>{{ statusSubtitle }}</p>
        </div>
        <button class="primary-btn" :class="{ stop: active }" type="button" :disabled="status === 'stopping'" @click="toggle">
          <AuraIcon :name="guestLocked ? 'user' : active ? 'stop' : 'play'" :size="15" />
          {{ primaryLabel }}
        </button>
      </div>

      <div v-if="active" class="bar">
        <span :style="{ width: status === 'downloading' && state.launch.progress ? `${Math.max(percent, 3)}%` : '100%' }" />
      </div>

      <div v-if="!guestLocked && state.launch.status === 'error' && state.launch.error" class="err">
        <AuraIcon name="alert" :size="15" />
        <span>{{ state.launch.error }}</span>
      </div>
    </section>

    <div class="sync-cards">
      <section class="info-card">
        <h3>Моды и ресурспаки</h3>
        <p>Проверяются перед каждой игрой. <button type="button" style="color:var(--accent-2);font-weight:800" @click="setPage('pack')">Моя сборка и Modrinth →</button></p>
        <button class="sync-btn" type="button" :disabled="active || guestLocked" @click="syncPack">
          <AuraIcon name="download" :size="16" /> Обновить сборку
        </button>
      </section>
      <section class="info-card">
        <h3>AuraLauncher · {{ state.appVersion }}</h3>
        <p aria-live="polite">{{ updater || 'Проверка GitHub…' }}</p>
        <p>{{ active ? 'Обновление доступно после завершения игры или загрузки.' : 'Если есть новая версия, лаунчер установит её и перезапустится.' }}</p>
        <button class="sync-btn" type="button" :disabled="active || checking" @click="checkUpdates(true)">
          <AuraIcon name="refresh" :size="16" /> {{ updateReady ? 'Обновить и перезапустить' : 'Проверить обновления' }}
        </button>
      </section>
    </div>

    <div class="grid">
      <section class="log-card">
        <header class="card-head">
          <div class="card-title">
            <span class="log-dot" />
            <h3>Журнал запуска</h3>
          </div>
          <span class="count">{{ state.logs.length }} строк</span>
        </header>
        <div ref="logEl" class="log-body" role="log" aria-live="off">
          <template v-if="state.logs.length">
            <div v-for="(line, i) in state.logs" :key="`${line.ts}-${i}`" class="log-line" :class="`ln-${line.stream}`">
              <span class="ln-time">{{ time(line.ts) }}</span>
              <span class="ln-text">{{ line.line }}</span>
            </div>
          </template>
          <div v-else class="log-empty">
            <AuraIcon name="news" :size="22" />
            <span v-if="guestLocked">Журнал пуст. Войдите в аккаунт и запустите игру — здесь появятся шаги подготовки и вывод Minecraft.</span>
            <span v-else>Журнал пуст. Нажмите «Запустить игру» — здесь появятся шаги подготовки и вывод Minecraft.</span>
          </div>
        </div>
      </section>

      <div class="side">
        <section class="info-card">
          <h3>Где хранятся файлы</h3>
          <div class="path-row">
            <span class="path-ico"><AuraIcon name="folder" :size="15" /></span>
            <div>
              <span class="path-label">Данные и настройки</span>
              <code>{{ state.dataDir || '—' }}</code>
            </div>
          </div>
          <div class="path-row">
            <span class="path-ico"><AuraIcon name="download" :size="15" /></span>
            <div>
              <span class="path-label">Общий кэш библиотек и Java</span>
              <code>{{ state.cacheDir || '—' }}</code>
            </div>
          </div>
          <p class="note">Крупные файлы лежат в локальном кэше и переживают переустановку лаунчера. Целостность проверяется по SHA-1 при каждом запуске.</p>
        </section>

        <section class="info-card">
          <h3>Что происходит при запуске</h3>
          <ol class="steps">
            <li v-for="(step, i) in steps" :key="step">
              <span class="step-n">{{ i + 1 }}</span>
              <span>{{ step }}</span>
            </li>
          </ol>
        </section>
      </div>
    </div>
  </div>
</template>

<style scoped>
.sync-cards { display:grid; grid-template-columns:repeat(auto-fit,minmax(240px,1fr)); gap:16px; }
.sync-cards p { font-size:13px; color:var(--muted); line-height:1.55; }
.sync-btn { margin-top:auto; display:flex; gap:8px; align-items:center; justify-content:center;
  padding:11px; border-radius:14px; border:1px solid var(--stroke); color:var(--accent-2);
  background:rgba(255,170,140,.08); font-size:13px; font-weight:750; cursor:pointer; }
.sync-btn:hover:not(:disabled) { background:rgba(255,170,140,.16); }
.sync-btn:disabled { cursor:default; opacity:.5; }
.downloads-page {
  display: flex;
  flex-direction: column;
  gap: 16px;
  animation: rise-in 0.4s var(--ease) both;
}
.page-head h1 {
  margin-top: 6px;
  font-size: 32px;
  line-height: 1.1;
  font-weight: 800;
  letter-spacing: -0.035em;
}
.page-head p {
  margin-top: 7px;
  font-size: 13px;
  font-weight: 500;
  color: var(--muted);
}
.status-card {
  padding: 18px 20px;
  border-radius: 24px;
  background: linear-gradient(130deg, rgba(104, 42, 58, 0.72), rgba(54, 20, 32, 0.86));
  border: 1px solid var(--stroke);
  box-shadow: var(--shadow-card), inset 0 1px 0 rgba(255, 255, 255, 0.05);
}
.status-top {
  display: flex;
  align-items: center;
  gap: 14px;
}
.status-ico {
  flex: none;
  width: 54px;
  height: 54px;
  display: grid;
  place-items: center;
  border-radius: 18px;
  background: var(--grad-cream);
  color: #6a2233;
  box-shadow: inset 0 1px 0 #fff, 0 14px 24px -14px rgba(0, 0, 0, 0.65);
}
.st--running .status-ico {
  background: linear-gradient(135deg, #c9f6e0, #8fe6bd);
  color: #1f5a45;
}
.st--error .status-ico {
  background: linear-gradient(135deg, #ffd9d2, #ffb3aa);
  color: #8c2434;
}
.status-copy {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.status-copy h2 {
  font-size: 17px;
  font-weight: 800;
  letter-spacing: -0.02em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.status-copy p {
  font-size: 12px;
  font-weight: 500;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.primary-btn {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 40px;
  padding: 0 18px;
  border: 0;
  border-radius: 999px;
  background: var(--grad-accent);
  color: #fff;
  font-size: 12.5px;
  font-weight: 800;
  cursor: pointer;
  box-shadow: 0 14px 24px -12px rgba(240, 85, 92, 0.85), inset 0 1px 0 rgba(255, 255, 255, 0.3);
  transition: transform 0.2s var(--ease), filter 0.2s ease;
}
.primary-btn:hover:not(:disabled) {
  transform: translateY(-1px);
  filter: brightness(1.06);
}
.primary-btn.stop {
  background: rgba(255, 233, 226, 0.1);
  color: var(--text);
  box-shadow: inset 0 0 0 1px var(--stroke-strong);
}
.primary-btn:disabled {
  opacity: 0.55;
  cursor: default;
  transform: none;
}
.bar {
  height: 4px;
  margin-top: 14px;
  border-radius: 999px;
  background: rgba(28, 8, 15, 0.45);
  overflow: hidden;
}
.bar span {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: linear-gradient(90deg, #ffd7a6, #ff8a6e);
  transition: width 0.35s ease;
}
.err {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  margin-top: 12px;
  padding: 9px 12px;
  border-radius: 12px;
  background: rgba(255, 107, 107, 0.12);
  border: 1px solid rgba(255, 107, 107, 0.22);
  color: #ffd6d0;
  font-size: 12px;
  font-weight: 600;
  line-height: 1.45;
}
.grid {
  display: grid;
  grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr);
  gap: 16px;
  align-items: start;
}
.log-card {
  display: flex;
  flex-direction: column;
  border-radius: 24px;
  background: linear-gradient(165deg, rgba(36, 13, 22, 0.92), rgba(26, 9, 17, 0.95));
  border: 1px solid var(--stroke);
  box-shadow: var(--shadow-card);
  overflow: hidden;
  min-height: 380px;
}
.card-head {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 18px;
  border-bottom: 1px solid var(--stroke);
  background: rgba(255, 233, 226, 0.03);
}
.card-title {
  display: flex;
  align-items: center;
  gap: 9px;
}
.card-title h3,
.info-card h3 {
  font-size: 13px;
  font-weight: 800;
  letter-spacing: -0.01em;
}
.log-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 10px rgba(240, 100, 92, 0.8);
}
.count {
  font-size: 11px;
  font-weight: 600;
  color: var(--faint);
}
.log-body {
  flex: 1;
  height: 344px;
  overflow-y: auto;
  padding: 12px 16px 16px;
  font-family: 'Cascadia Mono', 'Consolas', 'SFMono-Regular', monospace;
  font-size: 11.5px;
  line-height: 1.62;
  user-select: text;
}
.log-line {
  display: flex;
  gap: 10px;
  align-items: flex-start;
  word-break: break-word;
}
.ln-time {
  flex: none;
  color: rgba(252, 228, 222, 0.5);
  font-variant-numeric: tabular-nums;
}
.ln-text {
  min-width: 0;
  color: rgba(252, 236, 230, 0.82);
  white-space: pre-wrap;
}
.ln-system .ln-text {
  color: #ffc89a;
}
.ln-stderr .ln-text {
  color: #ff9d96;
}
.log-empty {
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 20px 36px;
  text-align: center;
  font-family: var(--font);
  font-size: 12.5px;
  font-weight: 500;
  color: var(--faint);
  line-height: 1.55;
}
.side {
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.info-card {
  padding: 18px;
  border-radius: 24px;
  background: var(--card);
  border: 1px solid var(--stroke);
  box-shadow: var(--shadow-card), inset 0 1px 0 rgba(255, 255, 255, 0.05);
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.path-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}
.path-ico {
  flex: none;
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  border-radius: 11px;
  background: rgba(255, 233, 226, 0.08);
  color: var(--accent-2);
}
.path-row div {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.path-label {
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  color: var(--faint);
}
.path-row code {
  font-family: 'Cascadia Mono', 'Consolas', monospace;
  font-size: 11px;
  line-height: 1.5;
  color: var(--muted);
  word-break: break-all;
  user-select: text;
}
.note {
  font-size: 11.5px;
  line-height: 1.55;
  font-weight: 500;
  color: var(--faint);
}
.steps {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 9px;
}
.steps li {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  font-size: 12px;
  font-weight: 500;
  line-height: 1.45;
  color: var(--muted);
}
.step-n {
  flex: none;
  width: 22px;
  height: 22px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: rgba(255, 233, 226, 0.08);
  color: var(--text);
  font-size: 10.5px;
  font-weight: 800;
}
</style>
