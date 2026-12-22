<script setup lang="ts">
import { computed } from 'vue';
import ActivityCard from '../components/ActivityCard.vue';
import HeroCard from '../components/HeroCard.vue';
import MilestonesCard from '../components/MilestonesCard.vue';
import NewsSection from '../components/NewsSection.vue';
import PlayersCard from '../components/PlayersCard.vue';
import StatsCard from '../components/StatsCard.vue';
import AuraIcon from '../components/AuraIcon.vue';
import { formatCount } from '../app/format';
import { setPage, state } from '../app/store';

const online = computed(() => formatCount(state.server?.online ?? 0));
const maxOnline = computed(() => formatCount(state.server?.maxOnline ?? 0));
</script>

<template>
  <div class="home">
    <div class="col-main">
      <HeroCard />
      <NewsSection />

      <section class="activity-section">
        <div class="head">
          <h2 class="section-title">Загрузки и запуск</h2>
          <button class="link-btn" type="button" @click="setPage('downloads')">
            Лог запуска
            <AuraIcon name="chevron-right" :size="14" />
          </button>
        </div>
        <ActivityCard />
      </section>
    </div>

    <aside class="col-side">
      <section class="side-block">
        <div class="side-head">
          <h2 class="side-title">Ваш прогресс</h2>
        </div>
        <MilestonesCard />
      </section>

      <section class="side-block">
        <div class="side-head">
          <h2 class="side-title">Ваша статистика</h2>
        </div>
        <StatsCard />
      </section>

      <section class="side-block">
        <div class="side-head">
          <h2 class="side-title">Сейчас в игре</h2>
          <span v-if="state.server" class="chip-soft online-chip">
            <span class="dot" />
            {{ online }} / {{ maxOnline }}
          </span>
        </div>
        <PlayersCard />
      </section>
    </aside>
  </div>
</template>

<style scoped>
.home {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 308px;
  gap: 18px;
  align-items: start;
}
.col-main {
  display: flex;
  flex-direction: column;
  gap: 18px;
  min-width: 0;
}
.activity-section {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 2px;
}
.col-side {
  display: flex;
  flex-direction: column;
  gap: 16px;
  min-width: 0;
}
.side-block {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.side-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 28px;
  padding: 0 2px;
}
.side-title {
  font-size: 18px;
  font-weight: 800;
  letter-spacing: -0.02em;
}
.online-chip {
  padding: 4px 10px;
  font-size: 10.5px;
}
.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--mint);
  box-shadow: 0 0 8px rgba(111, 214, 176, 0.8);
}

@media (max-width: 1200px) {
  .home {
    grid-template-columns: minmax(0, 1fr) 284px;
    gap: 14px;
  }
}
</style>
