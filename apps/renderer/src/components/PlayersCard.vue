<script setup lang="ts">
import { computed, ref } from 'vue';
import SkinHead from './SkinHead.vue';
import { quality } from '../app/live';
import { formatCount } from '../app/format';
import { state } from '../app/store';

const expanded = ref(false);

const players = computed(() => {
  return (state.server?.players ?? []).filter(p => p.online);
});

const visible = computed(() => (expanded.value ? players.value : players.value.slice(0, 5)));

const onlineLabel = computed(() => {
  const server = state.server;
  if (!server) return 'нет данных';
  return `${formatCount(server.online)} онлайн`;
});
</script>

<template>
  <section class="players-card">
    <div v-if="players.length" id="players-list" class="list">
      <div v-for="player in visible" :key="player.name" class="player-row">
        <span class="status on" /><SkinHead :key="player.skin || player.name" :skin="player.skin" />
        <div class="who">
          <strong>{{ player.name }}</strong>
          <span>{{ player.role }}</span>
        </div>
        <div class="meta">
          <span class="hours" :style="{ color: quality(player.pingMs ?? null).color }">{{ player.pingMs == null ? '—' : player.pingMs + ' мс' }}</span>
        </div>
      </div>
    </div>
    <div v-else class="empty">{{ state.server ? 'Сейчас никто не играет' : 'Нет связи с AuraBridge' }}</div>

    <button
      v-if="players.length > 5"
      class="more"
      type="button"
      aria-controls="players-list"
      :aria-expanded="expanded ? 'true' : 'false'"
      @click="expanded = !expanded"
    >
      {{ expanded ? 'Свернуть' : `Все игроки → (${onlineLabel})` }}
    </button>
  </section>
</template>

<style scoped>
.players-card {
  display: flex;
  flex-direction: column;
  padding: 10px;
  border-radius: 26px;
  background: linear-gradient(160deg, rgba(84, 33, 47, 0.64), rgba(48, 17, 28, 0.82));
  border: 1px solid var(--stroke);
  box-shadow: var(--shadow-card), inset 0 1px 0 rgba(255, 255, 255, 0.05);
}
.list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.player-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 8px;
  border-radius: 16px;
  transition: background 0.2s ease;
}
.player-row:hover {
  background: rgba(255, 233, 226, 0.06);
}
.who {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 0;
}
.who strong {
  font-size: 13px;
  font-weight: 800;
  letter-spacing: -0.01em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.who span {
  font-size: 11px;
  font-weight: 500;
  color: var(--faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.meta {
  flex: none;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 1px;
}
.hours {
  font-size: 11.5px;
  font-weight: 700;
  color: var(--muted);
}
.status {
  font-size: 10px;
  font-weight: 600;
  color: var(--faint);
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.status::before {
  content: '';
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: rgba(252, 228, 222, 0.25);
}
.status.on {
  color: #a9eed0;
}
.status.on::before {
  background: var(--mint);
  box-shadow: 0 0 8px rgba(111, 214, 176, 0.8);
}
.empty {
  padding: 18px 12px;
  font-size: 12px;
  font-weight: 500;
  color: var(--muted);
  line-height: 1.5;
}
.more {
  margin-top: 6px;
  height: 36px;
  border: 0;
  border-radius: 14px;
  background: rgba(255, 233, 226, 0.06);
  color: var(--muted);
  font-size: 11.5px;
  font-weight: 700;
  cursor: pointer;
  transition: background 0.2s ease, color 0.2s ease;
}
.more:hover {
  background: rgba(255, 233, 226, 0.11);
  color: var(--text);
}
</style>
