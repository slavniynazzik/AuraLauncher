<script setup lang="ts">
import { computed } from 'vue';
import type { SkinModel } from '@aura/shared';
import SkinFace from './SkinFace.vue';
import { isPreviewableSkinUrl } from '../app/skin';

const props = withDefaults(
  defineProps<{
    name: string;
    hue?: number;
    size?: number;
    ring?: boolean;
    skinUrl?: string;
    /** Only used when the player has no custom skin. */
    seed?: string;
    skinModel?: SkinModel;
  }>(),
  { hue: 14, size: 36, ring: false, skinUrl: undefined, seed: undefined, skinModel: 'classic' },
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

// Remote https skins cannot load under the launcher CSP; show initials instead.
const showSkin = computed(() => isPreviewableSkinUrl(props.skinUrl));
</script>

<template>
  <span class="avatar-wrap" :class="{ ring }" :style="{ width: `${size}px`, height: `${size}px` }">
    <SkinFace v-if="showSkin" :skin-url="skinUrl || ''" :size="size" :model="skinModel" :title="name" />
    <span v-else class="avatar" :style="style" :title="name">{{ initials }}</span>
  </span>
</template>

<style scoped>
.avatar-wrap {
  display: inline-grid;
  place-items: center;
  flex: none;
  border-radius: 50%;
}
.avatar-wrap.ring {
  box-shadow: 0 0 0 2px #3d1622, 0 0 0 4px rgba(255, 235, 230, 0.35);
}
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
.avatar-wrap.ring :deep(.skin-face) {
  border-radius: 50%;
}
</style>
