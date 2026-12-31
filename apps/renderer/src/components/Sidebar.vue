<script setup lang="ts">
import { computed, nextTick, ref } from 'vue';
import AuraIcon from './AuraIcon.vue';
import Avatar from './Avatar.vue';
import { isAdmin, isBusy, logout, setPage, state, type PageId } from '../app/store';

const baseItems: Array<{ id: PageId; icon: string; label: string }> = [
  { id: 'home', icon: 'home', label: 'Главная' },
  { id: 'news', icon: 'news', label: 'Новости' },
  { id: 'pack', icon: 'cube', label: 'Моя сборка · Modrinth' },
  { id: 'downloads', icon: 'download', label: 'Загрузки и лог' },
  { id: 'profile', icon: 'user', label: 'Личный кабинет' },
  { id: 'settings', icon: 'settings', label: 'Настройки' },
];

const menuOpen = ref(false);
const avatarBtn = ref<HTMLButtonElement | null>(null);
const busy = computed(() => isBusy());
const admin = computed(() => isAdmin());
const items = computed(() => {
  const list: Array<{ id: PageId; icon: string; label: string }> = [];
  for (const item of baseItems) {
    if (item.id === 'profile' && !state.profile) continue;
    list.push(item);
    if (item.id === 'profile' && admin.value) list.push({ id: 'admin', icon: 'shield', label: 'Админ-панель' });
  }
  return list;
});
const hue = computed(() => {
  const name = state.profile?.name ?? '';
  return [...name].reduce((sum, ch) => sum + ch.charCodeAt(0), 0) % 360;
});

function go(page: PageId): void {
  menuOpen.value = false;
  setPage(page);
}

async function doLogout(): Promise<void> {
  menuOpen.value = false;
  await logout();
}

function closeMenu(returnFocus = false): void {
  if (!menuOpen.value) return;
  menuOpen.value = false;
  if (returnFocus) void nextTick(() => avatarBtn.value?.focus());
}
</script>

<template>
  <aside class="sidebar">
    <div class="logo" title="AuraLauncher">
      <svg width="40" height="40" viewBox="0 0 40 40" aria-hidden="true">
        <defs>
          <linearGradient id="logoGrad" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stop-color="#FF9A72" />
            <stop offset="0.55" stop-color="#F0555C" />
            <stop offset="1" stop-color="#D93A6C" />
          </linearGradient>
        </defs>
        <rect x="1" y="1" width="38" height="38" rx="13" fill="url(#logoGrad)" />
        <rect x="1" y="1" width="38" height="38" rx="13" fill="none" stroke="rgba(255,255,255,0.28)" />
        <path d="M22.6 8.2 11.4 22.6h6.9l-1.6 9.2 11.9-15.2h-6.9l.9-8.4z" fill="#FFF6EF" />
      </svg>
    </div>

    <nav class="nav" aria-label="Разделы">
      <button
        v-for="item in items"
        :key="item.id"
        class="nav-btn"
        :class="{ active: state.page === item.id }"
        :aria-label="item.label"
        :aria-current="state.page === item.id ? 'page' : undefined"
        :data-tip="item.label"
        @click="setPage(item.id)"
      >
        <AuraIcon :name="item.icon" :size="21" />
        <span v-if="item.id === 'downloads' && busy" class="nav-dot" />
      </button>
    </nav>

    <div class="rail-spacer" />

    <div
      class="rail-status"
      :class="{ online: Boolean(state.server) }"
      role="img"
      :aria-label="state.server ? 'Сервер на связи' : 'Нет связи с сервером'"
      :data-tip="state.server ? 'Сервер на связи' : 'Нет связи с сервером'"
    >
      <span class="dot" />
    </div>

    <div class="account" @keydown.esc="closeMenu(true)">
      <button
        ref="avatarBtn"
        class="avatar-btn"
        type="button"
        :aria-label="state.profile ? 'Аккаунт' : 'Гость'"
        :aria-expanded="menuOpen ? 'true' : 'false'"
        aria-controls="account-pop"
        :data-tip="state.profile ? state.profile.name : 'Войти'"
        @click="menuOpen = !menuOpen"
      >
        <Avatar
          v-if="state.profile"
          :name="state.profile.name"
          :hue="hue"
          :size="42"
          ring
          :skin-url="state.profile.skinUrl"
          :skin-model="state.profile.skinModel"
        />
        <span v-else class="guest-avatar large"><AuraIcon name="user" :size="19" /></span>
      </button>
      <div v-if="menuOpen" class="pop-backdrop" @click="closeMenu()" />
      <transition name="pop">
        <div v-if="menuOpen" id="account-pop" class="account-pop">
          <template v-if="state.profile">
            <div class="pop-head">
              <Avatar :name="state.profile.name" :hue="hue" :size="38" :skin-url="state.profile.skinUrl" :skin-model="state.profile.skinModel" />
              <div class="pop-name">
                <strong>{{ state.profile.name }}</strong>
                <span>
                  {{ admin ? 'Администратор' : state.mode === 'demo' ? 'Демо-аккаунт' : 'Аккаунт AuraCraft' }}
                </span>
              </div>
            </div>
            <button class="pop-item" type="button" @click="go('profile')">
              <AuraIcon name="user" :size="16" />
              Личный кабинет
            </button>
            <button v-if="admin" class="pop-item" type="button" @click="go('admin')">
              <AuraIcon name="shield" :size="16" />
              Админ-панель
            </button>
            <button class="pop-item pop-item--danger" type="button" :disabled="state.loggingOut" @click="doLogout">
              <AuraIcon name="logout" :size="16" />
              Выйти из аккаунта
            </button>
          </template>
          <template v-else>
            <div class="pop-head">
              <span class="guest-avatar"><AuraIcon name="user" :size="18" /></span>
              <div class="pop-name">
                <strong>Гость</strong>
                <span>Войдите, чтобы играть</span>
              </div>
            </div>
          </template>
        </div>
      </transition>
    </div>
  </aside>
</template>

<style scoped>
.sidebar {
  flex: none;
  width: 82px;
  margin: 16px 0 16px 16px;
  padding: 16px 0 14px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  border-radius: 28px;
  background: linear-gradient(180deg, rgba(54, 19, 29, 0.86), rgba(31, 10, 17, 0.9));
  border: 1px solid var(--stroke);
  box-shadow: 0 24px 50px -30px rgba(0, 0, 0, 0.8), inset 0 1px 0 rgba(255, 255, 255, 0.05);
  backdrop-filter: blur(18px);
  position: relative;
  z-index: 20;
}
.logo {
  margin-bottom: 10px;
  filter: drop-shadow(0 10px 18px rgba(240, 85, 92, 0.35));
}
.nav {
  display: flex;
  flex-direction: column;
  gap: 8px;
  align-items: center;
}
.nav-btn {
  width: 46px;
  height: 46px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 16px;
  background: transparent;
  color: rgba(252, 228, 222, 0.5);
  cursor: pointer;
  position: relative;
  transition: color 0.2s ease, background 0.2s ease, transform 0.2s var(--ease);
}
.nav-btn:hover {
  color: var(--text);
  background: rgba(255, 232, 226, 0.07);
}
.nav-btn:active {
  transform: scale(0.93);
}
.nav-btn.active {
  color: #fff;
  background: var(--grad-accent);
  box-shadow: 0 12px 22px -10px rgba(240, 85, 92, 0.8), inset 0 1px 0 rgba(255, 255, 255, 0.3);
}
.nav-dot {
  position: absolute;
  top: 8px;
  right: 8px;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #ffd36b;
  border: 2px solid #33121d;
}
.rail-spacer {
  flex: 1;
}
.rail-status {
  width: 36px;
  height: 36px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  background: rgba(255, 232, 226, 0.05);
  position: relative;
}
.rail-status .dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #8a6a72;
}
.rail-status.online .dot {
  background: var(--mint);
  box-shadow: 0 0 0 4px rgba(111, 214, 176, 0.16), 0 0 12px rgba(111, 214, 176, 0.8);
  animation: pulse-soft 2.4s ease-in-out infinite;
}
.account {
  position: relative;
  margin-top: 2px;
}
.avatar-btn {
  border: 0;
  padding: 0;
  background: transparent;
  border-radius: 50%;
  cursor: pointer;
  flex: none;
}
.guest-avatar {
  display: inline-grid;
  place-items: center;
  width: 38px;
  height: 38px;
  border-radius: 50%;
  background: rgba(255, 232, 226, 0.09);
  color: var(--muted);
  flex: none;
}
.guest-avatar.large {
  width: 42px;
  height: 42px;
  border: 1px solid var(--stroke-strong);
}
.pop-backdrop {
  position: fixed;
  inset: 0;
  z-index: 40;
}
.account-pop {
  position: absolute;
  left: 60px;
  bottom: 0;
  width: 236px;
  padding: 14px;
  border-radius: 20px;
  background: linear-gradient(160deg, #5b2534, #37131f);
  border: 1px solid var(--stroke-strong);
  box-shadow: 0 26px 50px -20px rgba(0, 0, 0, 0.85);
  z-index: 50;
}
.pop-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 2px 2px 12px;
}
.pop-name {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.pop-name strong {
  font-size: 14px;
  font-weight: 800;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.pop-name span {
  font-size: 11.5px;
  color: var(--muted);
}
.pop-item {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 12px;
  margin-top: 6px;
  border-radius: 12px;
  border: 0;
  background: rgba(255, 232, 226, 0.07);
  color: var(--text);
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
  transition: background 0.2s ease;
}
.pop-item:hover:not(:disabled) {
  background: rgba(255, 232, 226, 0.13);
}
.pop-item--danger:hover:not(:disabled) {
  background: rgba(255, 110, 110, 0.18);
  color: #ffd9d4;
}
.pop-item:disabled {
  opacity: 0.6;
  cursor: default;
}
.pop-enter-active,
.pop-leave-active {
  transition: opacity 0.18s ease, transform 0.2s var(--ease);
}
.pop-enter,
.pop-leave-to {
  opacity: 0;
  transform: translateY(6px) scale(0.97);
}

/* CSS tooltips on the rail */
[data-tip] {
  position: relative;
}
[data-tip]::after {
  content: attr(data-tip);
  position: absolute;
  left: calc(100% + 14px);
  top: 50%;
  transform: translateY(-50%) translateX(-4px);
  padding: 6px 10px;
  border-radius: 10px;
  background: #200a12;
  border: 1px solid var(--stroke-strong);
  color: var(--text);
  font-size: 11.5px;
  font-weight: 600;
  white-space: nowrap;
  opacity: 0;
  pointer-events: none;
  transition: opacity 0.16s ease, transform 0.16s ease;
  z-index: 60;
  box-shadow: 0 10px 24px -12px rgba(0, 0, 0, 0.7);
}
[data-tip]:hover::after,
[data-tip]:focus-visible::after {
  opacity: 1;
  transform: translateY(-50%) translateX(0);
  transition-delay: 0.15s;
}
.account [data-tip]::after {
  display: none;
}
</style>
