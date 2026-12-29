<script setup lang="ts">
import { computed, nextTick, ref } from 'vue';
import AuraIcon from './AuraIcon.vue';
import { refreshServer, setPage, state } from '../app/store';

const searchInput = ref<HTMLInputElement | null>(null);

const greeting = computed(() => {
  const hour = new Date().getHours();
  if (hour < 5) return 'Доброй ночи';
  if (hour < 12) return 'Доброе утро';
  if (hour < 18) return 'Добрый день';
  return 'Добрый вечер';
});

const name = computed(() => state.profile?.name ?? 'гость');

const query = computed({
  get: () => state.searchQuery,
  set: (value: string) => {
    state.searchQuery = value;
  },
});

function applySearch(): void {
  state.page = 'news';
}

function clearSearch(): void {
  state.searchQuery = '';
  // The clear button unmounts after clearing, so keep focus in the search field.
  void nextTick(() => searchInput.value?.focus());
}

function openNews(): void {
  setPage('news');
}

function minimize(): void {
  window.aura.windowMinimize();
}
function toggleMaximize(): void {
  window.aura.windowToggleMaximize();
}
function close(): void {
  window.aura.windowClose();
}

/**
 * Frameless window drag region. Interactive controls live in `.top-actions`
 * and never start a drag; double-click on the titlebar toggles maximization,
 * matching native Windows behavior.
 */
function onTopbarMouseDown(event: MouseEvent): void {
  if (event.button !== 0) return;
  const target = event.target as HTMLElement | null;
  if (target?.closest('.top-actions')) return;
  if (event.detail === 2) {
    toggleMaximize();
    return;
  }
  if (event.detail === 1) {
    window.aura.windowStartDragging();
  }
}
</script>

<template>
  <header class="topbar" @mousedown="onTopbarMouseDown">
    <div class="greet">
      <span class="hello">{{ greeting }},</span>
      <strong class="name" :title="name">{{ name }}</strong>
      <span v-if="state.mode === 'demo'" class="mode-chip" title="Демо-режим: вход и данные имитируются. Реальный API подключается в настройках.">
        Демо
      </span>
    </div>

    <div class="top-actions">
      <label class="search">
        <AuraIcon name="search" :size="16" />
        <input ref="searchInput" v-model="query" type="text" placeholder="Поиск по новостям…" aria-label="Поиск по новостям" @keyup.enter="applySearch" />
        <button v-if="query" type="button" class="search-clear" aria-label="Очистить поиск" @click="clearSearch">
          <AuraIcon name="close" :size="12" />
        </button>
      </label>

      <button class="icon-btn" :class="{ spinning: state.serverRefreshing }" title="Обновить данные сервера" aria-label="Обновить данные сервера" @click="refreshServer">
        <AuraIcon name="refresh" :size="17" :class="{ spin: state.serverRefreshing }" />
      </button>

      <button class="icon-btn bell" title="Новости сервера" aria-label="Новости сервера" @click="openNews">
        <AuraIcon name="bell" :size="17" />
        <span v-if="state.news.length" class="badge">{{ Math.min(state.news.length, 9) }}</span>
      </button>

      <div class="win-controls">
        <button class="win-btn" aria-label="Свернуть" title="Свернуть" @click="minimize">
          <AuraIcon name="minimize" :size="15" />
        </button>
        <button class="win-btn" :aria-label="state.maximized ? 'Восстановить' : 'Развернуть'" :title="state.maximized ? 'Восстановить' : 'Развернуть'" @click="toggleMaximize">
          <AuraIcon :name="state.maximized ? 'restore' : 'maximize'" :size="13" />
        </button>
        <button class="win-btn close" aria-label="Закрыть" title="Закрыть" @click="close">
          <AuraIcon name="close" :size="15" />
        </button>
      </div>
    </div>
  </header>
</template>

<style scoped>
.topbar {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 18px;
  padding: 22px 26px 14px 10px;
  user-select: none;
}
.greet {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
  font-size: 22px;
  letter-spacing: -0.02em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.hello {
  color: var(--text);
  font-weight: 500;
  opacity: 0.92;
}
.name {
  font-weight: 800;
}
.mode-chip {
  align-self: center;
  padding: 3px 9px;
  border-radius: 999px;
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: #ffd9a8;
  background: rgba(242, 193, 78, 0.14);
  border: 1px solid rgba(242, 193, 78, 0.3);
  cursor: help;
}
.top-actions {
  display: flex;
  align-items: center;
  gap: 9px;
  flex: none;
  user-select: text;
}
.search {
  display: flex;
  align-items: center;
  gap: 9px;
  width: 250px;
  height: 40px;
  padding: 0 14px;
  border-radius: 999px;
  background: rgba(28, 10, 17, 0.45);
  border: 1px solid var(--stroke);
  color: var(--faint);
  transition: border-color 0.2s ease, background 0.2s ease;
}
.search:focus-within {
  border-color: rgba(240, 100, 92, 0.55);
  background: rgba(28, 10, 17, 0.65);
  color: var(--muted);
}
.search input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text);
  font-family: var(--font);
  font-size: 12.5px;
  font-weight: 500;
}
.search input::placeholder {
  color: var(--faint);
}
.search-clear {
  flex: none;
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  margin-right: -8px;
  border: 0;
  border-radius: 50%;
  background: rgba(255, 232, 226, 0.12);
  color: var(--text);
  cursor: pointer;
  transition: background 0.2s ease;
}
.search-clear:hover {
  background: rgba(255, 232, 226, 0.2);
}
.badge {
  position: absolute;
  top: 2px;
  right: 1px;
  min-width: 16px;
  height: 16px;
  padding: 0 4px;
  display: grid;
  place-items: center;
  border-radius: 999px;
  background: var(--grad-accent);
  color: #fff;
  font-size: 9.5px;
  font-weight: 800;
  border: 2px solid #2a0e17;
  line-height: 1;
}
.win-controls {
  display: flex;
  align-items: center;
  gap: 2px;
  margin-left: 8px;
  padding-left: 10px;
  border-left: 1px solid var(--stroke);
}
.win-btn {
  width: 34px;
  height: 34px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 11px;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
  transition: background 0.18s ease, color 0.18s ease;
}
.win-btn:hover {
  background: rgba(255, 232, 226, 0.1);
  color: var(--text);
}
.win-btn.close:hover {
  background: #e0464f;
  color: #fff;
}
</style>
