<script setup lang="ts">
import ManifestManager from '../components/ManifestManager.vue'
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import {
  MAX_CLIENT_FILE_UPLOAD_BYTES,
  isValidClientFilePath,
  type NewClientFile,
} from '@aura/shared';
import PlayerMenu from '../components/PlayerMenu.vue';
import ServerExplorer from '../components/ServerExplorer.vue';
import { invoke } from '@tauri-apps/api/core';
import NewsEditor from '../components/NewsEditor.vue';
import AuraIcon from '../components/AuraIcon.vue';
import {
  addAdminClientFile,
  addAdminWhitelistEntry,
  isAdmin,
  loadAdminClientFiles,
  loadAdminStats,
  loadAdminWhitelist,
  removeAdminClientFile,
  removeAdminWhitelistEntry,
  setPage,
  state,
} from '../app/store';

const profile = computed(() => state.profile);
const adminReady = computed(() => Boolean(profile.value) && isAdmin());

/* ------------------------------------------------------------------ */
/* Loading + auto-refresh                                              */
/* ------------------------------------------------------------------ */

function loadEverything(): void {
  if (!adminReady.value) return;
  void loadAdminClientFiles();
  void loadAdminStats();
  void loadAdminWhitelist();
}

let statsTimer: ReturnType<typeof setInterval> | null = null;

onMounted(() => {
  loadEverything();
  statsTimer = setInterval(() => {
    if (!adminReady.value || state.page !== 'admin') return;
    void loadAdminStats();
    if (state.adminFilesError && !state.adminFilesBusy && !state.adminFiles) void loadAdminClientFiles();
    if (state.adminWhitelistError && !state.adminWhitelistBusy && !state.adminWhitelist) void loadAdminWhitelist();
  }, 30_000);
});

onBeforeUnmount(() => {
  if (statsTimer) clearInterval(statsTimer);
  statsTimer = null;
});

/* ------------------------------------------------------------------ */
/* Client files                                                        */
/* ------------------------------------------------------------------ */

type FileCategory = 'mods' | 'resourcepacks';
type FileSource = 'url' | 'upload';

const fileForm = reactive({
  category: 'mods' as FileCategory,
  filename: '',
  source: 'upload' as FileSource,
  url: '',
});
const fileError = ref('');
const selectedFile = ref<File | null>(null);
const fileInput = ref<HTMLInputElement | null>(null);

const allFiles = computed(() => state.adminFiles?.files ?? []);
const mods = computed(() => allFiles.value.filter((file) => file.path.startsWith('mods/')));
const packs = computed(() => allFiles.value.filter((file) => file.path.startsWith('resourcepacks/')));
const serverView = ref(false);
const folder = ref<FileCategory | ''>('');
const search = ref('');
const selected = ref('');
const files = computed(() => allFiles.value
  .filter(f => (!folder.value || f.path.startsWith(folder.value+'/')) && f.path.toLowerCase().includes(search.value.trim().toLowerCase()))
  .sort((a,b) => a.path.localeCompare(b.path)));
function browse(dir: FileCategory | '') {
  folder.value=dir;
  if (dir) fileForm.category=dir;
  selected.value=search.value='';
}
const fileExtension = computed(() => (fileForm.category === 'mods' ? '.jar' : '.zip'));

watch(
  () => [fileForm.category, fileForm.source] as const,
  () => {
    fileError.value = '';
  },
);

function formatBytes(size: number): string {
  if (size < 1024) return `${size} Б`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1).replace('.', ',')} КБ`;
  return `${(size / (1024 * 1024)).toFixed(2).replace('.', ',')} МБ`;
}

function shortSha1(hash: string): string {
  return hash.slice(0, 10);
}

function normalizeFilename(raw: string): string {
  const trimmed = raw.trim();
  const slash = Math.max(trimmed.lastIndexOf('/'), trimmed.lastIndexOf('\\'));
  return slash >= 0 ? trimmed.slice(slash + 1) : trimmed;
}

function currentPath(): string {
  const name = normalizeFilename(fileForm.filename);
  if (!name) return '';
  return `${fileForm.category}/${name}`;
}

function pickFile(): void {
  if (state.adminFilesBusy) return;
  const input = fileInput.value;
  if (input) input.click();
}

function onPickFile(event: Event): void {
  const input = event.target as HTMLInputElement;
  const file = input.files && input.files[0] ? input.files[0] : null;
  selectedFile.value = file;
  fileError.value = '';
  if (!file) return;
  fileForm.filename = file.name;
  const lower = file.name.toLowerCase();
  if (lower.endsWith('.zip')) fileForm.category = 'resourcepacks';
  else if (lower.endsWith('.jar')) fileForm.category = 'mods';
}

function resetFileForm(): void {
  fileForm.filename = '';
  fileForm.url = '';
  selectedFile.value = null;
  if (fileInput.value) fileInput.value.value = '';
}

function fileToBase64(file: File): Promise<string> {
  return file.arrayBuffer().then((buffer) => {
    const bytes = new Uint8Array(buffer);
    let binary = '';
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      binary += String.fromCharCode.apply(
        null,
        bytes.subarray(i, i + chunk) as unknown as number[],
      );
    }
    return btoa(binary);
  });
}

async function submitFile(): Promise<void> {
  fileError.value = '';
  if (state.adminFilesBusy) return;
  const path = currentPath();
  if (!path || !isValidClientFilePath(path)) {
    fileError.value =
      fileForm.category === 'mods'
        ? 'Имя мода должно оканчиваться на .jar (буквы, цифры, «_», «-», «.», «+», скобки и пробелы)'
        : 'Имя текстурпака должно оканчиваться на .zip (буквы, цифры, «_», «-», «.», «+», скобки и пробелы)';
    return;
  }

  let input: NewClientFile;
  if (fileForm.source === 'url') {
    const url = fileForm.url.trim();
    if (!/^https?:\/\/[^\s]+$/i.test(url) || url.length > 2048) {
      fileError.value = 'Ссылка должна начинаться с http:// или https://';
      return;
    }
    input = { path, url };
  } else {
    const file = selectedFile.value;
    if (!file) {
      fileError.value = 'Выберите файл на компьютере';
      return;
    }
    if (file.size === 0) {
      fileError.value = 'Файл пустой';
      return;
    }
    if (file.size > MAX_CLIENT_FILE_UPLOAD_BYTES) {
      fileError.value = 'Превышен лимит 32 МБ';
      return;
    }
    if (!file.name.toLowerCase().endsWith(fileExtension.value)) {
      fileError.value =
        fileForm.category === 'mods' ? 'Для мода нужен файл .jar' : 'Для текстурпака нужен файл .zip';
      return;
    }
    try {
      input = { path, contentBase64: await fileToBase64(file) };
    } catch {
      fileError.value = 'Не удалось прочитать выбранный файл';
      return;
    }
  }

  if (allFiles.value.some(f=>f.path.toLowerCase()===path.toLowerCase()) && !window.confirm('Заменить '+path+' у всех игроков при следующем запуске?')) return;
  if (await addAdminClientFile(input)) { browse(fileForm.category); resetFileForm(); }
}

/* ------------------------------------------------------------------ */
/* Server stats (Paper)                                            */
/* ------------------------------------------------------------------ */

const stats = computed(() => state.adminStats);
const hasStats = computed(() => Boolean(stats.value));

function formatDecimal(value: number, digits = 1): string {
  if (!Number.isFinite(value)) return '—';
  return value.toFixed(digits).replace('.', ',');
}

function formatUptime(totalSeconds: number): string {
  const seconds = Math.max(0, Math.floor(totalSeconds));
  const days = Math.floor(seconds / 86_400);
  const hours = Math.floor((seconds % 86_400) / 3_600);
  const minutes = Math.floor((seconds % 3_600) / 60);
  if (days > 0) return `${days} д ${hours} ч`;
  if (hours > 0) return `${hours} ч ${minutes} мин`;
  return `${minutes} мин`;
}

function formatUpdated(ts: number): string {
  const date = new Date(ts);
  if (Number.isNaN(date.getTime())) return '—';
  return date.toLocaleTimeString('ru-RU', { hour12: false });
}

const statCards = computed(() => {
  const data = stats.value;
  if (!data) return [];
  return [
    {
      icon: 'flame',
      label: 'TPS',
      value: data.tps.toFixed(2).replace('.', ','),
      hint: `MSPT ${data.mspt.toFixed(1).replace('.', ',')} мс`,
    },
    {
      icon: 'users',
      label: 'Онлайн',
      value: `${data.online} / ${data.maxOnline}`,
      hint: 'игроков на сервере',
    },
    {
      icon: 'cpu',
      label: 'Память',
      value: `${data.memoryUsedMb} / ${data.memoryMaxMb} МБ`,
      hint: 'heap JVM',
    },
    {
      icon: 'clock',
      label: 'Аптайм',
      value: formatUptime(data.uptimeSeconds),
      hint: `Java ${data.javaVersion}`,
    },
  ];
});

const players = computed(() => stats.value?.players ?? []);

/* ------------------------------------------------------------------ */
/* Whitelist                                                           */
/* ------------------------------------------------------------------ */

const selectedPlayer = ref('');
function closePlayer(event: MouseEvent) {
  if (!(event.target instanceof Element) || !event.target.closest('.player-open')) selectedPlayer.value = '';
}
onMounted(() => document.addEventListener('click', closePlayer));
onBeforeUnmount(() => document.removeEventListener('click', closePlayer));
const whitelistName = ref('');
const whitelistLocalError = ref('');
const whitelistError = computed(() => whitelistLocalError.value || state.adminWhitelistError);
const filterName=ref('');
watch(filterName, () => {selectedPlayer.value=''});
const pendingRemoval=ref('');
const inviteBusy=ref(false);
const inviteText=ref('');
const recipient=ref(''), copyHint=ref('');
let expiry:ReturnType<typeof setTimeout>;
function hideCode(){
  clearTimeout(expiry);
  inviteText.value=recipient.value=copyHint.value='';
}
onBeforeUnmount(hideCode);
async function copyCode(){
  try {await navigator.clipboard.writeText(inviteText.value);copyHint.value='Скопировано';}
  catch {copyHint.value='Выделите код и нажмите Ctrl+C';}
}
const whitelistEntries = computed(() => (state.adminWhitelist?.entries ?? []).filter(entry =>
  entry.name.toLowerCase().includes(filterName.value.trim().toLowerCase())).sort((a,b)=>a.name.localeCompare(b.name)));
async function invite(name:string) {
  if(inviteBusy.value) return;
  inviteBusy.value=true;
  hideCode();whitelistLocalError.value='';
  try {
    const reply=await invoke<{message:string}>('admin_invite',{payload:{name}});
    if(!adminReady.value)return;
    recipient.value=name;
    inviteText.value=reply.message.split(' — ')[1]?.split(' ')[0] || reply.message;
    void nextTick(()=>document.querySelector(".invite-result")?.scrollIntoView({block:"nearest"}));
    expiry=setTimeout(hideCode,900000);
  } catch(e) { whitelistLocalError.value=String(e); } finally {inviteBusy.value=false}
}
async function removeName(name:string) {
  if(pendingRemoval.value!==name){pendingRemoval.value=name;return}
  if(await removeAdminWhitelistEntry(name)) {
    pendingRemoval.value=inviteText.value='';
  }
}

watch(whitelistName, () => {
  if (whitelistLocalError.value) whitelistLocalError.value = '';
});

async function submitWhitelist(withCode=false) {
  if (state.adminWhitelistBusy || inviteBusy.value) return;
  hideCode();
  whitelistLocalError.value = '';
  const name = whitelistName.value.trim();
  if (!/^[A-Za-z0-9_]{3,16}$/.test(name)) {
    whitelistLocalError.value = 'Ник: 3–16 символов, латинские буквы, цифры и «_»';
    return;
  }
  const existing=state.adminWhitelist?.entries.find(e=>e.name.toLowerCase()===name.toLowerCase());
  if(!withCode || !existing){
    if(!await addAdminWhitelistEntry(name))return;
  }
  whitelistName.value='';
  filterName.value='';
  if(withCode)await invite(existing?.name || name);
}

function formatDate(ts: number): string {
  const date = new Date(ts);
  if (Number.isNaN(date.getTime())) return '—';
  return date.toLocaleDateString('ru-RU', { day: 'numeric', month: 'short', year: 'numeric' });
}

function initial(name: string): string {
  return name.slice(0, 1).toUpperCase();
}

function hueFor(name: string): number {
  return [...name].reduce((sum, ch) => sum + ch.charCodeAt(0), 0) % 360;
}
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
          <p>Публикуйте новости, управляйте сборкой и следите за состоянием сервера.</p>
        </div>
        <dl class="banner-meta">
          <div><dt>Роль</dt><dd>Администратор</dd></div>
          <div><dt>UUID</dt><dd class="mono">{{ profile.uuid }}</dd></div>
          <div><dt>Режим</dt><dd>{{ state.mode === 'demo' ? 'Демо-бэкенд' : 'HTTP API' }}</dd></div>
        </dl>
      </section>

      <!-- ---------------------------------------------------------- -->
      <!-- Whitelist                                                   -->
      <!-- ---------------------------------------------------------- -->
      <section class="panel-section" data-section="whitelist">
        <div class="panel-head">
          <div>
            <h2>Белый список и регистрация</h2>
            <p>Введите ник игрока. Новый код действует 15 минут и заменяет предыдущий. Передавайте его только владельцу ника.</p>
          </div>
          <button
            class="ghost-btn small"
            type="button"
            :disabled="state.adminWhitelistLoading || state.adminWhitelistBusy"
            @click="loadAdminWhitelist"
          >
            <AuraIcon name="refresh" :size="14" :class="{ spin: state.adminWhitelistLoading }" />
            Обновить
          </button>
        </div>

        <section class="card">
          <div class="wl-top">
            <div class="wl-status">
              <span
                class="source-chip"
                :class="{
                  offline: state.adminWhitelist && !state.adminWhitelist.enabled,
                  pending: !state.adminWhitelist,
                }"
              >
                <span class="live-dot" />
                {{
                  !state.adminWhitelist
                    ? 'Whitelist загружается…'
                    : state.adminWhitelist.enabled
                      ? 'Whitelist включён'
                      : 'Whitelist выключен'
                }}
              </span>
              <span class="source-hint">Игроков в списке: {{ whitelistEntries.length }}</span>
            </div>
            <form class="wl-add" @submit.prevent="submitWhitelist(false)">
              <input
                v-model="whitelistName"
                class="text-input"
                type="text"
                maxlength="16"
                spellcheck="false"
                autocomplete="off"
                placeholder="Ник игрока"
                aria-label="Ник игрока для whitelist"
                :disabled="state.adminWhitelistBusy || inviteBusy"
              />
              <button class="primary-btn" type="submit" :disabled="state.adminWhitelistBusy || inviteBusy">
                <AuraIcon :name="state.adminWhitelistBusy ? 'refresh' : 'check'" :size="15" :class="{ spin: state.adminWhitelistBusy }" />
                {{ state.adminWhitelistBusy ? 'Сохраняем…' : 'Только в список' }}
              </button>
            <button v-if="state.mode==='http'" class="primary-btn" type="button" :disabled="inviteBusy || state.adminWhitelistBusy" @click="submitWhitelist(true)">{{ inviteBusy?'Выдаём…':'Добавить и выдать код' }}</button>
            </form>
          </div>

          <input v-model="filterName" class="text-input" placeholder="Поиск по нику" aria-label="Поиск по нику" />
          <div v-if="inviteText" class="wl-row invite-result" role="status">
            <strong>Код для {{ recipient }}</strong><code>{{ inviteText }}</code>
            <button type="button" class="ghost-btn small" @click="copyCode">{{ copyHint || 'Копировать код' }}</button>
            <button type="button" class="ghost-btn small" @click="hideCode">Скрыть</button>
          </div>
          <div v-if="whitelistError" class="inline-error">
            <AuraIcon name="alert" :size="15" />
            <span>{{ whitelistError }}</span>
          </div>

          <div v-if="state.adminWhitelistLoading && !state.adminWhitelist" class="loading-line">
            <span class="mini-spinner" />
            Загружаем whitelist…
          </div>

          <div v-else-if="whitelistEntries.length" class="wl-list">
            <article v-for="entry in whitelistEntries" :key="entry.uuid" class="wl-row player-row"
              :class="{ 'player-open': selectedPlayer === entry.uuid }" @keydown.esc="selectedPlayer = ''">
              <button type="button" class="player-trigger" :aria-expanded="selectedPlayer === entry.uuid"
                :aria-label="'Действия с игроком ' + entry.name"
                @click.stop="selectedPlayer = selectedPlayer === entry.uuid ? '' : entry.uuid">
              <span class="wl-avatar" :style="{ '--hue': hueFor(entry.name) }">{{ initial(entry.name) }}</span>
              <div class="file-info">
                <strong>{{ entry.name }}</strong>
                <span>{{ entry.addedAt ? formatDate(entry.addedAt) + " · " : "" }}{{ entry.uuid }}</span>
              </div>
              <span aria-hidden="true" class="player-chevron">⌄</span>
              </button>
              <button v-if="state.mode==='http'" class="ghost-btn small" :disabled="inviteBusy || state.adminWhitelistBusy" @click="invite(entry.name)">Код регистрации</button>
              <button v-if="pendingRemoval===entry.name" class="ghost-btn small" @click="pendingRemoval=''">Отмена</button>
              <button
                class="row-remove"
                type="button"
                :disabled="state.adminWhitelistBusy || entry.name===profile?.name"
                :title="`Убрать ${entry.name} из whitelist`"
                :aria-label="`Убрать ${entry.name} из whitelist`"
                @click="removeName(entry.name)"
              >
                <AuraIcon name="close" :size="13" />
                {{ pendingRemoval===entry.name?'Подтвердить':'Убрать' }}
              </button>
              <PlayerMenu v-if="selectedPlayer === entry.uuid" :name="entry.name" :uuid="entry.uuid"
                @close="selectedPlayer = ''" />
            </article>
          </div>
          <p v-else-if="!whitelistError" class="empty-line">{{ filterName?'Игрок не найден':'Белый список пуст' }}</p>
        </section>
      </section>

      <!-- ---------------------------------------------------------- -->
      <!-- Client files                                                -->
      <!-- ---------------------------------------------------------- -->
      <div v-if="state.adminStatsError && state.adminFilesError" class="inline-error">
        <span>Нет связи с сервером. Повторная проверка каждые 30 секунд.</span>
        <button class="ghost-btn small" @click="loadEverything">Повторить сейчас</button>
      </div>
      <NewsEditor v-if="state.mode !== 'demo'" />
      <section class="panel-section" data-section="files">
        <div class="panel-head">
          <div>
            <h2>Файлы клиента и сервера</h2>
            <p>Моды и ресурспаки скачиваются игрокам. Серверные конфиги доступны только в админке.</p>
          </div>
          <button
            class="ghost-btn small"
            type="button"
            :disabled="state.adminFilesLoading || state.adminFilesBusy"
            v-if="!serverView" @click="loadAdminClientFiles"
          >
            <AuraIcon name="refresh" :size="14" :class="{ spin: state.adminFilesLoading }" />
            Обновить
          </button>
        </div>

        <div v-if="!serverView && state.adminFilesError" class="inline-error">
          <AuraIcon name="alert" :size="15" />
          <span>{{ state.adminFilesError }}</span>
        </div>

        <ManifestManager v-if="!serverView"/>
        <div class="files-grid" :class="{ expanded: serverView }">
          <section v-show="!serverView" class="card">
            <div class="card-head">
              <span class="card-ico"><AuraIcon name="folder" :size="18" /></span>
              <div>
                <h2>Добавить файл</h2>
                <p>Ссылка на файл или загрузка с компьютера (до 32 МБ). Сервер посчитает SHA-1 и размер.</p>
              </div>
            </div>

            <div class="field">
              <span id="file-category-label" class="field-label">Категория</span>
              <div class="segmented" role="group" aria-labelledby="file-category-label">
                <button
                  type="button"
                  :class="{ active: fileForm.category === 'mods' }"
                  :aria-pressed="fileForm.category === 'mods' ? 'true' : 'false'"
                  :disabled="state.adminFilesBusy"
                  @click="fileForm.category = 'mods'"
                >
                  Моды (.jar)
                </button>
                <button
                  type="button"
                  :class="{ active: fileForm.category === 'resourcepacks' }"
                  :aria-pressed="fileForm.category === 'resourcepacks' ? 'true' : 'false'"
                  :disabled="state.adminFilesBusy"
                  @click="fileForm.category = 'resourcepacks'"
                >
                  Текстурпаки (.zip)
                </button>
              </div>
            </div>

            <div class="field">
              <label for="file-filename">Имя файла</label>
              <div class="path-input">
                <span class="path-prefix">{{ fileForm.category }}/</span>
                <input
                  id="file-filename"
                  v-model="fileForm.filename"
                  class="text-input path-field"
                  type="text"
                  maxlength="196"
                  spellcheck="false"
                  :placeholder="fileForm.category === 'mods' ? 'sodium-0.6.1.jar' : 'AuraPack.zip'"
                />
              </div>
              <p class="hint">Путь в манифесте: <code>{{ currentPath() || `${fileForm.category}/${fileExtension}` }}</code></p>
            </div>

            <div class="field">
              <span id="file-source-label" class="field-label">Источник</span>
              <div class="segmented" role="group" aria-labelledby="file-source-label">
                <button
                  type="button"
                  :class="{ active: fileForm.source === 'url' }"
                  :aria-pressed="fileForm.source === 'url' ? 'true' : 'false'"
                  :disabled="state.adminFilesBusy"
                  @click="fileForm.source = 'url'"
                >
                  По ссылке
                </button>
                <button
                  type="button"
                  :class="{ active: fileForm.source === 'upload' }"
                  :aria-pressed="fileForm.source === 'upload' ? 'true' : 'false'"
                  :disabled="state.adminFilesBusy"
                  @click="fileForm.source = 'upload'"
                >
                  Загрузить файл
                </button>
              </div>
            </div>

            <div v-if="fileForm.source === 'url'" class="field">
              <label for="file-url">Прямая HTTPS-ссылка без перенаправлений</label>
              <input
                id="file-url"
                v-model="fileForm.url"
                class="text-input"
                type="url"
                maxlength="2048"
                spellcheck="false"
                placeholder="https://cdn.example/mods/sodium.jar"
                @keydown.enter.prevent="submitFile"
              />
              <p class="hint">Сервер скачает файл по ссылке и сохранит его локальную копию в манифесте.</p>
            </div>

            <div v-else class="field">
              <span class="field-label">Файл с компьютера</span>
              <input
                ref="fileInput"
                class="file-hidden"
                type="file"
                accept=".jar,.zip"
                :disabled="state.adminFilesBusy"
                @change="onPickFile"
              />
              <button class="ghost-btn pick-btn" type="button" :disabled="state.adminFilesBusy" @click="pickFile">
                <AuraIcon name="folder" :size="15" />
                {{ selectedFile ? selectedFile.name : 'Выбрать файл' }}
              </button>
              <p v-if="selectedFile" class="hint">{{ formatBytes(selectedFile.size) }} · {{ selectedFile.type || 'бинарный файл' }}</p>
              <p v-else class="hint">Поддерживаются {{ fileExtension }} до 32 МБ. Имя файла подставится автоматически.</p>
            </div>

            <div v-if="fileError" class="inline-error">
              <AuraIcon name="alert" :size="15" />
              <span>{{ fileError }}</span>
            </div>

            <button
              class="primary-btn"
              type="button"
              :disabled="state.adminFilesBusy"
              @click="submitFile"
            >
              <AuraIcon :name="state.adminFilesBusy ? 'refresh' : 'download'" :size="15" :class="{ spin: state.adminFilesBusy }" />
              {{ state.adminFilesBusy ? 'Сохраняем…' : 'Добавить в манифест' }}
            </button>
          </section>

          <section class="card">
            <div class="card-head">
              <span class="card-ico"><AuraIcon name="download" :size="18" /></span>
              <div>
                <h2>{{ serverView ? 'Проводник сервера' : 'Проводник клиента' }}</h2>
                <p v-if="serverView">Только для администраторов · без синхронизации с игроками</p>
                <p v-else>
                  Версия: <strong>{{ state.adminFiles ? state.adminFiles.version : '—' }}</strong>
                  · файлов: {{ allFiles.length }}
                </p>
              </div>
            </div>

            <div v-if="state.mode !== 'demo'" class="segmented" aria-label="Расположение">
              <button :class="{active: !serverView}" @click="serverView=false">Клиент</button>
              <button :class="{active: serverView}" @click="serverView=true">Сервер</button>
            </div>
            <ServerExplorer v-if="serverView" />
            <div v-else-if="state.adminFilesLoading && !state.adminFiles" class="loading-line">
              <span class="mini-spinner" />
              Загружаем манифест…
            </div>

            <template v-else>
              <nav class="crumbs">
                <button type="button" @click="browse('')">Клиент</button>
                <span v-if="folder"> / {{ folder }}</span>
              </nav>
              <input v-model="search" class="text-input" placeholder="Поиск по имени файла" aria-label="Поиск по имени файла" />
              <div class="explorer">
                <template v-if="!folder && !search.trim()">
                  <button class="dir" @click="browse('mods')"><AuraIcon name="folder" :size="19" />mods <small>{{ mods.length }} файлов ›</small></button>
                  <button class="dir" @click="browse('resourcepacks')"><AuraIcon name="folder" :size="19" />resourcepacks <small>{{ packs.length }} файлов ›</small></button>
                </template>
                <template v-else>
                  <button v-if="folder" class="dir" @click="browse('')">← На уровень выше</button>
                  <article v-for="file in files" :key="file.path" class="file-row">
                    <div class="file-info"><strong :title="file.path">{{ folder ? file.path.split('/')[1] : file.path }}</strong>
                      <span :title="file.sha1">{{ formatBytes(file.size) }} · SHA-1 {{ shortSha1(file.sha1) }}…</span>
                    </div>
                    <button class="row-remove" :disabled="state.adminFilesBusy" @click="selected = selected === file.path ? '' : file.path">{{ selected === file.path ? 'Отмена' : 'Удалить' }}</button>
                    <button v-if="selected === file.path" class="row-remove" :disabled="state.adminFilesBusy" @click="removeAdminClientFile(file.path)">Подтвердить</button>
                  </article>
                  <p v-if="!files.length" class="empty-line">{{ search ? 'Совпадений нет' : 'Папка пуста' }}</p>
                </template>
              </div>
              <p class="hint">Изменения применятся перед следующим запуском игры. Личные файлы вне сборки не удаляются.</p>
            </template>
          </section>
        </div>
      </section>

      <!-- ---------------------------------------------------------- -->
      <!-- Server stats                                                -->
      <!-- ---------------------------------------------------------- -->
      <section class="panel-section" data-section="stats">
        <div class="panel-head">
          <div>
            <h2>Статистика сервера</h2>
            <p>Метрики из плагина Paper: TPS, MSPT, память, аптайм и список игроков онлайн.</p>
          </div>
          <button
            class="ghost-btn small"
            type="button"
            :disabled="state.adminStatsLoading"
            @click="loadAdminStats"
          >
            <AuraIcon name="refresh" :size="14" :class="{ spin: state.adminStatsLoading }" />
            Обновить
          </button>
        </div>

        <div v-if="state.adminStatsError" class="inline-error">
          <AuraIcon name="alert" :size="15" />
          <span>{{ state.adminStatsError }}</span>
        </div>

        <section class="card stats-card">
          <div v-if="state.adminStatsLoading && !hasStats" class="loading-line">
            <span class="mini-spinner" />
            Запрашиваем статистику Paper…
          </div>

          <template v-if="stats">
            <div class="source-line">
              <span class="source-chip" :class="{ simulated: stats.simulated, offline: !stats.connected }">
                <span class="live-dot" />
                {{ stats.source }}
              </span>
              <span class="source-hint">
                <template v-if="stats.simulated">Демо-симуляция: в HTTP-режиме метрики приходят с бэкенда Paper</template>
                <template v-else>{{ stats.connected ? 'Paper на связи' : 'Paper недоступен' }}</template>
              </span>
              <span class="source-time">{{ stats.serverVersion }} · обновлено {{ formatUpdated(stats.updatedAt) }}</span>
            </div>

            <div class="stat-grid">
              <article v-for="card in statCards" :key="card.label" class="stat-tile">
                <span class="stat-ico"><AuraIcon :name="card.icon" :size="17" /></span>
                <span class="stat-label">{{ card.label }}</span>
                <strong class="stat-value">{{ card.value }}</strong>
                <span class="stat-hint">{{ card.hint }}</span>
              </article>
            </div>

            <div class="players-block">
              <div class="group-head">
                <span class="group-title"><AuraIcon name="users" :size="14" /> Игроки онлайн</span>
                <span class="count-chip">{{ players.length }}</span>
              </div>
              <div v-if="players.length" class="player-grid">
                <span v-for="player in players" :key="player.name" class="player-pill">
                  <span class="p-name">{{ player.name }}</span>
                  <span class="p-ping">{{ player.pingMs }} мс</span>
                </span>
              </div>
              <p v-else class="empty-line">На сервере сейчас никого нет.</p>
            </div>
          </template>

          <p v-else-if="!state.adminStatsLoading && !state.adminStatsError" class="empty-line">
            Нет данных статистики. Нажмите «Обновить» или проверьте подключение Paper.
          </p>
        </section>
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
  gap: 16px;
  padding: 20px;
  border-radius: 24px;
  background: var(--card);
  border: 1px solid var(--stroke);
  box-shadow: var(--shadow-card), inset 0 1px 0 rgba(255, 255, 255, 0.05);
  min-width: 0;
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
.card-head p strong {
  color: var(--text);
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
  flex: 0 0 auto;
  max-width: 100%;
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
  white-space: nowrap;
}
.panel-section {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
}
.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  flex-wrap: wrap;
}
.panel-head h2 {
  font-size: 20px;
  font-weight: 800;
  letter-spacing: -0.025em;
}
.panel-head p {
  margin-top: 3px;
  max-width: 680px;
  font-size: 12px;
  line-height: 1.5;
  font-weight: 500;
  color: var(--muted);
}
.crumbs {margin:14px 0;font-weight:700}
.crumbs button {color:#ffb699}
.explorer {max-height:360px;min-height:180px;overflow:auto;margin:12px 0}
.dir {display:flex;align-items:center;width:100%;padding:14px;gap:12px;border-radius:12px;color:inherit;font-weight:700}
.dir:hover {background:#ffffff12}
.dir small {margin-left:auto;opacity:.72}
.files-grid.expanded {grid-template-columns: minmax(0,1fr)}
.files-grid {
  display: grid;
  grid-template-columns: minmax(0, 0.95fr) minmax(0, 1.15fr);
  gap: 14px;
  align-items: start;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 7px;
  min-width: 0;
}
.field label,
.field .field-label {
  font-size: 12px;
  font-weight: 700;
  color: var(--text);
}
.segmented {
  display: inline-flex;
  align-self: flex-start;
  flex-wrap: wrap;
  gap: 4px;
  padding: 3px;
  border-radius: 14px;
  background: rgba(28, 10, 17, 0.32);
  border: 1px solid var(--stroke);
}
.segmented button {
  height: 32px;
  padding: 0 13px;
  border: 0;
  border-radius: 11px;
  background: transparent;
  color: var(--muted);
  font-size: 11.5px;
  font-weight: 700;
  cursor: pointer;
  transition: background 0.2s ease, color 0.2s ease;
}
.segmented button:hover:not(:disabled) {
  color: var(--text);
}
.segmented button.active {
  background: rgba(240, 100, 92, 0.18);
  color: #ffd9cf;
  box-shadow: inset 0 0 0 1px rgba(255, 160, 148, 0.3);
}
.segmented button:disabled {
  opacity: 0.55;
  cursor: default;
}
.text-input {
  width: 100%;
  height: 40px;
  padding: 0 13px;
  border-radius: 13px;
  border: 1px solid rgba(255, 226, 220, 0.16);
  background: rgba(28, 10, 17, 0.35);
  color: var(--text);
  font-family: var(--font);
  font-size: 12.5px;
  font-weight: 500;
  outline: none;
  transition: border-color 0.2s ease, box-shadow 0.2s ease;
}
.text-input::placeholder {
  color: var(--faint);
}
.text-input:focus {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px rgba(240, 100, 92, 0.14);
}
.text-input:disabled {
  opacity: 0.55;
}
.path-input {
  display: flex;
  align-items: stretch;
  border-radius: 13px;
  border: 1px solid rgba(255, 226, 220, 0.16);
  background: rgba(28, 10, 17, 0.35);
  overflow: hidden;
  transition: border-color 0.2s ease, box-shadow 0.2s ease;
}
.path-input:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px rgba(240, 100, 92, 0.14);
}
.path-prefix {
  flex: none;
  display: inline-flex;
  align-items: center;
  padding: 0 2px 0 13px;
  font-family: 'Cascadia Mono', 'Consolas', monospace;
  font-size: 11.5px;
  color: var(--faint);
  white-space: nowrap;
}
.path-field {
  flex: 1;
  min-width: 0;
  border: 0;
  background: transparent;
  box-shadow: none !important;
  padding-left: 2px;
}
.file-hidden {
  display: none;
}
.pick-btn {
  align-self: flex-start;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.hint {
  font-size: 11px;
  line-height: 1.5;
  font-weight: 500;
  color: var(--faint);
}
.hint code {
  padding: 1px 5px;
  border-radius: 5px;
  background: rgba(255, 233, 226, 0.08);
  font-family: 'Cascadia Mono', 'Consolas', monospace;
  font-size: 10px;
  color: var(--muted);
  word-break: break-all;
}
.inline-error {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  padding: 9px 12px;
  border-radius: 12px;
  background: rgba(255, 107, 107, 0.1);
  border: 1px solid rgba(255, 130, 122, 0.26);
  color: #ffc9c2;
  font-size: 11.5px;
  line-height: 1.45;
  font-weight: 600;
}
.inline-error .aura-icon {
  margin-top: 1px;
}
.loading-line {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 8px 2px;
  font-size: 12px;
  font-weight: 600;
  color: var(--muted);
}
.mini-spinner {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  border: 2px solid rgba(255, 233, 226, 0.16);
  border-top-color: var(--accent);
  animation: spin 0.8s linear infinite;
}
.file-group {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.group-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.group-title {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  font-weight: 800;
  letter-spacing: 0.02em;
  color: var(--text);
}
.count-chip {
  padding: 2px 9px;
  border-radius: 999px;
  background: rgba(255, 233, 226, 0.08);
  border: 1px solid var(--stroke);
  font-size: 10.5px;
  font-weight: 800;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.file-list,
.wl-list {
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.file-row,
.wl-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 11px;
  border-radius: 14px;
  background: rgba(28, 10, 17, 0.28);
  border: 1px solid var(--stroke);
  min-width: 0;
}
.file-ico {
  flex: none;
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
  border-radius: 10px;
  background: rgba(255, 233, 226, 0.07);
  border: 1px solid var(--stroke);
  color: var(--accent-2);
}
.file-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.file-info strong {
  font-size: 12px;
  font-weight: 700;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.file-info span {
  font-size: 10.5px;
  font-weight: 500;
  color: var(--faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.row-remove {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 30px;
  padding: 0 10px;
  border-radius: 999px;
  border: 1px solid rgba(255, 130, 122, 0.22);
  background: rgba(255, 107, 107, 0.08);
  color: #ffc0b8;
  font-size: 10.5px;
  font-weight: 700;
  cursor: pointer;
  transition: background 0.2s ease;
}
.row-remove:hover:not(:disabled) {
  background: rgba(255, 107, 107, 0.18);
}
.row-remove:disabled {
  opacity: 0.5;
  cursor: default;
}
.empty-line {
  padding: 10px 12px;
  border-radius: 12px;
  border: 1px dashed var(--stroke-strong);
  font-size: 11.5px;
  font-weight: 500;
  color: var(--muted);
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
.ghost-btn:hover:not(:disabled) {
  background: rgba(255, 233, 226, 0.12);
}
.ghost-btn.small {
  height: 34px;
  padding: 0 13px;
  font-size: 11.5px;
}
.ghost-btn:disabled,
.primary-btn:disabled {
  opacity: 0.55;
  cursor: default;
}
.primary-btn {
  align-self: flex-start;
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
.stats-card {
  gap: 16px;
}
.source-line,
.wl-top {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.wl-top {
  justify-content: space-between;
  align-items: center;
}
.wl-status {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.source-chip {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 27px;
  padding: 0 11px;
  border-radius: 999px;
  background: rgba(111, 214, 176, 0.13);
  border: 1px solid rgba(111, 214, 176, 0.3);
  color: #b9f3da;
  font-size: 10.5px;
  font-weight: 800;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  white-space: nowrap;
}
.source-chip.simulated {
  background: rgba(242, 193, 78, 0.13);
  border-color: rgba(242, 193, 78, 0.3);
  color: #ffe0a8;
}
.source-chip.simulated .live-dot {
  background: var(--gold);
  box-shadow: 0 0 0 3px rgba(242, 193, 78, 0.18);
}
.source-chip.offline {
  background: rgba(255, 107, 107, 0.12);
  border-color: rgba(255, 130, 122, 0.26);
  color: #ffc9c2;
}
.source-chip.offline .live-dot {
  background: var(--danger);
  box-shadow: 0 0 0 3px rgba(255, 107, 107, 0.18);
}
.source-chip.pending {
  background: rgba(255, 233, 226, 0.08);
  border-color: var(--stroke-strong);
  color: var(--muted);
}
.source-chip.pending .live-dot {
  background: var(--muted);
  box-shadow: none;
}
.source-hint {
  font-size: 11.5px;
  font-weight: 500;
  color: var(--muted);
}
.source-time {
  margin-left: auto;
  font-size: 11px;
  font-weight: 500;
  color: var(--faint);
  white-space: nowrap;
}
.stat-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
}
.stat-tile {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 14px;
  border-radius: 18px;
  background: rgba(28, 10, 17, 0.3);
  border: 1px solid var(--stroke);
  min-width: 0;
}
.stat-ico {
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  margin-bottom: 5px;
  border-radius: 11px;
  background: rgba(255, 233, 226, 0.08);
  border: 1px solid var(--stroke);
  color: var(--accent-2);
}
.stat-label {
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.07em;
  text-transform: uppercase;
  color: var(--faint);
}
.stat-value {
  font-size: 20px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-variant-numeric: tabular-nums;
}
.stat-hint {
  font-size: 11px;
  font-weight: 500;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.players-block {
  display: flex;
  flex-direction: column;
  gap: 9px;
  min-width: 0;
}
.player-grid {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  max-height: 170px;
  overflow-y: auto;
  padding-right: 4px;
}
.player-pill {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 28px;
  padding: 0 10px;
  border-radius: 999px;
  background: rgba(28, 10, 17, 0.3);
  border: 1px solid var(--stroke);
  font-size: 11px;
  font-weight: 600;
  color: var(--text);
  white-space: nowrap;
}
.p-ping {
  font-size: 10px;
  font-weight: 600;
  color: var(--faint);
  font-variant-numeric: tabular-nums;
}
.invite-result {flex-wrap:wrap;scroll-margin:20px}
.invite-result code {user-select:all;color:var(--accent-2);font-size:17px}
.wl-add {
  flex-wrap:wrap;
  display: flex;
  align-items: center;
  gap: 8px;
  flex: 1 1 320px;
  max-width: 690px;
  min-width: 0;
}
.wl-add .text-input {
  flex:1 1 155px;min-width: 130px;
}
.player-row { flex-wrap: wrap; }
.player-open { border-color: var(--accent-2); }
.player-trigger {
  display:flex; align-items:center; gap:10px; text-align:left; color:inherit;
  min-width:0; flex:1 1 190px; cursor:pointer; padding:3px; border-radius:10px;
}
.player-trigger:hover, .player-trigger:focus-visible { background:rgba(255,235,230,.08); }
.player-chevron { color:var(--accent-2); font-size:20px; line-height:1; }
.player-open .player-chevron { transform:rotate(180deg); }
.wl-avatar {
  flex: none;
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  border-radius: 11px;
  background: linear-gradient(135deg, rgba(255, 233, 226, 0.16), rgba(240, 100, 92, 0.2));
  border: 1px solid var(--stroke-strong);
  color: #fff3e4;
  font-size: 12.5px;
  font-weight: 800;
}
@media (max-width: 1120px) {
  .files-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .stat-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 720px) {
  .wl-top {
    align-items: stretch;
  }
  .wl-add {
    max-width: none;
  }
  .source-time {
    margin-left: 0;
    flex-basis: 100%;
  }
}
</style>
