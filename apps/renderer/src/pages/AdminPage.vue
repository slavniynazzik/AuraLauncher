<script setup lang="ts">
import { computed } from 'vue';
import AuraIcon from '../components/AuraIcon.vue';
import { isAdmin, setPage, state } from '../app/store';

const profile = computed(() => state.profile);

const sections = [
  { icon: 'users', title: 'Игроки', text: 'Поиск аккаунтов, выдача ролей, блокировки и история входов.' },
  { icon: 'news', title: 'Новости и ивенты', text: 'Публикация новостей, анонсов и управление ивентами.' },
  { icon: 'server', title: 'Сервер', text: 'Онлайн, расписание, параметры подключения и статус.' },
  { icon: 'shield', title: 'Модерация', text: 'Жалобы, логи действий и заявки из Discord.' },
];
</script>

<template>
  <div class="admin-page">
    <header class="page-head">
      <span class="eyebrow">Администрирование</span>
      <h1>Админ-панель</h1>
      <p>Служебный раздел лаунчера. Виден и доступен только аккаунтам с ролью «Администратор».</p>
    </header>

    <div v-if="!isAdmin() || !profile" class="card denied">
      <span class="card-ico danger"><AuraIcon name="shield" :size="18" /></span>
      <div>
        <h2>Доступ запрещён</h2>
        <p>Этот раздел открывается только администраторам сервера.</p>
      </div>
      <button class="ghost-btn" type="button" @click="setPage('home')">На главную</button>
    </div>

    <template v-else>
      <section class="admin-banner">
        <div class="banner-ico"><AuraIcon name="shield" :size="24" /></div>
        <div class="banner-text">
          <span class="banner-chip"><span class="live-dot" /> Роль подтверждена</span>
          <h2>Вы вошли как {{ profile.name }}</h2>
          <p>
            Вкладка администратора активна. Инструменты управления появятся здесь после того, как будет
            утверждён их состав.
          </p>
        </div>
        <dl class="banner-meta">
          <div><dt>Роль</dt><dd>Администратор</dd></div>
          <div><dt>UUID</dt><dd class="mono">{{ profile.uuid }}</dd></div>
          <div><dt>Режим</dt><dd>{{ state.mode === 'demo' ? 'Демо-бэкенд' : 'HTTP API' }}</dd></div>
        </dl>
      </section>

      <section class="section-block">
        <div class="section-head">
          <h2>Разделы панели</h2>
          <span class="soon-chip">Функции добавим позже</span>
        </div>
        <div class="admin-grid">
          <article v-for="item in sections" :key="item.title" class="card admin-card">
            <div class="card-head">
              <span class="card-ico"><AuraIcon :name="item.icon" :size="18" /></span>
              <div>
                <h3>{{ item.title }}</h3>
                <p>{{ item.text }}</p>
              </div>
            </div>
            <span class="placeholder-pill"><AuraIcon name="clock" :size="13" /> Скоро</span>
          </article>
        </div>
      </section>
    </template>
  </div>
</template>

<style scoped>
.admin-page {
  display: flex;
  flex-direction: column;
  gap: 18px;
  padding-bottom: 4px;
  animation: rise-in 0.4s var(--ease) both;
}
.page-head h1 {
  margin-top: 6px;
  font-size: 32px;
  line-height: 1.1;
  font-weight: 800;
  letter-spacing: -0.035em;
}
.page-head p {
  margin-top: 7px;
  font-size: 13px;
  font-weight: 500;
  color: var(--muted);
}
.card {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 20px;
  border-radius: 24px;
  background: var(--card);
  border: 1px solid var(--stroke);
  box-shadow: var(--shadow-card), inset 0 1px 0 rgba(255, 255, 255, 0.05);
}
.denied {
  flex-direction: row;
  align-items: center;
  flex-wrap: wrap;
}
.denied p {
  margin-top: 3px;
  font-size: 12px;
  color: var(--muted);
}
.card-ico {
  flex: none;
  width: 38px;
  height: 38px;
  display: grid;
  place-items: center;
  border-radius: 13px;
  background: rgba(255, 233, 226, 0.08);
  border: 1px solid var(--stroke);
  color: var(--accent-2);
}
.card-ico.danger {
  background: rgba(255, 107, 107, 0.12);
  border-color: rgba(255, 130, 122, 0.26);
  color: #ffc9c2;
}
.card-head {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}
.card-head h2,
.card-head h3 {
  font-size: 15px;
  font-weight: 800;
  letter-spacing: -0.02em;
}
.card-head p {
  margin-top: 3px;
  font-size: 12px;
  line-height: 1.5;
  font-weight: 500;
  color: var(--muted);
}
.admin-banner {
  position: relative;
  display: flex;
  align-items: center;
  gap: 18px;
  flex-wrap: wrap;
  padding: 22px;
  border-radius: var(--radius-xl);
  overflow: hidden;
  background:
    radial-gradient(120% 160% at 8% 0%, rgba(255, 178, 122, 0.34) 0%, transparent 55%),
    linear-gradient(118deg, #7a2a45 0%, #5a1e38 48%, #3c1528 100%);
  border: 1px solid rgba(255, 226, 220, 0.14);
  box-shadow: 0 24px 50px -30px rgba(0, 0, 0, 0.8);
}
.banner-ico {
  flex: none;
  width: 58px;
  height: 58px;
  display: grid;
  place-items: center;
  border-radius: 20px;
  background: var(--grad-cream);
  color: #7a2233;
  box-shadow: 0 16px 30px -16px rgba(0, 0, 0, 0.7);
}
.banner-text {
  flex: 1 1 320px;
  min-width: 0;
}
.banner-chip {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 26px;
  padding: 0 11px;
  border-radius: 999px;
  background: rgba(111, 214, 176, 0.16);
  border: 1px solid rgba(111, 214, 176, 0.32);
  color: #b9f3da;
  font-size: 10.5px;
  font-weight: 800;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.live-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--mint);
  box-shadow: 0 0 0 3px rgba(111, 214, 176, 0.2);
  animation: pulse-soft 2.2s ease-in-out infinite;
}
.banner-text h2 {
  margin-top: 8px;
  font-size: 23px;
  font-weight: 800;
  letter-spacing: -0.03em;
  color: #fff8f3;
}
.banner-text p {
  margin-top: 5px;
  max-width: 520px;
  font-size: 12.5px;
  line-height: 1.55;
  color: rgba(255, 238, 230, 0.78);
}
.banner-meta {
  margin: 0;
  flex: 0 1 250px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 13px 15px;
  border-radius: 18px;
  background: rgba(30, 10, 20, 0.34);
  border: 1px solid rgba(255, 232, 224, 0.12);
}
.banner-meta div {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  font-size: 11.5px;
}
.banner-meta dt {
  flex: none;
  color: rgba(255, 238, 230, 0.55);
  font-weight: 600;
}
.banner-meta dd {
  margin: 0;
  min-width: 0;
  text-align: right;
  font-weight: 700;
  color: #fff4ee;
  word-break: break-all;
}
.banner-meta dd.mono {
  font-family: 'Cascadia Mono', 'Consolas', monospace;
  font-size: 9.5px;
  font-weight: 500;
  color: rgba(255, 238, 230, 0.78);
}
.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
}
.section-head h2 {
  font-size: 17px;
  font-weight: 800;
  letter-spacing: -0.025em;
}
.soon-chip,
.placeholder-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 11px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 800;
  letter-spacing: 0.03em;
  background: rgba(242, 193, 78, 0.12);
  border: 1px solid rgba(242, 193, 78, 0.28);
  color: #ffdca0;
}
.placeholder-pill {
  align-self: flex-start;
}
.admin-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
}
.admin-card {
  gap: 12px;
  background: var(--card);
}
.ghost-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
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
  transition: background 0.2s ease;
}
.ghost-btn:hover {
  background: rgba(255, 233, 226, 0.12);
}
@media (max-width: 1000px) {
  .admin-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
