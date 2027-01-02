<script setup lang="ts">
import { computed, nextTick, reactive, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import AuraIcon from './AuraIcon.vue';
import HeroArt from './HeroArt.vue';
import { quality, useLive } from '../app/live';
import { setPage, showToast, isBusy, play, refreshServer, state, stopGame, submitLogin, submitRegister } from '../app/store';

const { ping, measured, bridge } = useLive();
async function openTelegram() {
  try { await invoke('open_telegram'); }
  catch { showToast('Не удалось открыть Telegram', 'error'); }
}

const form = reactive({ login: '', password: '', confirm: '', invite: '', otp: '' });
const authMode = ref<'login' | 'register'>('login');
const confirmError = ref('');
const loginTab = ref<HTMLButtonElement | null>(null);
const registerTab = ref<HTMLButtonElement | null>(null);
const localError = computed(() => {
  if (confirmError.value) return confirmError.value;
  return authMode.value === 'register' ? state.registerError : state.loginError;
});

function switchAuthMode(mode: 'login' | 'register'): void {
  if (authMode.value === mode || state.loginPending) return;
  authMode.value = mode;
  confirmError.value = '';
  state.loginError = '';
  state.registerError = '';
  form.confirm = '';
}

function onAuthTabsKeydown(event: KeyboardEvent): void {
  if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)) return;
  event.preventDefault();
  if (state.loginPending) return;
  let next: 'login' | 'register';
  if (event.key === 'Home') next = 'login';
  else if (event.key === 'End') next = 'register';
  else next = authMode.value === 'login' ? 'register' : 'login';
  switchAuthMode(next);
  void nextTick(() => (next === 'login' ? loginTab.value : registerTab.value)?.focus());
}

const server = computed(() => state.server);
const busy = computed(() => isBusy());

const percent = computed(() => {
  const progress = state.launch.progress;
  if (!progress || progress.total <= 0) return 0;
  return Math.max(0, Math.min(100, Math.round((progress.current / progress.total) * 100)));
});

const launchActive = computed(() => busy.value);

const label = computed(() => {
  switch (state.launch.status) {
    case 'preparing':
    case 'downloading':
    case 'launching':
      return 'Отменить';
    case 'running':
      return 'Остановить';
    case 'stopping':
      return 'Остановка…';
    case 'error':
      return 'Повторить запуск';
    default:
      return 'Играть';
  }
});

const icon = computed(() => {
  switch (state.launch.status) {
    case 'preparing':
    case 'downloading':
    case 'launching':
    case 'stopping':
      return 'refresh';
    case 'running':
      return 'stop';
    default:
      return 'play';
  }
});

const spinning = computed(() => ['preparing', 'downloading', 'launching', 'stopping'].includes(state.launch.status));

const primaryDisabled = computed(() => state.launch.status === 'stopping');

function onPrimary(): void {
  const status = state.launch.status;
  if (status === 'running' || status === 'stopping' || busy.value) {
    void stopGame();
  } else {
    void play();
  }
}

async function onLogin(): Promise<void> {
  if (state.loginPending) return;
  confirmError.value = '';
  if (authMode.value === 'register') {
    if (form.password !== form.confirm) {
      confirmError.value = 'Пароли не совпадают';
      return;
    }
    const code=form.invite.trim();
    const otp=form.otp.trim();
    form.otp='';
    const created = await submitRegister(form.login, form.password, code.startsWith('R-') && otp ? code+'.'+otp : code);
    if (created) {
      form.invite = '';
      form.password = '';
      form.confirm = '';
    }
    return;
  }
  const ok = await submitLogin(form.login, form.password);
  if (ok) form.password = '';
}
</script>

<template>
  <section class="hero" :class="{ 'hero--login': !state.profile, 'hero--busy': busy && state.launch.status !== 'running' }">
    <HeroArt class="art" />
    <div class="shade" />

    <div class="hero-body">
      <!-- Signed in: server hero -->
      <template v-if="state.profile">
        <div class="chips">
          <span class="chip chip--solid">
            <AuraIcon name="gamepad" :size="13" />
            {{ server?.tags?.[0] ?? 'Fabric' }}
          </span>
          <span class="chip">{{ server?.version ?? state.config.version }}</span>
          <span class="chip" :title="'Minecraft · ' + quality(ping).label">
            <i class="signal" :style="{ background: quality(ping).color }" />
            {{ !measured ? 'Проверка…' : ping == null ? 'Игра недоступна' : ping + ' мс' }}
          </span>
          <button type="button" class="chip map-link" @click="setPage('map')"><AuraIcon name="map" :size="14" /> Карта мира</button>
          <span v-if="server" class="chip" title="AuraBridge доступен">
            <span class="live" />
            {{ server.online }} / {{ server.maxOnline }} онлайн
          </span>
        </div>

        <template v-if="server">
          <h1 class="title">{{ server.name }}</h1>
          <p class="tagline">{{ server.tagline }}</p>
          <p class="desc">
            <a class="telegram-link" href="https://t.me/+gJBp2bgvWLNkYmQy" @click.prevent="openTelegram">
              Наш телеграмм канал
            </a>
          </p>
        </template>
        <template v-else>
          <h1 class="title">AuraCraft</h1>
          <p class="tagline">{{ bridge === false ? 'AuraBridge недоступен' : 'Проверяем AuraBridge…' }}</p>
          <p class="desc">Не удалось получить данные сервера. Проверьте подключение или адрес API в настройках.</p>
          <div class="hero-actions">
            <button class="play-btn" type="button" @click="refreshServer">
              <span class="play-ico"><AuraIcon name="refresh" :size="17" /></span>
              Повторить
            </button>
          </div>
        </template>

        <template v-if="server">
          <div class="hero-actions">
            <button
              class="play-btn"
              :class="{ 'play-btn--stop': state.launch.status === 'running' }"
              type="button"
              :disabled="primaryDisabled"
              @click="onPrimary"
            >
              <span class="play-ico"><AuraIcon :name="icon" :size="18" :class="{ spin: spinning }" /></span>
              {{ label }}
            </button>
            <span v-if="server.port" class="addr" :title="`${server.host}:${server.port}`">
              <AuraIcon name="server" :size="15" />
              {{ server.host }}:{{ server.port }}
            </span>
            <span v-else class="addr">Игровой порт не задан</span>
          </div>

          <div v-if="launchActive" class="hero-progress">
            <div class="bar" :class="{ indeterminate: state.launch.status === 'downloading' && !state.launch.progress }">
              <span :style="{ width: `${state.launch.status === 'downloading' ? Math.max(percent, 4) : 100}%` }" />
            </div>
            <span class="status-text">{{ state.launch.message }}<template v-if="state.launch.progress && state.launch.progress.total > 0"> · {{ percent }}%</template></span>
          </div>

          <div v-if="state.launch.status === 'error' && state.launch.error" class="hero-error">
            <AuraIcon name="alert" :size="15" />
            <span>{{ state.launch.error }}</span>
          </div>
        </template>
      </template>

      <!-- Guest: login / registration form -->
      <template v-else>
        <div class="chips">
          <span class="chip chip--solid">
            <AuraIcon :name="authMode === 'login' ? 'shield' : 'user'" :size="13" />
            {{ authMode === 'login' ? 'Вход в аккаунт' : 'Регистрация' }}
          </span>
          <span v-if="state.mode === 'demo'" class="chip">Демо-режим</span>
        </div>
        <h1 class="title">{{ authMode === 'login' ? 'Добро пожаловать' : 'Подтвердить' }}</h1>
        <p class="desc desc--login">
          {{
            state.mode === 'demo'
              ? 'Войдите в демо-аккаунт или создайте новый.'
              : authMode === 'login'
                ? 'Введите ник и пароль PAL. Для автовхода на сервер нажмите «Играть».'
                : 'Введите пароль PAL. Для нового аккаунта или сброса по коду задайте новый пароль от 6 символов без пробелов.'
          }}
        </p>

        <div class="auth-tabs" role="tablist" aria-label="Вход или регистрация" @keydown="onAuthTabsKeydown">
          <button
            ref="loginTab"
            class="auth-tab"
            :class="{ active: authMode === 'login' }"
            type="button"
            role="tab"
            :aria-selected="authMode === 'login' ? 'true' : 'false'"
            :tabindex="authMode === 'login' ? 0 : -1"
            :disabled="state.loginPending"
            @click="switchAuthMode('login')"
          >
            Вход
          </button>
          <button
            ref="registerTab"
            class="auth-tab"
            :class="{ active: authMode === 'register' }"
            type="button"
            role="tab"
            :aria-selected="authMode === 'register' ? 'true' : 'false'"
            :tabindex="authMode === 'register' ? 0 : -1"
            :disabled="state.loginPending"
            @click="switchAuthMode('register')"
          >
            Регистрация
          </button>
        </div>

        <form class="login-form" :class="{ 'login-form--register': authMode === 'register' }" @submit.prevent="onLogin">
          <v-text-field
            v-model="form.login"
            class="aura-input login-field"
            outlined
            dense
            hide-details="auto"
            placeholder="Логин"
            aria-label="Логин"
            autocomplete="username"
            spellcheck="false"
            :disabled="state.loginPending"
          />
          <v-text-field
            v-model="form.password"
            class="aura-input login-field"
            outlined
            dense
            hide-details="auto"
            type="password"
            placeholder="Пароль"
            aria-label="Пароль"
            :autocomplete="authMode === 'login' ? 'current-password' : 'new-password'"
            :disabled="state.loginPending"
          />
          <v-text-field
            v-if="authMode === 'register'"
            v-model="form.confirm"
            class="aura-input login-field"
            outlined
            dense
            hide-details="auto"
            type="password"
            placeholder="Повторите пароль"
            aria-label="Повторите пароль"
            autocomplete="new-password"
            :disabled="state.loginPending"
          />
          <v-text-field v-if="authMode === 'register' && state.settings?.apiBaseUrl === 'https://1.msk.game.apexnodes.xyz:24388'"
            v-model="form.invite" class="aura-input login-field" outlined dense hide-details="auto"
            placeholder="Код от администратора" aria-label="Код приглашения или сброса" autocomplete="one-time-code" :disabled="state.loginPending" />
          <v-text-field v-if="authMode==='register' && form.invite.trim().startsWith('R-')" v-model="form.otp"
            class="aura-input login-field" outlined dense hide-details="auto" type="password" inputmode="numeric"
            maxlength="6" placeholder="Код 2FA PAL, если включена" aria-label="Код 2FA PAL" autocomplete="one-time-code" :disabled="state.loginPending" />
          <button class="play-btn login-btn" type="submit" :disabled="state.loginPending">
            <span class="play-ico">
              <AuraIcon :name="state.loginPending ? 'refresh' : authMode === 'login' ? 'play' : 'check'" :size="18" :class="{ spin: state.loginPending }" />
            </span>
            {{ state.loginPending ? (authMode === 'login' ? 'Входим…' : 'Создаём…') : authMode === 'login' ? 'Войти' : 'Создать аккаунт' }}
          </button>
        </form>

        <div v-if="localError" class="hero-error">
          <AuraIcon name="alert" :size="15" />
          <span>{{ localError }}</span>
        </div>
        <p v-if="state.mode === 'demo'" class="hint">
          Демо-режим: логин 3–16 символов (буквы, цифры, «_»), пароль от 6 символов.<template v-if="authMode === 'login'">
            Админ-аккаунты: <b>Admin</b> / <code>AuraAdmin2026!</code> и <b>Owner</b> / <code>AuraOwner2026!</code></template>
        </p>
      </template>
    </div>
  </section>
</template>

<style scoped>
.hero {
  position: relative;
  min-height: 304px;
  border-radius: var(--radius-xl);
  overflow: hidden;
  background:
    radial-gradient(120% 150% at 8% 0%, rgba(255, 160, 120, 0.55) 0%, transparent 55%),
    linear-gradient(118deg, #e45a4f 0%, #d9485c 44%, #a53053 78%, #7a2447 100%);
  box-shadow: 0 30px 60px -32px rgba(224, 70, 90, 0.7), inset 0 1px 0 rgba(255, 255, 255, 0.22);
  isolation: isolate;
}
.art {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  z-index: 0;
}
.shade {
  position: absolute;
  inset: 0;
  z-index: 1;
  background:
    linear-gradient(90deg, rgba(157, 40, 62, 0.92) 0%, rgba(170, 48, 64, 0.72) 32%, rgba(190, 60, 70, 0.18) 58%, transparent 76%),
    linear-gradient(0deg, rgba(80, 20, 40, 0.35), transparent 45%);
  pointer-events: none;
}
.hero-body {
  position: relative;
  z-index: 2;
  padding: 24px 28px 24px 30px;
  max-width: 62%;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 7px;
  animation: rise-in 0.5s var(--ease) both;
}
.signal { width:8px; height:8px; border-radius:50%; }
.map-link:hover { background:#762236; }
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
  margin-bottom: 4px;
}
.chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 27px;
  padding: 0 11px;
  border-radius: 999px;
  background: rgba(58, 14, 28, 0.34);
  border: 1px solid rgba(255, 236, 226, 0.22);
  color: #fff4ee;
  font-size: 11.5px;
  font-weight: 700;
  backdrop-filter: blur(6px);
}
.chip--solid {
  background: #fff3e4;
  color: #7b2434;
  border-color: transparent;
}
.live {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #9ff3c9;
  box-shadow: 0 0 0 3px rgba(159, 243, 201, 0.22);
  animation: pulse-soft 2.2s ease-in-out infinite;
}
.title {
  font-size: 50px;
  line-height: 1.02;
  font-weight: 800;
  letter-spacing: -0.035em;
  color: #fff8f3;
  text-shadow: 0 10px 30px rgba(90, 20, 36, 0.35);
}
.tagline {
  font-size: 15px;
  font-weight: 700;
  color: #ffe3d2;
  margin-top: -1px;
}
.desc {
  max-width: 420px;
  font-size: 12.5px;
  line-height: 1.55;
  font-weight: 500;
  color: rgba(255, 238, 230, 0.82);
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.telegram-link {
  color: #fff6ee;
  font-weight: 700;
  text-decoration: underline;
  text-underline-offset: 3px;
  cursor: pointer;
}
.telegram-link:hover { color: #ffdfb6; }
.telegram-link:focus-visible { outline: 2px solid currentColor; outline-offset: -1px; }
.hero-actions {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-top: 10px;
  flex-wrap: wrap;
}
.play-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  height: 50px;
  padding: 0 8px;
  border: 0;
  border-radius: 999px;
  background: #fff6ee;
  color: #7a2233;
  font-size: 14.5px;
  font-weight: 800;
  letter-spacing: -0.01em;
  cursor: pointer;
  box-shadow: 0 16px 28px -14px rgba(58, 12, 26, 0.7), inset 0 1px 0 #fff;
  transition: transform 0.22s var(--ease), box-shadow 0.22s var(--ease), background 0.22s ease;
}
.play-btn:hover:not(:disabled) {
  transform: translateY(-2px);
  background: #ffffff;
  box-shadow: 0 20px 34px -14px rgba(58, 12, 26, 0.8), inset 0 1px 0 #fff;
}
.play-btn:active:not(:disabled) {
  transform: translateY(0) scale(0.98);
}
.play-btn:disabled {
  opacity: 0.65;
  cursor: default;
  transform: none;
}
.play-btn--stop {
  background: linear-gradient(135deg, #3d1424, #2a0d18);
  color: #ffe9e2;
  box-shadow: 0 16px 28px -14px rgba(20, 4, 10, 0.8), inset 0 1px 0 rgba(255, 255, 255, 0.14);
}
.play-btn--stop:hover:not(:disabled) {
  background: linear-gradient(135deg, #4a182b, #33101d);
}
.play-ico {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  border-radius: 50%;
  background: var(--grad-accent);
  color: #fff;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.35);
}
.play-btn--stop .play-ico {
  background: rgba(255, 233, 226, 0.14);
  color: #ffd9cf;
  box-shadow: none;
}
.addr {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  max-width: 260px;
  padding: 8px 12px;
  border-radius: 999px;
  background: rgba(50, 12, 24, 0.32);
  border: 1px solid rgba(255, 236, 226, 0.16);
  color: #ffe9df;
  font-size: 11.5px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.hero-progress {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  max-width: 430px;
  margin-top: 4px;
}
.bar {
  flex: 1;
  height: 5px;
  border-radius: 999px;
  background: rgba(46, 10, 22, 0.4);
  overflow: hidden;
}
.bar span {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: linear-gradient(90deg, #fff3e4, #ffd2a6);
  transition: width 0.35s ease;
}
.bar.indeterminate span {
  animation: pulse-soft 1.4s ease-in-out infinite;
}
.status-text {
  font-size: 11px;
  font-weight: 600;
  color: rgba(255, 238, 230, 0.86);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 240px;
}
.hero-error {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  margin-top: 6px;
  max-width: 440px;
  padding: 8px 11px;
  border-radius: 12px;
  background: rgba(45, 10, 20, 0.42);
  border: 1px solid rgba(255, 200, 190, 0.24);
  color: #ffe0d8;
  font-size: 11.5px;
  font-weight: 600;
  line-height: 1.45;
}
.hero-error .aura-icon {
  margin-top: 1px;
  flex: none;
}
/* ---- login variant ---- */
.hero--login .shade {
  background:
    linear-gradient(90deg, rgba(120, 30, 50, 0.95) 0%, rgba(150, 42, 60, 0.82) 40%, rgba(180, 56, 68, 0.4) 64%, rgba(180, 56, 68, 0.12) 100%),
    linear-gradient(0deg, rgba(80, 20, 40, 0.35), transparent 45%);
}
.hero--login .art {
  opacity: 0.9;
}
.hero--login .hero-body {
  max-width: 68%;
  min-height: 304px;
  justify-content: center;
}
.hero--login .title {
  font-size: 40px;
}
.desc--login {
  -webkit-line-clamp: 2;
  max-width: 400px;
}
.login-form {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
  margin-top: 12px;
  width: 100%;
  max-width: 620px;
}
.login-field {
  flex: 1 1 150px;
  min-width: 0;
}
.login-form--register {
  max-width: 680px;
}
.auth-tabs {
  display: inline-flex;
  gap: 4px;
  margin-top: 8px;
  padding: 4px;
  border-radius: 999px;
  background: rgba(40, 10, 20, 0.38);
  border: 1px solid rgba(255, 232, 224, 0.18);
}
.auth-tab {
  height: 32px;
  padding: 0 16px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: rgba(255, 238, 230, 0.72);
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
  transition: background 0.2s ease, color 0.2s ease;
}
.auth-tab:hover:not(:disabled) {
  color: #fff;
}
.auth-tab.active {
  background: #fff3e4;
  color: #7b2434;
  box-shadow: 0 8px 16px -10px rgba(40, 10, 20, 0.8);
}
.auth-tab:disabled {
  opacity: 0.6;
  cursor: default;
}
.login-btn {
  flex: none;
}
.hint {
  margin-top: 4px;
  max-width: 520px;
  font-size: 11px;
  line-height: 1.55;
  font-weight: 500;
  color: rgba(255, 238, 230, 0.66);
}
.hint b {
  color: #fff3e4;
  font-weight: 700;
}
.hint code {
  padding: 1px 5px;
  border-radius: 5px;
  background: rgba(40, 10, 20, 0.42);
  font-family: 'Cascadia Mono', 'Consolas', monospace;
  font-size: 10px;
  color: #ffe3d2;
  white-space: nowrap;
}
.hero--login :deep(.v-text-field__details) {
  display: none;
}
.hero--login :deep(.login-field .v-input__slot) {
  margin-bottom: 0 !important;
  min-height: 50px !important;
  background: rgba(40, 10, 20, 0.42) !important;
  border-radius: 16px;
}
.hero--login :deep(.login-field fieldset) {
  border-color: rgba(255, 232, 224, 0.26);
}
.hero--login :deep(.login-field input)::placeholder {
  color: rgba(255, 236, 228, 0.62);
}

@media (max-width: 1220px) {
  .hero-body {
    max-width: 70%;
  }
  .title {
    font-size: 44px;
  }
  .desc {
    -webkit-line-clamp: 2;
  }
  .hero--login .hero-body {
    max-width: 78%;
  }
}
</style>
