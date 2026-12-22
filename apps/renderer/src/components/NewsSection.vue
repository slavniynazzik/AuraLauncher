<script setup lang="ts">
import { computed } from 'vue';
import type { NewsItem } from '@aura/shared';
import AuraIcon from './AuraIcon.vue';
import NewsCard from './NewsCard.vue';
import { openNews, setPage, state } from '../app/store';

const items = computed(() => state.news.slice(0, 3));

function showAll(): void {
  state.searchQuery = '';
  setPage('news');
}

function onOpen(item: NewsItem): void {
  openNews(item.id);
}
</script>

<template>
  <section class="news-section">
    <div class="head">
      <h2 class="section-title">Новости сервера</h2>
      <button class="link-btn" type="button" @click="showAll">
        Все новости
        <AuraIcon name="chevron-right" :size="14" />
      </button>
    </div>

    <div v-if="items.length" class="grid">
      <NewsCard v-for="item in items" :key="item.id" :item="item" @open="onOpen" />
    </div>
    <div v-else class="empty">
      <AuraIcon name="news" :size="22" />
      <span>Новостей пока нет — загляните позже.</span>
    </div>
  </section>
</template>

<style scoped>
.news-section {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 2px;
}
.grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 16px;
}
.empty {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 120px;
  padding: 22px;
  border-radius: 24px;
  border: 1px dashed var(--stroke-strong);
  color: var(--muted);
  font-size: 13px;
  font-weight: 600;
}
</style>
