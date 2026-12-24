<script setup lang="ts">
import { computed } from 'vue';
import type { SkinModel } from '@aura/shared';

const props = withDefaults(
  defineProps<{
    skinUrl: string;
    size?: number;
    model?: SkinModel;
    title?: string;
  }>(),
  { size: 40, model: 'classic', title: undefined },
);

// Minecraft skins are an 8×8 grid of faces; the head front is at (8, 8) pixels
// of the 64×64 texture. CSS percentage positioning maps that to 1/7 ≈ 14.2857%.
const style = computed(() => ({
  width: `${props.size}px`,
  height: `${props.size}px`,
  backgroundImage: `url("${props.skinUrl.replace(/"/g, '%22')}")`,
}));
</script>

<template>
  <span
    class="skin-face"
    :class="`skin-face--${model}`"
    :style="style"
    :title="title"
    role="img"
    :aria-label="title ?? 'Скин игрока'"
  />
</template>

<style scoped>
.skin-face {
  display: inline-block;
  flex: none;
  border-radius: 28%;
  background-repeat: no-repeat;
  background-size: 800% 800%;
  background-position: 14.2857% 14.2857%;
  image-rendering: pixelated;
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.18), 0 6px 14px -8px rgba(0, 0, 0, 0.7);
}
</style>
