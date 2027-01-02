<script setup lang="ts">
import RecoveryCenter from '../components/RecoveryCenter.vue'
import { computed, reactive, ref, watch } from 'vue';
import type { Settings } from '@aura/shared';
import AuraIcon from '../components/AuraIcon.vue';
import Avatar from '../components/Avatar.vue';
import { formatHours } from '../app/format';
import { cleanError, showToast, logout, saveSettings, setPage, state } from '../app/store';

function fromState(): Settings {
  return { ...state.settings };
}

const form = reactive<Settings>(fromState());
const localError = ref('');

watch(
  () => state.settings,
  () => {
    Object.assign(form, fromState());
  },
  { deep: true },
);

const dirty = computed(() => JSON.stringify(form) !== JSON.stringify(state.settings));
const hue = computed(() => {
  const name = state.profile?.name ?? '';
  return [...name].reduce((sum, ch) => sum + ch.charCodeAt(0), 0) % 360;
});

const memoryLabel = computed(() => `${new Intl.NumberFormat('ru-RU').format(form.memoryMb)} МБ`);

const apiError = computed(() => {
  const url = form.apiBaseUrl.trim();
  if (!url) return '';
  return /^https?:\/\/[^\s/]+/i.test(url) ? '' : 'Адрес должен начинаться с http:// или https://';
});

function reset(): void {
  Object.assign(form, fromState());
  localError.value = '';
  state.settingsError = '';
}

async function save(): Promise<void> {
  localError.value = '';
  if (apiError.value) {
    localError.value = apiError.value;
    return;
  }
  const ok = await saveSettings({
    memoryMb: Math.min(16384, Math.max(1024, Math.round(Number(form.memoryMb) || 4096))),
    apiBaseUrl: form.apiBaseUrl.trim().replace(/\/+$/, ''),
    javaPath: form.javaPath.trim(),
    minimizeOnLaunch: Boolean(form.minimizeOnLaunch),
  });
  if (ok) Object.assign(form, fromState());
}

const credentials = reactive({ current: '', next: '', confirm: '', pending: false, error: '' });
async function changePassword() {
  if (credentials.pending) return;
  if (credentials.next !== credentials.confirm) {
    credentials.error = 'Новые пароли не совпадают';
    return;
  }
  credentials.pending = true;
  credentials.error = '';
  try {
    await window.aura.changePassword(credentials.current, credentials.next);
    await doLogout();
    showToast('Пароль PAL изменён. Войдите с новым паролем.');
  } catch (error) {
    credentials.error = cleanError(error);
  } finally {
    credentials.current = credentials.next = credentials.confirm = '';
    credentials.pending = false;
  }
}

async function doLogout(): Promise<void> {
  await logout();
  setPage('home');
}
</script>

<template>
  <div class="settings-page">
    <header class="page-head">
      <span class="eyebrow">Настройки</span>
      <h1>Параметры лаунчера</h1>
      <p>Память, Java и подключение к API. Всё сохраняется локально на этом компьютере.</p>
    </header>
    <RecoveryCenter/>

    <div class="settings-grid">
      <div class="column">
        <section class="card">
          <div class="card-head">
            <span class="card-ico"><AuraIcon name="cpu" :size="18" /></span>
            <div>
              <h2>Производительность</h2>
              <p>Сколько оперативной памяти выделять игре.</p>
            </div>
          </div>

          <div class="field">
            <div class="field-top">
              <label>Оперативная память</label>
              <span class="value-chip">{{ memoryLabel }}</span>
            </div>
            <v-slider
              v-model="form.memoryMb"
              :min="1024"
              :max="16384"
              :step="512"
              color="#F0645C"
              track-color="rgba(255,232,226,0.18)"
              hide-details
              aria-label="Оперативная память для Minecraft, в мегабайтах"
              class="memory-slider"
            />
            <div class="range-labels">
              <span>1 ГБ</span>
              <span>Рекомендуем 4–6 ГБ для сервера с Fabric</span>
              <span>16 ГБ</span>
            </div>
          </div>

          <div class="switch-row">
            <div>
              <strong>Сворачивать лаунчер при запуске игры</strong>
              <span>Окно лаунчера спрячется в панель задач, когда Minecraft начнёт загружаться.</span>
            </div>
            <v-switch
              v-model="form.minimizeOnLaunch"
              color="#F0645C"
              hide-details
              inset
              aria-label="Сворачивать лаунчер при запуске игры"
              class="aura-switch"
            />
          </div>
        </section>

        <section class="card">
          <div class="card-head">
            <span class="card-ico"><AuraIcon name="flame" :size="18" /></span>
            <div>
              <h2>Java</h2>
              <p>
                Лаунчер сам скачает Temurin JRE {{ state.config.javaMajor }} в общий кэш. Путь нужен, только если
                хотите использовать свою Java {{ state.config.javaMajor }}.
              </p>
            </div>
          </div>
          <div class="field">
            <label for="java-path">Свой путь к java.exe <span class="opt">необязательно</span></label>
            <v-text-field
              id="java-path"
              v-model="form.javaPath"
              class="aura-input"
              outlined
              dense
              hide-details="auto"
              placeholder="Например, C:\Program Files\Eclipse Adoptium\jre-25\bin\java.exe"
              spellcheck="false"
            />
            <p class="hint">Если указать Java другой версии, запуск остановится с понятной ошибкой. Оставьте поле пустым — и лаунчер всё сделает сам.</p>
          </div>
        </section>

        <section class="card">
          <div class="card-head">
            <span class="card-ico"><AuraIcon name="server" :size="18" /></span>
            <div>
              <h2>Подключение к API</h2>
              <p>Бэкенд авторизации и данных сервера. Пока его нет, работает встроенный демо-режим.</p>
            </div>
          </div>
          <div class="field">
            <label for="api-url">Базовый адрес API <span class="opt">пусто = демо-режим</span></label>
            <v-text-field
              id="api-url"
              v-model="form.apiBaseUrl"
              class="aura-input"
              outlined
              dense
              hide-details="auto"
              :error-messages="apiError"
              placeholder="https://api.aura-craft.example"
              spellcheck="false"
            />
            <p class="hint">
              Контракт: <code>POST /v1/auth/login</code>, <code>/v1/auth/register</code>, <code>/v1/auth/refresh</code>,
              <code>/v1/auth/logout</code>, <code>PATCH /v1/profile</code>, <code>GET /v1/server</code>, <code>/v1/news</code>,
              <code>/v1/launcher/config</code>, <code>GET /v1/client/manifest</code>. Для входа через authlib-injector
              сервер логина должен вернуть <code>yggdrasilRoot</code>.
            </p>
          </div>
        </section>
      </div>

      <div class="column">
        <section class="card account-card">
          <div class="card-head">
            <span class="card-ico"><AuraIcon name="user" :size="18" /></span>
            <div>
              <h2>Аккаунт</h2>
              <p>Токены хранятся зашифрованными в главном процессе и не попадают в интерфейс.</p>
            </div>
          </div>

          <template v-if="state.profile">
            <div class="profile-row">
              <Avatar :name="state.profile.name" :hue="hue" :size="52" :skin-url="state.profile.skinUrl" :skin-model="state.profile.skinModel" />
              <div class="profile-text">
                <strong>{{ state.profile.name }}</strong>
                <code :title="state.profile.uuid">{{ state.profile.uuid }}</code>
              </div>
              <span v-if="state.profile.role === 'admin'" class="mode-pill admin">Админ</span>
              <span class="mode-pill" :class="{ demo: state.mode === 'demo' }">{{ state.mode === 'demo' ? 'Демо' : 'API' }}</span>
            </div>
            <details v-if="state.mode !== 'demo'" class="pal-password">
              <summary>Сменить пароль AuraLauncher и PAL</summary>
              <form @submit.prevent="changePassword">
                <p>От 6 до 128 символов без пробелов. После смены войдите заново.</p>
                <input v-model="credentials.current" class="aura-input" type="password" autocomplete="current-password" placeholder="Текущий пароль PAL" required maxlength="128" />
                <input v-model="credentials.next" class="aura-input" type="password" autocomplete="new-password" placeholder="Новый пароль" required minlength="6" maxlength="128" />
                <input v-model="credentials.confirm" class="aura-input" type="password" autocomplete="new-password" placeholder="Повторите новый пароль" required maxlength="128" />
                <span v-if="credentials.error" role="alert">{{ credentials.error }}</span>
                <button class="ghost-btn" type="submit" :disabled="credentials.pending">{{ credentials.pending ? 'Сохраняем…' : 'Сменить пароль' }}</button>
              </form>
            </details>
            <button class="ghost-danger" type="button" :disabled="state.loggingOut || credentials.pending" @click="doLogout">
              <AuraIcon name="logout" :size="15" />
              {{ state.loggingOut ? 'Выходим…' : 'Выйти из аккаунта' }}
            </button>
          </template>
          <template v-else>
            <p class="empty-text">Вы не вошли. Вернитесь на главную и войдите в аккаунт AuraCraft, чтобы играть.</p>
            <button class="ghost-btn" type="button" @click="setPage('home')">На главную</button>
          </template>
        </section>

        <section class="card">
          <div class="card-head">
            <span class="card-ico"><AuraIcon name="info" :size="18" /></span>
            <div>
              <h2>О лаунчере</h2>
              <p>AuraLauncher для сервера AuraCraft.</p>
            </div>
          </div>
          <dl class="about">
            <div><dt>Версия</dt><dd>{{ state.appVersion }}</dd></div>
            <div><dt>Версия игры</dt><dd>{{ state.server?.version ?? state.config.version }} (Fabric)</dd></div>
            <div><dt>Java</dt><dd>Temurin JRE {{ state.config.javaMajor }}</dd></div>
            <div><dt>Наиграно всего</dt><dd>{{ formatHours(state.stats.totalSeconds) }} ч</dd></div>
            <div><dt>Данные</dt><dd class="mono">{{ state.dataDir || '—' }}</dd></div>
            <div><dt>Кэш</dt><dd class="mono">{{ state.cacheDir || '—' }}</dd></div>
          </dl>
        </section>
      </div>
    </div>

    <transition name="fade">
      <div v-if="dirty || localError || state.settingsError" class="save-bar">
        <div class="save-msg">
          <AuraIcon :name="localError || state.settingsError ? 'alert' : 'info'" :size="16" />
          <span v-if="localError || state.settingsError">{{ localError || state.settingsError }}</span>
          <span v-else>Есть несохранённые изменения</span>
        </div>
        <div class="save-actions">
          <button class="ghost-btn" type="button" :disabled="state.settingsSaving" @click="reset">Отменить</button>
          <button class="primary-btn" type="button" :disabled="state.settingsSaving || Boolean(apiError)" @click="save">
            <AuraIcon :name="state.settingsSaving ? 'refresh' : 'check'" :size="15" :class="{ spin: state.settingsSaving }" />
            {{ state.settingsSaving ? 'Сохраняем…' : 'Сохранить настройки' }}
          </button>
        </div>
      </div>
    </transition>
  </div>
</template>

<style scoped>
.settings-page {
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
.settings-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
  gap: 16px;
  align-items: start;
}
.column {
  display: flex;
  flex-direction: column;
  gap: 16px;
  min-width: 0;
}
.card {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 20px;
  border-radius: 24px;
  background: var(--card);
  border: 1px solid var(--stroke);
  box-shadow: var(--shadow-card), inset 0 1px 0 rgba(255, 255, 255, 0.05);
}
.card-head {
  display: flex;
  align-items: flex-start;
  gap: 12px;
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
.card-head h2 {
  font-size: 15.5px;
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
.field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.field label,
.field-top label {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--text);
}
.opt {
  margin-left: 6px;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--faint);
}
.field-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.value-chip {
  padding: 4px 11px;
  border-radius: 999px;
  background: rgba(240, 100, 92, 0.16);
  border: 1px solid rgba(240, 100, 92, 0.3);
  color: #ffd0c2;
  font-size: 11.5px;
  font-weight: 800;
  font-variant-numeric: tabular-nums;
}
.memory-slider {
  margin: 2px 2px 0;
  padding: 0 6px;
}
.range-labels {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  font-size: 10.5px;
  font-weight: 500;
  color: var(--faint);
}
.range-labels span:nth-child(2) {
  text-align: center;
  color: var(--muted);
}
.switch-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 14px;
  border-radius: 16px;
  background: rgba(28, 10, 17, 0.28);
  border: 1px solid var(--stroke);
}
.switch-row div {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.switch-row strong {
  font-size: 12.5px;
  font-weight: 700;
}
.switch-row span {
  font-size: 11.5px;
  line-height: 1.45;
  font-weight: 500;
  color: var(--faint);
}
.aura-switch {
  flex: none;
  margin: 0;
  padding: 0;
}
.hint {
  font-size: 11.5px;
  line-height: 1.55;
  font-weight: 500;
  color: var(--faint);
}
.hint code {
  padding: 1px 5px;
  border-radius: 5px;
  background: rgba(255, 233, 226, 0.08);
  font-family: 'Cascadia Mono', 'Consolas', monospace;
  font-size: 10.5px;
  color: var(--muted);
  white-space: nowrap;
}
.profile-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px;
  border-radius: 16px;
  background: rgba(28, 10, 17, 0.28);
  border: 1px solid var(--stroke);
}
.profile-text {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.profile-text strong {
  font-size: 14px;
  font-weight: 800;
}
.profile-text code {
  font-family: 'Cascadia Mono', 'Consolas', monospace;
  font-size: 9.5px;
  line-height: 1.45;
  color: var(--faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.mode-pill {
  flex: none;
  padding: 4px 9px;
  border-radius: 999px;
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  background: rgba(111, 214, 176, 0.14);
  border: 1px solid rgba(111, 214, 176, 0.28);
  color: #a9eed0;
}
.mode-pill.demo {
  background: rgba(242, 193, 78, 0.14);
  border-color: rgba(242, 193, 78, 0.3);
  color: #ffd9a8;
}
.mode-pill.admin {
  background: rgba(240, 100, 92, 0.14);
  border-color: rgba(240, 100, 92, 0.3);
  color: #ffd0c2;
}
.empty-text {
  font-size: 12px;
  line-height: 1.55;
  color: var(--muted);
  font-weight: 500;
}
.ghost-btn,
.ghost-danger {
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
  transition: background 0.2s ease, transform 0.2s var(--ease);
}
.ghost-btn:hover:not(:disabled) {
  background: rgba(255, 233, 226, 0.12);
}
.ghost-btn:active:not(:disabled),
.ghost-danger:active:not(:disabled) {
  transform: scale(0.97);
}
.ghost-danger {
  align-self: flex-start;
  border-color: rgba(255, 130, 122, 0.24);
  background: rgba(255, 107, 107, 0.08);
  color: #ffc9c2;
}
.ghost-danger:hover:not(:disabled) {
  background: rgba(255, 107, 107, 0.16);
}
.ghost-btn:disabled,
.ghost-danger:disabled {
  opacity: 0.55;
  cursor: default;
}
.about {
  margin: 0;
  display: flex;
  flex-direction: column;
  gap: 9px;
}
.about div {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 14px;
  font-size: 12px;
}
.about dt {
  flex: none;
  color: var(--faint);
  font-weight: 600;
}
.about dd {
  margin: 0;
  min-width: 0;
  text-align: right;
  font-weight: 700;
  color: var(--text);
  word-break: break-word;
}
.about dd.mono {
  font-family: 'Cascadia Mono', 'Consolas', monospace;
  font-size: 10px;
  font-weight: 500;
  color: var(--muted);
  word-break: break-all;
}
.save-bar {
  position: sticky;
  bottom: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 14px 12px 18px;
  border-radius: 20px;
  background: linear-gradient(135deg, rgba(76, 28, 43, 0.96), rgba(43, 15, 26, 0.98));
  border: 1px solid var(--stroke-strong);
  box-shadow: 0 -10px 40px -20px rgba(0, 0, 0, 0.8), 0 20px 40px -24px rgba(0, 0, 0, 0.8);
  backdrop-filter: blur(14px);
  z-index: 10;
}
.save-msg {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  font-size: 12px;
  font-weight: 600;
  color: var(--muted);
}
.save-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}
.primary-btn {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 40px;
  padding: 0 18px;
  border: 0;
  border-radius: 999px;
  background: var(--grad-accent);
  color: #fff;
  font-size: 12.5px;
  font-weight: 800;
  cursor: pointer;
  box-shadow: 0 14px 24px -12px rgba(240, 85, 92, 0.85), inset 0 1px 0 rgba(255, 255, 255, 0.3);
  transition: transform 0.2s var(--ease), filter 0.2s ease;
}
.primary-btn:hover:not(:disabled) {
  transform: translateY(-1px);
  filter: brightness(1.06);
}
.primary-btn:disabled {
  opacity: 0.55;
  cursor: default;
  transform: none;
}
.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.2s ease, transform 0.22s var(--ease);
}
.fade-enter,
.fade-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
.pal-password summary { cursor: pointer; font-weight: 700; }
.pal-password form { display: grid; gap: 10px; margin-top: 12px; }
.pal-password input {
  width: 100%; padding: 10px 12px; color: inherit; background: rgba(0,0,0,.14);
  border: 1px solid rgba(255,255,255,.25); border-radius: 12px;
}
.pal-password input:focus { outline: 2px solid #ffad95; }
.pal-password p, .pal-password span { font-size: 13px; }
.pal-password span { color: #ffad95; }
</style>
