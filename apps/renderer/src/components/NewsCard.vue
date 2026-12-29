<script setup lang="ts">
import type { NewsItem } from '@aura/shared';
import AuraIcon from './AuraIcon.vue';

withDefaults(
  defineProps<{
    item: NewsItem;
    wide?: boolean;
  }>(),
  { wide: false },
);

defineEmits<{ (e: 'open', item: NewsItem): void }>();
</script>

<template>
  <article
    class="news-card"
    :class="{ wide }"
    role="button"
    tabindex="0"
    :aria-label="`Открыть новость: ${item.title}`"
    :data-news-id="item.id"
    :style="{ background: `linear-gradient(150deg, ${item.accent[0]} 0%, ${item.accent[1]} 100%)` }"
    @click="$emit('open', item)"
    @keydown.enter.prevent="$emit('open', item)"
    @keydown.space.prevent="$emit('open', item)"
  >
    <div class="pattern" />
    <div class="watermark">
      <AuraIcon :name="item.icon" :size="168" :stroke="0.8" />
    </div>

    <div class="top">
      <span class="tag">{{ item.tag }}</span>
      <span class="badge"><AuraIcon :name="item.icon" :size="16" :stroke="2" /></span>
    </div>

    <div class="bottom">
      <h3>{{ item.title }}</h3>
      <p>{{ item.excerpt }}</p>
    </div>

    <span class="go" aria-hidden="true">
      <AuraIcon name="chevron-right" :size="15" :stroke="2.2" />
    </span>
  </article>
</template>

<style scoped>
.news-card {
  position: relative;
  height: 214px;
  padding: 16px 16px 18px;
  border-radius: 24px;
  overflow: hidden;
  cursor: pointer;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  isolation: isolate;
  box-shadow: 0 22px 42px -26px rgba(12, 3, 7, 0.8), inset 0 1px 0 rgba(255, 255, 255, 0.25);
  transition: transform 0.28s var(--ease), box-shadow 0.28s var(--ease);
  outline: none;
}
.news-card::after {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  background: linear-gradient(180deg, rgba(30, 8, 18, 0.02) 10%, rgba(34, 9, 19, 0.5) 55%, rgba(28, 7, 16, 0.88) 100%);
}
.news-card:hover,
.news-card:focus-visible {
  transform: translateY(-4px);
  box-shadow: 0 30px 50px -24px rgba(12, 3, 7, 0.9), inset 0 1px 0 rgba(255, 255, 255, 0.3);
}
.news-card:focus-visible {
  box-shadow: 0 0 0 2px var(--accent-2), 0 30px 50px -24px rgba(12, 3, 7, 0.9);
}
.wide {
  height: 242px;
  padding: 20px 20px 22px;
}
.wide .bottom h3 {
  font-size: 21px;
}
.wide .bottom p {
  -webkit-line-clamp: 3;
  font-size: 12.5px;
}
.pattern {
  position: absolute;
  inset: 0;
  z-index: -1;
  background-image:
    linear-gradient(rgba(255, 255, 255, 0.1) 1px, transparent 1px),
    linear-gradient(90deg, rgba(255, 255, 255, 0.1) 1px, transparent 1px);
  background-size: 30px 30px;
  mask-image: linear-gradient(140deg, rgba(0, 0, 0, 0.85), transparent 62%);
  -webkit-mask-image: linear-gradient(140deg, rgba(0, 0, 0, 0.85), transparent 62%);
}
.watermark {
  position: absolute;
  right: -22px;
  top: 34px;
  z-index: -1;
  color: #fff;
  opacity: 0.17;
  transform: rotate(-12deg);
  pointer-events: none;
}
.top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.tag {
  display: inline-flex;
  align-items: center;
  height: 27px;
  padding: 0 11px;
  border-radius: 999px;
  background: rgba(26, 8, 16, 0.36);
  border: 1px solid rgba(255, 255, 255, 0.22);
  color: #fff6f0;
  font-size: 11px;
  font-weight: 800;
  letter-spacing: 0.02em;
  backdrop-filter: blur(6px);
}
.badge {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  border-radius: 50%;
  background: #fff7f0;
  color: #5b1c2c;
  box-shadow: 0 10px 18px -8px rgba(20, 4, 10, 0.6), inset 0 1px 0 #fff;
}
.bottom {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-right: 6px;
}
.bottom h3 {
  font-size: 19px;
  line-height: 1.15;
  font-weight: 800;
  letter-spacing: -0.025em;
  color: #fff8f3;
  text-shadow: 0 2px 12px rgba(24, 6, 14, 0.4);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.bottom p {
  font-size: 12px;
  line-height: 1.48;
  font-weight: 500;
  color: rgba(255, 240, 233, 0.8);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  max-width: 95%;
}
.go {
  position: absolute;
  right: 16px;
  bottom: 18px;
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  border-radius: 50%;
  background: rgba(255, 244, 236, 0.16);
  border: 1px solid rgba(255, 255, 255, 0.18);
  color: #fff;
  opacity: 0;
  transform: translateX(-6px);
  transition: opacity 0.25s ease, transform 0.25s var(--ease);
  backdrop-filter: blur(6px);
}
.news-card:hover .go,
.news-card:focus-visible .go {
  opacity: 1;
  transform: translateX(0);
}
.news-card:hover .bottom,
.news-card:focus-visible .bottom {
  padding-right: 36px;
  transition: padding 0.25s var(--ease);
}
</style>
