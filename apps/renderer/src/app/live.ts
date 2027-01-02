import { invoke } from '@tauri-apps/api/core';
import type { ServerInfo } from '@aura/shared';
import { onMounted, onUnmounted, ref } from 'vue';
import { state } from './store';

export function quality(ms: number | null) {
  if (ms == null) return { color: '#ebe5e5', label: 'Недоступно' };
  if (ms <= 50) return { color: '#66ebba', label: 'Отличное' };
  if (ms <= 100) return { color: '#ffe074', label: 'Хорошее' };
  if (ms <= 200) return { color: '#ffac50', label: 'Среднее' };
  return { color: '#ff596b', label: 'Плохое' };
}

export function sample(history: number[], value: number | null) {
  if (value == null) {
    history.length = 0;
    return null;
  }
  history.push(value);
  if (history.length > 5) history.shift();
  const sorted = [...history].sort((a,b) => a-b);
  return sorted[Math.floor((sorted.length-1)/2)];
}

export function useLive() {
  const ping = ref<number | null>(null);
  const measured = ref(false);
  const bridge = ref<boolean | null>(null);
  const history: number[] = [];
  let active = true;
  let timer: number;
  async function update() {
    await Promise.all([
      invoke<number | null>('game_ping').catch(() => null).then(ms => {
        ping.value = sample(history, ms);
        measured.value = true;
      }),
      invoke<ServerInfo | null>('live_server').catch(() => null).then(server => {
        if (!active) return;
        bridge.value = !!server;
        state.server = server;
      })
    ]);
    if (active) timer = window.setTimeout(update, 15000);
  }
  onMounted(update);
  onUnmounted(() => { active = false; clearTimeout(timer); });
  return { ping, measured, bridge };
}
