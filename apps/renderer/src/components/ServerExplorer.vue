<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import AuraIcon from './AuraIcon.vue';

interface Entry { name:string; directory:boolean; size:number; modified:number; readable:boolean }
interface Listing { entries?:Entry[]; text?:string; truncated?:boolean }
const path=ref(''), query=ref(''), error=ref(''), busy=ref(false);
const result=ref<Listing>({});
const parts=computed(()=>path.value.split('/').filter(Boolean));
const preview=computed(()=>typeof result.value.text==='string');
const rows=computed(()=>(result.value.entries || []).filter(e=>e.name.toLowerCase().includes(query.value.trim().toLowerCase())));
const date=new Intl.DateTimeFormat('ru-RU',{day:'2-digit',month:'2-digit',year:'numeric',hour:'2-digit',minute:'2-digit'});
function bytes(n:number) {
  const i=Math.min(3,Math.floor(Math.log(Math.max(1,n))/Math.log(1024)));
  return (n/1024**i).toLocaleString('ru-RU',{maximumFractionDigits:1})+' '+['Б','КБ','МБ','ГБ'][i];
}
async function open(next:string) {
  if(busy.value) return;
  busy.value=true;
  error.value='';
  try {
    const data=await invoke<Listing>('admin_server_files',{path:next});
    if(next!==path.value) query.value='';
    result.value=data;
    path.value=next;
  } catch(e) { error.value=String(e); } finally { busy.value=false; }
}
onMounted(()=>open('plugins'));
</script>

<template>
  <div class="server-files">
    <div class="bar">
      <button class="back" aria-label="На уровень выше" :disabled="!path || busy" @click="open(parts.slice(0,-1).join('/'))">←</button>
      <nav aria-label="Путь">
        <button @click="open('')">Сервер</button>
        <span v-for="(part,i) in parts" :key="i"> / <button :disabled="i===parts.length-1" @click="open(parts.slice(0,i+1).join('/'))">{{ part }}</button></span>
      </nav>
      <button class="refresh" :disabled="busy" @click="open(path)"><AuraIcon name="refresh" :size="15" /> Обновить</button>
    </div>
    <p v-if="error" role="alert">{{ error }}</p>
    <p v-if="busy" role="status">Загрузка…</p>
    <template v-else-if="preview">
      <p>Просмотр конфигурации · чувствительные параметры фильтруются</p>
      <pre tabindex="0">{{ result.text }}</pre>
    </template>
    <template v-else>
      <div class="search"><AuraIcon name="search" :size="16" /><input v-model="query" placeholder="Поиск в текущей папке" aria-label="Поиск в текущей папке" /><small>{{ rows.length }} из {{ (result.entries || []).length }}</small></div>
      <div class="table">
        <div class="row heading"><span>Имя</span><span>Размер</span><span>Изменено</span><span /></div>
        <button v-for="entry in rows" :key="entry.name" class="row" :disabled="!entry.readable"
          :title="entry.readable ? entry.name : 'Только сведения о файле или папке'"
          @click="open(path ? path+'/'+entry.name : entry.name)">
          <span class="filename" :class="{folder:entry.directory}"><AuraIcon :name="entry.directory ? 'folder' : 'news'" :size="17" /><b>{{ entry.name }}</b></span>
          <span>{{ entry.directory ? '—' : bytes(entry.size) }}</span>
          <span>{{ date.format(entry.modified) }}</span>
          <span>{{ entry.readable ? '›' : '·' }}</span>
        </button>
        <p v-if="!rows.length && !error">{{ query ? 'Совпадений нет' : 'Нет доступных файлов' }}</p>
      </div>
      <p v-if="result.truncated">Показаны первые 1 000 записей.</p>
      <p>Только чтение · конфиги до 512 КБ. Служебные каталоги и секреты ограничены.</p>
    </template>
  </div>
</template>
<style scoped>
.server-files {min-width:0;font-size:13px;color:var(--text)}
.bar,.search,.filename,.refresh {display:flex;align-items:center;gap:10px}
.bar {margin:14px 0;flex-wrap:wrap}
nav {flex:1;overflow-wrap:anywhere;color:#ffb99f;font-weight:700}
button {color:inherit;cursor:pointer}
button:disabled {cursor:default}
nav button:disabled {color:var(--text)}
.back,.refresh,.search {border:1px solid var(--stroke);border-radius:12px;padding:9px 13px}
.back {font-size:18px;padding:5px 12px}
.back:disabled {opacity:.4}
.search {background:#200e173d;color:var(--muted);margin-bottom:12px}
.search input {flex:1;min-width:0;color:var(--text);outline:none}
.search:focus-within {border-color:#ff876c}
.table,pre {max-height:460px;overflow:auto;background:#170b142e;border-radius:12px;border:1px solid var(--stroke)}
.row {display:grid;grid-template-columns:minmax(0,1fr) 90px 140px 16px;align-items:center;gap:12px;padding:12px 16px;width:100%;text-align:right;font-size:12px;color:var(--muted);border-bottom:1px solid var(--stroke)}
.row span:first-child {text-align:left}
.heading {position:sticky;top:0;background:#46202d;font-weight:700;z-index:1}
button.row:enabled:hover,.refresh:hover {background:#ffffff0c}
.filename {min-width:0;color:var(--text)}
.filename b {overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.filename svg {flex-shrink:0}
.folder {color:#ffd2af}
.row:disabled .filename {opacity:.65}
p {margin:12px;color:var(--muted);font-size:12px}
[role=alert] {color:#ffb296}
pre {padding:16px;font:13px/1.65 Consolas,monospace;white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;tab-size:2}
</style>
