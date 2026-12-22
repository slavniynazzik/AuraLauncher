<script setup lang="ts">
import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    name: string;
    hue?: number;
    size?: number;
    ring?: boolean;
  }>(),
  { hue: 14, size: 36, ring: false },
);

const initials = computed(() => {
  const clean = props.name.trim();
  if (!clean) return '?';
  const parts = clean.split(/[\s_-]+/).filter(Boolean);
  if (parts.length >= 2) return (parts[0]![0]! + parts[1]![0]!).toUpperCase();
  return clean.slice(0, 2).toUpperCase();
});

const style = computed(() => ({
  width: `${props.size}px`,
  height: `${props.size}px`,
  fontSize: `${Math.max(10, Math.round(props.size * 0.36))}px`,
  background: `linear-gradient(140deg, hsl(${props.hue} 78% 68%) 0%, hsl(${(props.hue + 28) % 360} 62% 46%) 100%)`,
}));
</script>

<template>
  <span class="avatar" :class="{ ring }" :style="style" :title="name">{{ initials }}</span>
</template>

<style scoped>
.avatar {
  display: inline-grid;
  place-items: center;
  flex: none;
  border-radius: 50%;
  color: #fff;
  font-weight: 800;
  letter-spacing: 0.02em;
  text-shadow: 0 1px 2px rgba(40, 8, 16, 0.35);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.35), inset 0 -6px 12px rgba(40, 8, 16, 0.22);
  position: relative;
  overflow: hidden;
}
.avatar::after {
  content: '';
  position: absolute;
  inset: 0;
  background: radial-gradient(circle at 30% 22%, rgba(255, 255, 255, 0.35), transparent 46%);
  pointer-events: none;
}
.avatar.ring {
  box-shadow: 0 0 0 2px #3d1622, 0 0 0 4px rgba(255, 235, 230, 0.35);
}
</style>
