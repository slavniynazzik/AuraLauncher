<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { onMounted, onUnmounted, ref } from 'vue';
import AuraIcon from '../components/AuraIcon.vue';

const panel = ref<HTMLElement>();
const full = ref(false);
const selected = ref('');
const labels: Record<string,string> = { world: 'Обычный мир', world_the_nether: 'Незер', world_the_end: 'Энд' };
const worlds = ref<string[]>([]);
const status = ref<'checking' | 'ready' | 'offline'>('checking');
let active = true;
let timer: number;
async function check() {
  clearTimeout(timer);
  const maps = await invoke<string[] | null>('map_worlds').catch(() => null);
  if (!active) return;
  worlds.value = maps || [];
  if (!worlds.value.includes(selected.value)) selected.value = worlds.value[0] || '';
  status.value = worlds.value.length ? 'ready' : 'offline';
  timer = window.setTimeout(check, 30000);
}
function retry() {
  status.value = 'checking';
  void check();
}
function changed() { full.value = document.fullscreenElement === panel.value; }
async function toggle() {
  if (full.value) await document.exitFullscreen();
  else await panel.value?.requestFullscreen();
}
onMounted(() => {
  document.addEventListener('fullscreenchange', changed);
  void check();
});
onUnmounted(() => {
  active = false;
  clearTimeout(timer);
  document.removeEventListener('fullscreenchange', changed);
});
</script>

<template>
  <section ref="panel" class="world">
    <header>
      <AuraIcon name="map" :size="24" />
      <div>
        <h2>Карта мира</h2>
        <small>BlueMap · Перетаскивайте карту мышью, меняйте масштаб колесом</small>
      </div>
      <select v-if="worlds.length" v-model="selected" aria-label="Выбрать мир">
        <option v-for="name in worlds" :key="name" :value="name">{{ labels[name] || name }}</option>
      </select>
      <button type="button" class="ghost-btn" @click="toggle">{{ full ? 'Свернуть' : 'На весь экран' }}</button>
    </header>
    <iframe v-if="status === 'ready'" title="BlueMap — карта AuraCraft"
      sandbox="allow-scripts allow-same-origin allow-pointer-lock"
      referrerpolicy="no-referrer" :key="selected" :src="'http://1.msk.game.apexnodes.xyz:23439/#' + encodeURIComponent(selected)" />
    <div v-else class="notice">
      <AuraIcon name="map" :size="36" />
      <strong>{{ status === 'checking' ? 'Подключаемся к BlueMap…' : 'Карта временно недоступна' }}</strong>
      <button v-if="status === 'offline'" type="button" class="ghost-btn" @click="retry">Повторить</button>
    </div>
  </section>
</template>

<style scoped>
.world { height:calc(100vh - 105px); min-height:340px; display:flex; flex-direction:column; background:#32131e; border:1px solid var(--stroke); border-radius:24px; overflow:hidden }
.world:fullscreen { height:100vh; border-radius:0 }
header { display:flex; align-items:center; gap:14px; padding:16px 20px; background:linear-gradient(115deg,#662535,#391722) }
select { margin-left:auto; background:#421923; color:#fff2eb; padding:9px 14px; border:1px solid var(--stroke); border-radius:14px; appearance:auto; max-width:32% }
header button { flex-shrink:0 }
h2 { font-size:19px }
small { color:var(--muted); overflow-wrap:anywhere }
iframe { flex:1; width:100%; min-height:0; border:0 }
.notice { flex:1; display:grid; justify-items:center; align-content:center; gap:16px; color:var(--muted) }
</style>
