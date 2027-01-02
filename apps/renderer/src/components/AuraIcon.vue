<script setup lang="ts">
import { computed } from 'vue';

interface IconDef {
  paths?: string[];
  circles?: Array<[number, number, number]>;
  fill?: boolean;
}

const ICONS: Record<string, IconDef> = {
  map: { paths: ['M2 5l7-3 6 3 7-3v17l-7 3-6-3-7 3z','M9 2v17M15 5v17'] },
  cube: { paths: ['M12 2 3 7v10l9 5 9-5V7z','M3 7l9 5 9-5M12 12v10M7.5 4.5l9 5'] },
  home: { paths: ['M3 10.5 12 3l9 7.5', 'M5 9.5V21h14V9.5', 'M9.5 21v-6h5v6'] },
  news: { paths: ['M4 5h13v14H4z', 'M17 9h3v8a2 2 0 0 1-2 2', 'M7 9h7', 'M7 13h7', 'M7 17h4'] },
  download: { paths: ['M12 3v12', 'm7 10 5 5 5-5', 'M4 19h16'] },
  settings: {
    circles: [[12, 12, 3]],
    paths: [
      'M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z',
    ],
  },
  play: { fill: true, paths: ['M8 5.3v13.4a1 1 0 0 0 1.53.85l10.5-6.7a1 1 0 0 0 0-1.7L9.53 4.45A1 1 0 0 0 8 5.3z'] },
  stop: { fill: true, paths: ['M8 6h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z'] },
  pause: { fill: true, paths: ['M7 5h3.2v14H7z', 'M13.8 5H17v14h-3.2z'] },
  search: { circles: [[11, 11, 7]], paths: ['m20 20-3.6-3.6'] },
  bell: { paths: ['M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9', 'M10.3 21a2 2 0 0 0 3.4 0'] },
  minimize: { paths: ['M5 12h14'] },
  maximize: { paths: ['M5 5h14v14H5z'] },
  restore: { paths: ['M8 8h11v11H8z', 'M5 16V5h11'] },
  close: { paths: ['m6 6 12 12', 'M18 6 6 18'] },
  users: {
    circles: [[9, 7, 4]],
    paths: ['M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2', 'M22 21v-2a4 4 0 0 0-3-3.87', 'M16 3.13a4 4 0 0 1 0 7.75'],
  },
  user: { circles: [[12, 8, 4]], paths: ['M4 21a8 8 0 0 1 16 0'] },
  clock: { circles: [[12, 12, 9]], paths: ['M12 7v5l3 2'] },
  crown: { paths: ['M3 8l4.5 4L12 5l4.5 7L21 8l-2 11H5L3 8z'] },
  sword: { paths: ['M14.5 17.5 3 6V3h3l11.5 11.5', 'm13 19 6-6', 'm16 16 4 4', 'm19 21 2-2'] },
  spark: {
    paths: [
      'M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3z',
      'M19 16l.8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8L19 16z',
    ],
  },
  leaf: { paths: ['M5 21c8 0 14-6 14-14V4h-3C8 4 4 8 4 15c0 2 1 6 4 6', 'M4 21 14 11'] },
  star: { paths: ['m12 3 2.7 5.5 6 .9-4.3 4.2 1 6-5.4-2.8L6.6 19.6l1-6L3.3 9.4l6-.9L12 3z'] },
  check: { paths: ['m5 12 4.5 4.5L19 7'] },
  'chevron-right': { paths: ['m9 6 6 6-6 6'] },
  'chevron-left': { paths: ['m15 6-6 6 6 6'] },
  server: { paths: ['M4 4h16v7H4z', 'M4 13h16v7H4z', 'M8 7.5h.01', 'M8 16.5h.01'] },
  folder: { paths: ['M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z'] },
  shield: { paths: ['M12 3 4 6v6c0 5 3.5 8 8 9 4.5-1 8-4 8-9V6l-8-3z'] },
  alert: { paths: ['M12 3 2 20h20L12 3z', 'M12 9v5', 'M12 17.5h.01'] },
  cpu: { paths: ['M7 7h10v10H7z', 'M4 10h3', 'M4 14h3', 'M17 10h3', 'M17 14h3', 'M10 4v3', 'M14 4v3', 'M10 17v3', 'M14 17v3'] },
  logout: { paths: ['M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4', 'm16 17 5-5-5-5', 'M21 12H9'] },
  refresh: {
    paths: ['M21 12a9 9 0 0 1-15 6.7L3 16', 'M3 21v-5h5', 'M3 12a9 9 0 0 1 15-6.7L21 8', 'M21 3v5h-5'],
  },
  gamepad: {
    circles: [[15.5, 11, 0.9]],
    paths: ['M6 11h4', 'M8 9v4', 'M17.5 13.5h.01', 'M7 6h10a5 5 0 0 1 4.9 4l.9 5a3 3 0 0 1-5.3 2.3L16 16H8l-1.5 1.3A3 3 0 0 1 1.2 15l.9-5A5 5 0 0 1 7 6z'],
  },
  info: { circles: [[12, 12, 9]], paths: ['M12 11v5', 'M12 7.5h.01'] },
};

const props = withDefaults(
  defineProps<{
    name: string;
    size?: number | string;
    stroke?: number;
  }>(),
  { size: 20, stroke: 1.8 },
);

const icon = computed<IconDef>(() => ICONS[props.name] ?? ICONS.spark);
const px = computed(() => (typeof props.size === 'number' ? `${props.size}px` : props.size));
</script>

<template>
  <img v-if="name === 'flame'" src="/flame.png" class="aura-icon" :style="{width:px,height:px,transform:'scale(1.25)'}" alt="" />
  <svg v-else
    class="aura-icon"
    :width="px"
    :height="px"
    viewBox="0 0 24 24"
    :fill="icon.fill ? 'currentColor' : 'none'"
    :stroke="icon.fill ? 'none' : 'currentColor'"
    :stroke-width="stroke"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <circle v-for="(c, i) in icon.circles || []" :key="`c${i}`" :cx="c[0]" :cy="c[1]" :r="c[2]" />
    <path v-for="(d, i) in icon.paths || []" :key="`p${i}`" :d="d" />
  </svg>
</template>

<style scoped>
.aura-icon {
  display: block;
  flex: none;
}
</style>
