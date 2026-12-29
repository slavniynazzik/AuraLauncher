<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import type { ProfilePatch, SkinModel } from '@aura/shared';
import AuraIcon from '../components/AuraIcon.vue';
import SkinFace from '../components/SkinFace.vue';
import { formatHours } from '../app/format';
import { isPreviewableSkinUrl } from '../app/skin';
import { cleanError, saveProfile, setPage, state } from '../app/store';

const MAX_SKIN_BYTES = 280_000;
const fileInput = ref<HTMLInputElement | null>(null);
const classicBtn = ref<HTMLButtonElement | null>(null);
const slimBtn = ref<HTMLButtonElement | null>(null);
const pendingFile = ref<string | null>(null);
const pendingRemove = ref(false);
const urlInput = ref('');
const model = ref<SkinModel>('classic');
const localError = ref('');

const profile = computed(() => state.profile);
const hue = computed(() => {
  const name = profile.value?.name ?? '';
  return [...name].reduce((sum, ch) => sum + ch.charCodeAt(0), 0) % 360;
});

function syncFromProfile(): void {
  pendingFile.value = null;
  pendingRemove.value = false;
  urlInput.value = '';
  model.value = profile.value?.skinModel ?? 'classic';
  localError.value = '';
}

watch(
  () => profile.value?.uuid,
  () => syncFromProfile(),
);

watch(
  () => profile.value?.skinUrl,
  () => {
    pendingFile.value = null;
    pendingRemove.value = false;
    urlInput.value = '';
  },
);

const pendingUrl = computed(() => urlInput.value.trim());
const validPendingUrl = computed(() => /^https:\/\/[^\s]+$/i.test(pendingUrl.value));
const savedSkinPreviewUrl = computed(() => {
  if (pendingRemove.value) return '';
  const saved = profile.value?.skinUrl ?? '';
  return isPreviewableSkinUrl(saved) ? saved : '';
});
const savedSkinHasPreview = computed(() => isPreviewableSkinUrl(profile.value?.skinUrl));
// Only inline PNG data URLs can be loaded under the launcher CSP; https links
// and half-typed URLs must never reach CSS `url(...)` (CSP violation / broken image).
const previewUrl = computed(() => pendingFile.value || savedSkinPreviewUrl.value);
const modelHint = computed(() => (model.value === 'slim' ? 'Slim (Alex): руки 3 пикселя' : 'Classic (Steve): руки 4 пикселя'));
const savedModelLabel = computed(() => ((profile.value?.skinModel ?? 'classic') === 'slim' ? 'Slim' : 'Classic'));

function setModel(next: SkinModel): void {
  if (state.profileSaving) return;
  model.value = next;
}

function onModelKeydown(event: KeyboardEvent): void {
  if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)) return;
  event.preventDefault();
  if (state.profileSaving) return;
  let next: SkinModel;
  if (event.key === 'Home') next = 'classic';
  else if (event.key === 'End') next = 'slim';
  else next = model.value === 'classic' ? 'slim' : 'classic';
  model.value = next;
  void nextTick(() => (next === 'classic' ? classicBtn.value : slimBtn.value)?.focus());
}

const dirty = computed(() => {
  if (pendingFile.value || pendingRemove.value || urlInput.value.trim()) return true;
  return model.value !== (profile.value?.skinModel ?? 'classic');
});

const errorText = computed(() => localError.value || state.profileError);

function pickFile(): void {
  if (state.profileSaving) return;
  fileInput.value?.click();
}

function readAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error('Не удалось прочитать файл'));
    reader.onload = () => resolve(String(reader.result));
    reader.readAsDataURL(file);
  });
}

function imageSize(url: string): Promise<{ width: number; height: number }> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onerror = () => reject(new Error('Файл не похож на изображение'));
    img.onload = () => resolve({ width: img.naturalWidth, height: img.naturalHeight });
    img.src = url;
  });
}

async function onFile(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = '';
  if (!file) return;
  localError.value = '';
  state.profileError = '';
  if (file.type !== 'image/png' && !/\.png$/i.test(file.name)) {
    localError.value = 'Нужен файл скина в формате PNG';
    return;
  }
  if (file.size > MAX_SKIN_BYTES) {
    localError.value = 'Файл больше 280 КБ — сожмите скин или укажите ссылку';
    return;
  }
  try {
    const dataUrl = await readAsDataUrl(file);
    if (!dataUrl.startsWith('data:image/png;base64,')) {
      localError.value = 'Нужен файл скина в формате PNG';
      return;
    }
    const size = await imageSize(dataUrl);
    const widthOk = size.width >= 64 && size.width % 64 === 0;
    const heightOk = size.height === size.width || size.height === size.width / 2;
    if (!widthOk || !heightOk) {
      localError.value = 'Нужен PNG-скин 64×64 (или 64×32) — стандартная развёртка Minecraft';
      return;
    }
    pendingFile.value = dataUrl;
    pendingRemove.value = false;
    urlInput.value = '';
  } catch (error) {
    localError.value = cleanError(error);
  }
}

function removeSkin(): void {
  localError.value = '';
  pendingFile.value = null;
  urlInput.value = '';
  pendingRemove.value = true;
}

function applyUrl(): void {
  localError.value = '';
  const url = urlInput.value.trim();
  if (url && !/^https:\/\/[^\s]+$/i.test(url)) {
    localError.value = 'Ссылка на скин должна начинаться с https://';
    return;
  }
  if (url) {
    pendingFile.value = null;
    pendingRemove.value = false;
  }
}

function reset(): void {
  syncFromProfile();
  state.profileError = '';
}

async function save(): Promise<void> {
  localError.value = '';
  state.profileError = '';
  const patch: ProfilePatch = {};
  const url = urlInput.value.trim();
  if (url && !/^https:\/\/[^\s]+$/i.test(url)) {
    localError.value = 'Ссылка на скин должна начинаться с https://';
    return;
  }
  if (pendingRemove.value) patch.skinUrl = '';
  else if (pendingFile.value) patch.skinUrl = pendingFile.value;
  else if (url) patch.skinUrl = url;
  if (model.value !== (profile.value?.skinModel ?? 'classic')) patch.skinModel = model.value;
  if (!Object.keys(patch).length) {
    localError.value = 'Изменений нет';
    return;
  }
  const ok = await saveProfile(patch);
  if (ok) reset();
}
</script>

<template>
  <div class="profile-page">
    <header class="page-head">
      <span class="eyebrow">Личный кабинет</span>
      <h1>Профиль игрока</h1>
      <p>Скин, модель рук и данные аккаунта. Скин отображается в лаунчере и передаётся бэкенду для игры.</p>
    </header>

    <div v-if="!profile" class="card empty-card">
      <span class="card-ico"><AuraIcon name="user" :size="18" /></span>
      <div>
        <h2>Вы не вошли в аккаунт</h2>
        <p>Войдите или зарегистрируйтесь на главной странице, чтобы открыть личный кабинет.</p>
      </div>
      <button class="ghost-btn" type="button" @click="setPage('home')">На главную</button>
    </div>

    <div v-else class="profile-grid">
      <div class="column">
        <section class="card">
          <div class="card-head">
            <span class="card-ico"><AuraIcon name="user" :size="18" /></span>
            <div>
              <h2>Скин персонажа</h2>
              <p>Загрузите PNG-скин Minecraft или укажите https-ссылку. Файл хранится в профиле на бэкенде.</p>
            </div>
          </div>

          <div class="skin-stage">
            <div class="skin-preview">
              <SkinFace v-if="previewUrl" :skin-url="previewUrl" :size="112" :model="model" :title="profile.name" />
              <span v-else class="avatar big-avatar" :style="{ '--hue': hue }">{{ profile.name.slice(0, 2).toUpperCase() }}</span>
              <div class="skin-meta">
                <strong>{{ profile.name }}</strong>
                <span>Модель: {{ model }} · {{ modelHint }}</span>
                <span v-if="pendingFile">Выбран новый файл — нажмите «Сохранить скин»</span>
                <span v-else-if="pendingRemove">Скин будет удалён после сохранения</span>
                <span v-else-if="validPendingUrl">Скин по ссылке применится после сохранения</span>
                <span v-else-if="profile.skinUrl">Скин сохранён{{ savedSkinHasPreview ? '' : ' · предпросмотр https-ссылки недоступен' }}</span>
                <span v-else>Скин по умолчанию (без загрузки)</span>
              </div>
            </div>
            <div class="skin-actions">
              <input ref="fileInput" class="sr-only" type="file" accept="image/png,.png" @change="onFile" />
              <button class="primary-btn" type="button" :disabled="state.profileSaving" @click="pickFile">
                <AuraIcon name="download" :size="15" />
                Загрузить PNG
              </button>
              <button
                v-if="profile.skinUrl || pendingFile"
                class="ghost-btn"
                type="button"
                :disabled="state.profileSaving"
                @click="removeSkin"
              >
                <AuraIcon name="close" :size="14" />
                Убрать скин
              </button>
            </div>
          </div>

          <div class="field">
            <label for="skin-url">Ссылка на скин <span class="opt">необязательно, https://</span></label>
            <v-text-field
              id="skin-url"
              v-model="urlInput"
              class="aura-input"
              outlined
              dense
              hide-details="auto"
              placeholder="https://example.com/skin.png"
              spellcheck="false"
              :disabled="state.profileSaving || Boolean(pendingFile)"
              @change="applyUrl"
            />
            <p class="hint">Прямая https-ссылка на PNG 64×64. Если выбран файл, ссылка игнорируется. В лаунчере предпросмотр доступен только для загруженного PNG — ссылка применится после сохранения.</p>
          </div>

          <div class="field">
            <label>Тип скина</label>
            <div class="model-switch" role="radiogroup" aria-label="Тип скина" @keydown="onModelKeydown">
              <button
                ref="classicBtn"
                class="model-btn"
                :class="{ active: model === 'classic' }"
                type="button"
                role="radio"
                :aria-checked="model === 'classic' ? 'true' : 'false'"
                :tabindex="model === 'classic' ? 0 : -1"
                :disabled="state.profileSaving"
                @click="setModel('classic')"
              >
                <span class="model-ico wide" aria-hidden="true" />
                <span>
                  <strong>Classic</strong>
                  <em>Steve, 4 пикселя</em>
                </span>
              </button>
              <button
                ref="slimBtn"
                class="model-btn"
                :class="{ active: model === 'slim' }"
                type="button"
                role="radio"
                :aria-checked="model === 'slim' ? 'true' : 'false'"
                :tabindex="model === 'slim' ? 0 : -1"
                :disabled="state.profileSaving"
                @click="setModel('slim')"
              >
                <span class="model-ico slim" aria-hidden="true" />
                <span>
                  <strong>Slim</strong>
                  <em>Alex, 3 пикселя</em>
                </span>
              </button>
            </div>
            <p class="hint">Сейчас в профиле: {{ savedModelLabel }}.</p>
          </div>

          <div v-if="errorText" class="profile-error">
            <AuraIcon name="alert" :size="15" />
            <span>{{ errorText }}</span>
          </div>

          <div class="skin-footer">
            <span class="dirty-note">{{ dirty ? 'Есть несохранённые изменения' : 'Все изменения сохранены' }}</span>
            <div class="footer-actions">
              <button class="ghost-btn" type="button" :disabled="state.profileSaving || !dirty" @click="reset">Отменить</button>
              <button class="primary-btn" type="button" :disabled="state.profileSaving || !dirty" @click="save">
                <AuraIcon :name="state.profileSaving ? 'refresh' : 'check'" :size="15" :class="{ spin: state.profileSaving }" />
                {{ state.profileSaving ? 'Сохраняем…' : 'Сохранить скин' }}
              </button>
            </div>
          </div>
        </section>
      </div>

      <div class="column">
        <section class="card">
          <div class="card-head">
            <span class="card-ico"><AuraIcon name="shield" :size="18" /></span>
            <div>
              <h2>Аккаунт</h2>
              <p>Данные профиля и роль выдаются бэкендом авторизации.</p>
            </div>
          </div>
          <dl class="about">
            <div><dt>Имя</dt><dd>{{ profile.name }}</dd></div>
            <div>
              <dt>Роль</dt>
              <dd>
                <span class="role-pill" :class="{ admin: profile.role === 'admin' }">
                  <AuraIcon :name="profile.role === 'admin' ? 'shield' : 'user'" :size="12" />
                  {{ profile.role === 'admin' ? 'Администратор' : 'Игрок' }}
                </span>
              </dd>
            </div>
            <div><dt>Режим</dt><dd>{{ state.mode === 'demo' ? 'Демо-бэкенд' : 'HTTP API' }}</dd></div>
            <div><dt>UUID</dt><dd class="mono">{{ profile.uuid }}</dd></div>
            <div><dt>Наиграно</dt><dd>{{ formatHours(state.stats.totalSeconds) }} ч</dd></div>
            <div><dt>Сессий</dt><dd>{{ state.stats.sessions }}</dd></div>
          </dl>
        </section>

        <section class="card">
          <div class="card-head">
            <span class="card-ico"><AuraIcon name="settings" :size="18" /></span>
            <div>
              <h2>Настройки лаунчера</h2>
              <p>Память, Java и адрес API — в отдельном разделе.</p>
            </div>
          </div>
          <button class="ghost-btn wide" type="button" @click="setPage('settings')">
            <AuraIcon name="settings" :size="15" />
            Открыть настройки
          </button>
          <p v-if="profile.role === 'admin'" class="hint">Для администраторов доступна отдельная вкладка «Админ-панель» в боковом меню.</p>
        </section>
      </div>
    </div>
  </div>
</template>

<style scoped>
.profile-page {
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
.profile-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.45fr) minmax(0, 1fr);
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
.empty-card {
  flex-direction: row;
  align-items: center;
  flex-wrap: wrap;
}
.empty-card p {
  margin-top: 3px;
  font-size: 12px;
  color: var(--muted);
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
.skin-stage {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 16px;
  padding: 16px;
  border-radius: 20px;
  background: rgba(28, 10, 17, 0.3);
  border: 1px solid var(--stroke);
}
.skin-preview {
  display: flex;
  align-items: center;
  gap: 14px;
  min-width: 0;
}
.skin-preview :deep(.skin-face) {
  border-radius: 18px;
  box-shadow: 0 14px 28px -16px rgba(0, 0, 0, 0.8), inset 0 0 0 1px rgba(255, 255, 255, 0.16);
}
.big-avatar {
  width: 112px;
  height: 112px;
  display: grid;
  place-items: center;
  border-radius: 18px;
  font-size: 36px;
  font-weight: 800;
  color: #fff;
  background: linear-gradient(140deg, hsl(var(--hue, 14) 78% 68%) 0%, hsl(calc(var(--hue, 14) + 28) 62% 46%) 100%);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.35), 0 14px 28px -16px rgba(0, 0, 0, 0.8);
}
.skin-meta {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}
.skin-meta strong {
  font-size: 15px;
  font-weight: 800;
}
.skin-meta span {
  font-size: 11.5px;
  line-height: 1.45;
  font-weight: 500;
  color: var(--muted);
}
.skin-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.field label {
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
.hint {
  font-size: 11.5px;
  line-height: 1.55;
  font-weight: 500;
  color: var(--faint);
}
.model-switch {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.model-btn {
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 11px 13px;
  border-radius: 16px;
  border: 1px solid var(--stroke);
  background: rgba(28, 10, 17, 0.28);
  color: var(--text);
  text-align: left;
  cursor: pointer;
  transition: border-color 0.2s ease, background 0.2s ease;
}
.model-btn:hover:not(:disabled) {
  background: rgba(255, 232, 226, 0.06);
}
.model-btn.active {
  border-color: rgba(240, 100, 92, 0.6);
  background: rgba(240, 100, 92, 0.14);
  box-shadow: inset 0 0 0 1px rgba(240, 100, 92, 0.25);
}
.model-btn:disabled {
  opacity: 0.6;
  cursor: default;
}
.model-btn > span:last-child {
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.model-btn strong {
  font-size: 12.5px;
  font-weight: 800;
}
.model-btn em {
  font-style: normal;
  font-size: 10.5px;
  font-weight: 500;
  color: var(--faint);
}
.model-ico {
  flex: none;
  width: 26px;
  height: 26px;
  border-radius: 6px;
  background: linear-gradient(180deg, #ffd9b8 0 35%, #f0645c 35% 100%);
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.2);
  position: relative;
}
.model-ico::after {
  content: '';
  position: absolute;
  left: 2px;
  right: 2px;
  bottom: 2px;
  height: 11px;
  background: #fff3e4;
  opacity: 0.75;
}
.model-ico.wide::after {
  left: 1px;
  right: 1px;
}
.model-ico.slim {
  width: 20px;
  margin: 0 3px;
}
.profile-error {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  padding: 9px 12px;
  border-radius: 13px;
  background: rgba(255, 107, 107, 0.1);
  border: 1px solid rgba(255, 130, 122, 0.24);
  color: #ffd9d4;
  font-size: 12px;
  font-weight: 600;
  line-height: 1.45;
}
.skin-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 12px;
  padding-top: 14px;
  border-top: 1px solid var(--stroke);
}
.dirty-note {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--faint);
}
.footer-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
.ghost-btn,
.primary-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  height: 40px;
  padding: 0 16px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
  transition: background 0.2s ease, transform 0.2s var(--ease), filter 0.2s ease;
}
.ghost-btn {
  border: 1px solid var(--stroke-strong);
  background: rgba(255, 233, 226, 0.06);
  color: var(--text);
}
.ghost-btn:hover:not(:disabled) {
  background: rgba(255, 233, 226, 0.12);
}
.ghost-btn:active:not(:disabled),
.primary-btn:active:not(:disabled) {
  transform: scale(0.97);
}
.ghost-btn:disabled,
.primary-btn:disabled {
  opacity: 0.5;
  cursor: default;
}
.primary-btn {
  border: 0;
  padding: 0 18px;
  background: var(--grad-accent);
  color: #fff;
  font-weight: 800;
  box-shadow: 0 14px 24px -12px rgba(240, 85, 92, 0.85), inset 0 1px 0 rgba(255, 255, 255, 0.3);
}
.primary-btn:hover:not(:disabled) {
  filter: brightness(1.06);
  transform: translateY(-1px);
}
.ghost-btn.wide {
  align-self: flex-start;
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
.role-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 9px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 800;
  background: rgba(255, 233, 226, 0.08);
  border: 1px solid var(--stroke);
  color: var(--muted);
}
.role-pill.admin {
  background: rgba(242, 193, 78, 0.16);
  border-color: rgba(242, 193, 78, 0.34);
  color: #ffe1a6;
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}
@media (max-width: 1120px) {
  .profile-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
