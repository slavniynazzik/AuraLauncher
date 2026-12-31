<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { cleanError, state } from '../app/store';

const props = defineProps<{ name: string; uuid: string }>();
defineEmits(['close']);
type Action = 'stats' | 'ban' | 'unban' | 'grant' | 'reset';
interface Info {
  resetCode?:string; online: boolean; admin: boolean; banned: boolean; expires: number; linked: boolean;
  minutes: number; kills: number; mobs: number; deaths: number; lastSeen: number; firstPlayed: number;
}
const info = ref<Info | null>(null);
const view = ref<Action | ''>('');
const busy = ref(false);
const error = ref('');
const notice = ref('');
const code=ref('');
const copied=ref(false);
async function copyReset(){
  try{await navigator.clipboard.writeText(code.value);copied.value=true;}
  catch{error.value='Выделите код и нажмите Ctrl+C';}
}
const amount = ref('1');
const unit = ref('hours');
const confirmation = ref('');
const units = { minutes: 1, hours: 60, days: 1440, forever: 0 };
const minutes = computed(() => unit.value === 'forever' ? 0 :
  Number(amount.value) * units[unit.value as keyof typeof units]);
const valid = computed(() => unit.value === 'forever' ||
  (/^[1-9][0-9]*$/.test(amount.value) && minutes.value <= 5256000));
const protectedPlayer = computed(() => info.value?.admin || props.uuid === state.profile?.uuid);
function date(value: number) {
  return value ? new Date(value).toLocaleString('ru-RU', {dateStyle:'short',timeStyle:'short'}) : 'Не заходил';
}
function select(action: Action | '') {
  code.value='';copied.value=false;view.value = action;
  notice.value = error.value = confirmation.value = '';
}
async function request(action: Action) {
  if (busy.value) return;
  if (state.mode !== 'http') { error.value='Для управления игроками подключитесь к серверу'; return; }
  if (action === 'ban' && !valid.value) return;
  if ((action === 'grant'||action === 'reset') && confirmation.value !== props.name) return;
  busy.value = true;
  error.value = notice.value = '';
  try {
    const payload = { action, name:props.name, uuid:props.uuid,
      ...(action === 'ban' ? {minutes:minutes.value} : {}),
      ...(action === 'grant'||action === 'reset' ? {confirmation:confirmation.value} : {}) };
    info.value = await invoke<Info>('admin_player', {payload});
    if (action !== 'stats') {
      select('');
      if(action==='reset'){
        code.value=info.value.resetCode || '';
        delete info.value.resetCode;
        return;
      }
      notice.value = action === 'grant' ? 'Права выданы. Игроку нужно заново войти в лаунчер.' :
        action === 'ban' ? 'Бан применён' : 'Бан снят';
    }
  } catch (e) { error.value = cleanError(e); }
  finally { busy.value = false; }
}
onMounted(() => request('stats'));
</script>

<template>
  <div class="player-menu" aria-live="polite">
    <div class="line summary">
      <strong v-if="info">{{ info.online ? 'В сети' : 'Не в сети' }} · {{ info.admin ? 'Оператор' : 'Игрок' }}</strong>
      <span v-if="info && info.banned" class="warn">{{ info.expires ? 'Бан до ' + date(info.expires) : 'Бессрочный бан' }}</span>
      <span v-if="busy">Загрузка…</span>
      <button class="dismiss" type="button" aria-label="Закрыть меню" @click="$emit('close')">×</button>
    </div>
    <template v-if="info">
      <div class="line actions">
        <button type="button" :class="{active:view==='stats'}" :disabled="busy" @click="select('stats'); request('stats')">Статистика</button>
        <button v-if="info.banned" type="button" :disabled="busy" @click="select('unban')">Разбанить</button>
        <button v-else type="button" :disabled="busy || protectedPlayer" @click="select('ban')">Забанить</button>
        <button type="button" :disabled="busy || info.banned || protectedPlayer || !info.linked" @click="select('grant')">Выдать права администратора</button>
        <button type="button" :disabled="busy || uuid===state.profile?.uuid || info.online || info.banned" @click="select('reset')">Сбросить пароль</button>
      </div>
      <small v-if="info.online && !protectedPlayer">Для сброса пароля игрок должен выйти из игры.</small>
      <div v-if="code" class="line">
        <strong>Код для {{ name }} на 15 минут</strong>
        <code style="user-select:all">{{ code }}</code>
        <button type="button" @click="copyReset">{{ copied?'Скопировано':'Копировать' }}</button>
        <button type="button" @click="select('')">Скрыть</button>
        <small>Передайте код лично владельцу. В разделе «Регистрация» он вводит ник, новый пароль и этот код. При включённой 2FA игрок сам вводит код из приложения.</small>
      </div>
      <small v-if="!info.linked && !info.admin">Для выдачи прав игрок должен сначала войти в AuraLauncher с паролем PAL.</small>
      <div v-if="view==='stats'" class="metrics">
        <span>В игре<b>{{ Math.floor(info.minutes / 60) }} ч {{ info.minutes % 60 }} мин</b></span>
        <span>Убийства игроков<b>{{ info.kills }}</b></span>
        <span>Убито мобов<b>{{ info.mobs }}</b></span>
        <span>Смерти<b>{{ info.deaths }}</b></span>
        <span>Первый вход<b>{{ date(info.firstPlayed) }}</b></span>
        <span>Последний вход в игру<b>{{ info.online ? 'Сейчас в игре' : date(info.lastSeen) }}</b></span>
      </div>
      <form v-else-if="view" @submit.prevent="request(view)">
        <template v-if="view==='ban'">
          <strong>Забанить {{ name }} на сервере?</strong>
          <div class="line">
            <input v-if="unit!=='forever'" v-model="amount" type="text" inputmode="numeric" maxlength="7" aria-label="Срок бана" />
            <select v-model="unit" aria-label="Единица времени">
              <option value="minutes">Минуты</option><option value="hours">Часы</option>
              <option value="days">Дни</option><option value="forever">Бессрочно</option>
            </select>
          </div>
          <small v-if="!valid" class="warn">Укажите целое число от 1. Максимальный срок — 3650 дней.</small>
          <small v-else>{{ unit==='forever' ? 'До ручной разблокировки' : 'До ' + date(Date.now()+minutes*60000) }} · Игрок будет отключён.</small>
        </template>
        <strong v-else-if="view==='unban'">Снять бан с {{ name }}?</strong>
        <template v-else-if="view==='reset'">
          <strong>Выдать код сброса пароля PAL для {{ name }}?</strong>
          <span>Проверьте личность владельца. Если включена 2FA, игроку понадобится код из приложения. Старый пароль останется действительным до использования кода. Введите ник для подтверждения.</span>
          <input v-model="confirmation" :placeholder="name" autocomplete="off" aria-label="Подтвердите ник для сброса" />
        </template>
        <template v-else>
          <strong>Выдать {{ name }} права оператора Paper и доступ к админке Aura?</strong>
          <span>Игрок сможет выполнять команды оператора и выдавать права другим. Введите ник для подтверждения.</span>
          <input v-model="confirmation" :placeholder="name" aria-label="Ник для подтверждения" autocomplete="off" />
        </template>
        <div class="line">
          <button type="submit" class="confirm" :disabled="busy || (view==='ban' && !valid) || ((view==='grant'||view==='reset') && confirmation!==name)">
            {{ view==='reset' ? 'Выдать код сброса' : view==='grant' ? 'Выдать права' : view==='ban' ? 'Подтвердить бан' : 'Снять бан' }}
          </button>
          <button type="button" :disabled="busy" @click="select('')">Отмена</button>
        </div>
      </form>
    </template>
    <span v-if="notice">{{ notice }}</span>
    <div v-if="error" class="line warn">{{ error }} <button type="button" @click="select(''); request('stats')">Обновить</button></div>
  </div>
</template>

<style scoped>
.player-menu { flex:1 0 100%; display:grid; gap:11px; min-width:0; border-top:1px solid var(--stroke); padding:10px 3px 4px; font-size:13px; color:var(--text); }
.line { display:flex; flex-wrap:wrap; gap:8px; align-items:center; }
.summary strong, .active { color:var(--accent-2); }
button, input, select { background:rgba(255,230,220,.065); border:1px solid var(--stroke); border-radius:11px; padding:9px 12px; color:inherit; font:inherit; }
button { cursor:pointer; font-weight:700; }
button:hover:not(:disabled), .active { background:rgba(255,155,128,.16); }
button:disabled { opacity:.45; cursor:not-allowed; }
button.dismiss { margin-left:auto; padding:0 8px; font-size:20px; }
button.confirm { background:#a6384e; color:white; }
button.confirm:hover:not(:disabled) { background:#bf455c; }
input { width:175px; max-width:100%; }
.line input { width:96px; }
option { color:#fff; background:#41212e; }
form { display:grid; gap:10px; }
.metrics { display:grid; grid-template-columns:repeat(auto-fit,minmax(135px,1fr)); gap:7px; }
.metrics span { background:rgba(255,230,220,.055); padding:10px; border-radius:10px; }
.metrics b { display:block; margin-top:5px; font-size:14px; color:var(--text); }
small,.metrics span { font-size:12px; color:var(--muted); }
.warn { color:#ffbda8; }
</style>
