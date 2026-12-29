<script setup lang="ts">
import { computed } from 'vue';
import type { NewsItem } from '@aura/shared';
import AuraIcon from '../components/AuraIcon.vue';
import NewsCard from '../components/NewsCard.vue';
import { openNews, refreshServer, state } from '../app/store';

const query = computed(() => state.searchQuery.trim().toLowerCase());

const filtered = computed<NewsItem[]>(() => {
  const q = query.value;
  if (!q) return state.news;
  return state.news.filter((item) =>
    [item.title, item.excerpt, item.body, item.tag].some((field) => field.toLowerCase().includes(q)),
  );
});
</script>

<template>
  <div class="news-page">
    <header class="page-head">
      <div>
        <span class="eyebrow">AuraCraft · {{ state.server?.version ?? state.config.version }} · Fabric</span>
        <h1>Новости сервера</h1>
        <p>Обновления мира, ивенты и правила — всё самое важное в одном месте.</p>
      </div>
      <button class="ghost-btn" type="button" :disabled="state.serverRefreshing" @click="refreshServer">
        <AuraIcon name="refresh" :size="16" :class="{ spin: state.serverRefreshing }" />
        Обновить
      </button>
    </header>

    <div v-if="query" class="search-note">
      <AuraIcon name="search" :size="15" />
      <span>По запросу «{{ state.searchQuery.trim() }}» найдено: {{ filtered.length }}</span>
      <button type="button" @click="state.searchQuery = ''">Сбросить</button>
    </div>

    <div v-if="filtered.length" class="grid">
      <NewsCard v-for="item in filtered" :key="item.id" :item="item" wide @open="openNews(item.id)" />
    </div>
    <div v-else class="empty">
      <AuraIcon :name="query ? 'search' : 'news'" :size="22" />
      <div v-if="query">
        <strong>Ничего не нашлось</strong>
        <span>Попробуйте изменить запрос или сбросить поиск.</span>
      </div>
      <div v-else>
        <strong>Новостей пока нет</strong>
        <span>Загляните позже — здесь появятся обновления сервера.</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.news-page {
  display: flex;
  flex-direction: column;
  gap: 20px;
  animation: rise-in 0.4s var(--ease) both;
}
.page-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 20px;
  padding: 4px 2px 0;
}
.page-head h1 {
  margin-top: 6px;
  font-size: 34px;
  line-height: 1.1;
  font-weight: 800;
  letter-spacing: -0.035em;
}
.page-head p {
  margin-top: 8px;
  font-size: 13px;
  font-weight: 500;
  color: var(--muted);
}
.ghost-btn {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 40px;
  padding: 0 16px;
  border-radius: 999px;
  border: 1px solid var(--stroke-strong);
  background: rgba(255, 233, 226, 0.06);
  color: var(--text);
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
  transition: background 0.2s ease, transform 0.2s var(--ease);
}
.ghost-btn:hover:not(:disabled) {
  background: rgba(255, 233, 226, 0.12);
}
.ghost-btn:active:not(:disabled) {
  transform: scale(0.97);
}
.ghost-btn:disabled {
  opacity: 0.6;
  cursor: default;
}
.search-note {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 14px;
  border-radius: 14px;
  background: rgba(255, 233, 226, 0.06);
  border: 1px solid var(--stroke);
  color: var(--muted);
  font-size: 12.5px;
  font-weight: 600;
}
.search-note button {
  display: inline-flex;
  align-items: center;
  flex: none;
  min-height: 32px;
  margin: -6px -8px -6px auto;
  padding: 6px 10px;
  border: 0;
  border-radius: 10px;
  background: transparent;
  color: var(--accent-2);
  font-family: inherit;
  font-weight: 700;
  font-size: 12.5px;
  cursor: pointer;
  transition: background 0.2s ease;
}
.search-note button:hover {
  background: rgba(255, 233, 226, 0.08);
}
.grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}
.empty {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 28px;
  border-radius: 24px;
  border: 1px dashed var(--stroke-strong);
  color: var(--muted);
}
.empty div {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.empty strong {
  color: var(--text);
  font-size: 14px;
}
.empty span {
  font-size: 12.5px;
  font-weight: 500;
}
</style>
