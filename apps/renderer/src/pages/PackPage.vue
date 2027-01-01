<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { cleanError, isBusy, setPage, showToast, state } from '../app/store';
import { markdownTexts, translatedText } from '../app/markdown';
import { translateLines, requestRussian } from '../app/translate';
import MarkdownText from '../components/MarkdownText.vue';
import AuraIcon from '../components/AuraIcon.vue';

import {account,mod,browse,diagnostics} from '../app/library'
import CachedImage from '../components/CachedImage.vue'
import ManifestManager from '../components/ManifestManager.vue'
const categories:Record<string,string[][]>={
 mod:[['optimization','Оптимизация'],['utility','Утилиты'],['decoration','Декор'],['adventure','Приключения'],['library','Библиотеки'],['worldgen','Генерация мира'],['technology','Технологии']],
 resourcepack:[['16x','16×'],['32x','32×'],['64x','64×'],['128x','128×'],['gui','Интерфейс'],['realistic','Реализм']],
 shader:[['potato','Слабые ПК'],['low','Низкие'],['medium','Средние'],['high','Высокие'],['shadows','Тени'],['reflections','Отражения']]
}
const recommendations=ref<Record<string,string>>({})
const kind=ref('mod'),openSource=ref(false),stars=ref<string[]>([]),favorites=ref(false)
const kinds=[['mod','Моды'],['resourcepack','Ресурспаки'],['shader','Шейдеры']]
const sections=['Описание','Галерея','Версии','Изменения','Зависимости']
const pane=ref(0),full=ref(false),versions=ref<any[]>([]),pin=ref(''),versionsError=ref('')
const automatic=ref(localStorage.getItem('autoRu')==='1')
watch(automatic,v=>localStorage.setItem('autoRu',v?'1':'0'))
const audit=ref<Record<string,any>>({}),checking=ref(false)
const warnings=computed(()=>diagnostics(snap.value.files,audit.value,version.value))
const available=computed(()=>snap.value.files.filter(f=>f.enabled&&next(f)))
const dependency:Record<string,string>={required:'Обязательно',optional:'Рекомендуется',incompatible:'Конфликт',embedded:'Встроено'}
function next(f:Entry){
 const info=audit.value[f.path]
 return info&&!info.managed&&info.hash===f.sha1&&info.next
}
function installed(id:string){
 const f=snap.value.files.find(f=>audit.value[f.path]?.project===id&&audit.value[f.path]?.hash===f.sha1)
 return f?(f.enabled?'Установлено':'Отключено'):'Добавить'
}
async function check(silent=false){
 if(checking.value||!state.profile)return
 checking.value=true
 try{audit.value=await invoke('pack_action',{payload:{action:'audit'}})}
 catch(e){if(!silent)error.value=cleanError(e)}finally{checking.value=false}
}
async function update(list:Entry[]){
 for(const f of list){
   if(!next(f))continue
   await act('update',{path:f.path,sha1:f.sha1,version:next(f)})
   if(error.value)break
 }
 await check(true)
}
async function star(id:string){
 try{stars.value=(await account({favorite:id,enabled:!stars.value.includes(id)})).favorites;if(favorites.value)void search()}
 catch(e){error.value=cleanError(e)}
}

type Entry = { sha1?:string;previous?:boolean; path:string; size:number; optional?:boolean; enabled?:boolean };
type Snapshot = { files:Entry[]; server:Entry[]; selected:string[]; added:number };
type Hit = { project_id:string; title:string; author:string; icon_url:string; description:string; downloads:number };
type Item = { path:string; label:string; size:number; channel:string; project:string };
const library=ref(false), busy=ref(false), loading=ref(false);
const query=ref(''), filter=ref('all'), category=ref(''), sort=ref('downloads'), offset=ref(0);
const snap=ref<Snapshot>({files:[],server:[],selected:[],added:0});
const hits=ref<Hit[]>([]), count=ref(0), error=ref(''), searchError=ref('');
const preview=ref<Item[]>([]), project=ref<Hit|null>(null), removing=ref('');
const picker=ref<HTMLInputElement|null>(null), importDir=ref('mods');
const version=computed(()=>state.server?.version||state.config.version);
const blocked=computed(()=>busy.value||isBusy()||!state.profile);
const groups=[['all','Все'],['required','Обязательные'],['optional','На выбор'],['personal','Личные']];
const dirs:Record<string,string>={mods:'Мод',resourcepacks:'Ресурспак',shaderpacks:'Шейдеры',config:'Настройки'};
const rows=computed(()=>{
  const byPath=new Map(snap.value.files.map(f=>[f.path.toLowerCase(),f]));
  const managed=snap.value.server.map(f=>{
    const local=byPath.get(f.path.toLowerCase());
    byPath.delete(f.path.toLowerCase());
    return {...f,group:f.optional?'optional':'required',enabled:f.optional?snap.value.selected.includes(f.path):true,ready:!!local?.enabled};
  });
  return [...managed,...[...byPath.values()].map(f=>({...f,group:'personal',ready:true}))];
});
const visible=computed(()=>rows.value.filter(f=>(filter.value==='all'||filter.value===f.group)&&f.path.toLowerCase().includes(query.value.toLowerCase().trim())));
const size=(n:number)=>n<1048576?Math.ceil(n/1024)+' КБ':(n/1048576).toFixed(1)+' МБ';
const downloads=(n:number)=>new Intl.NumberFormat('ru-RU',{notation:'compact',maximumFractionDigits:1}).format(n);
const totalSize=computed(()=>size(preview.value.reduce((n,f)=>n+f.size,0)));
let seq=0;
async function act(action:string,params:Record<string,unknown>={}){
  if(busy.value||!state.profile)return;
  busy.value=true;error.value='';
  try {
    const data=await invoke<Snapshot>('pack_action',{payload:{action,...params}});
    if(action==='optional'){
      showToast('Выбор сохранён. Обновляем сборку…');
      return;
    }
    snap.value=data;
    removing.value='';
    if(action==='install'||action==='import'){
      showToast(data.added?'Добавлено файлов: '+data.added:'Эта версия уже установлена');
      selected.value=null;project.value=null; library.value=false;filter.value='all';query.value='';
    }
    if(['install','import','rollback','remove'].includes(action))void check(true)
    if(action==='remove')showToast('Файл перемещён в .aura-removed');
  }catch(e){error.value=cleanError(e);}
  finally{busy.value=false;}
}
async function sync(){
  try{error.value='';await invoke('sync_client_files');}
  catch(e){error.value=cleanError(e);}
}
watch(()=>state.launch.status,(status,old)=>{
  if(status==='error'&&old!=='error')error.value=state.launch.error||'Ошибка синхронизации';
  if(status==='idle'&&old!=='idle')void act('list');
});
onMounted(async()=>{
 if(browse.value){browse.value=false;tab(true)}
 if(state.profile)void account().then(p=>{
   stars.value=p.favorites
   for(const f of p.catalog?.files||[])if(f.type==='recommended')recommendations.value={...recommendations.value,[f.path]:f.note||'Выбор сервера'}
 }).catch(()=>{})
 await act('list');void check(true)
});
async function search(page=0){
  const n=++seq;loading.value=true;searchError.value='';offset.value=page;hits.value=[];count.value=0;
  try {
    if(favorites.value){
 const projects=stars.value.length?await mod('favorites',{ids:stars.value}):[]
 if(n!==seq)return
 const filtered=projects.filter((p:any)=>p.project_type===kind.value&&p.title.toLowerCase().includes(query.value.toLowerCase())&&(!category.value||p.categories.includes(category.value)))
 count.value=filtered.length;hits.value=filtered.slice(page,page+12).map((p:any)=>({...p,project_id:p.id,author:p.slug}));return
 }
 const res=await invoke<{hits:Hit[];total_hits:number}>('modrinth',{payload:{action:'search',kind:kind.value,open:openSource.value,query:query.value.trim(),sort:sort.value,category:category.value,offset:page}});
    if(n===seq){hits.value=res.hits;count.value=res.total_hits;}
  }catch(e){if(n===seq)searchError.value=cleanError(e);}
  finally{if(n===seq)loading.value=false;}
}
function tab(open:boolean){
  if(busy.value)return;
  if(selected.value && open){back();return;}
  selected.value=null;library.value=open;query.value=error.value=searchError.value='';project.value=null;removing.value='';
  if(open)void search(); else void act('list');
}
async function inspect(hit:Hit,choice=""){
  if(blocked.value)return;
  pin.value=choice;preview.value=[];project.value=hit;busy.value=true;error.value='';
  try{preview.value=await invoke<Item[]>('modrinth',{payload:{action:'plan',kind:kind.value,version:choice,project:hit.project_id}});}
  catch(e){error.value=cleanError(e);}
  finally{busy.value=false;}
}
function pick(){picker.value?.click();}
async function upload(e:Event){
  const input=e.target as HTMLInputElement;
  const f=input.files?.[0];input.value='';if(!f)return;
  if(f.size>64*1024*1024){error.value='Файл больше 64 МБ';return;}
  const path=importDir.value+'/'+f.name;
  const reader=new FileReader();
  reader.onload=()=>act('import',{path,content:String(reader.result).split(',')[1]});
  reader.onerror=()=>{error.value='Не удалось прочитать файл';};
  reader.readAsDataURL(f);
}

type Slide={url:string; title?:string; description?:string; featured?:boolean; ordering?:number};
type Detail={body:string;gallery:Slide[];categories:string[];updated:string;published:string;followers:number;license:{name:string;id:string}};
const selected=ref<Hit|null>(null), detail=ref<Detail|null>(null), detailError=ref('');
const slide=ref(0), broken=ref<string[]>([]);
const gallery=computed(()=>(detail.value?.gallery||[])
  .filter(g=>g.url.startsWith('https://cdn.modrinth.com/')&&!broken.value.includes(g.url))
  .sort((a,b)=>Number(!!b.featured)-Number(!!a.featured)||(a.ordering||0)-(b.ordering||0)));
const photo=computed(()=>gallery.value[slide.value]);
const body=computed(()=>(detail.value?.body||'').slice(0,120000)
  .replace(/<br\s*\/?>/gi,'\n').replace(/<\/?[a-z][^>]*>/gi,'')
  .replace(/!\[[^\]]*\]\([^)]*\)/g,'').replace(/\[\s*\]\([^)]*\)/g,'').trim());
const date=(s:string)=>new Date(s).toLocaleDateString('ru-RU');
let detailSeq=0, scrollY=0;
const russian=ref(false), translating=ref(false), translationError=ref('');
const dictionary=ref<Map<string,string>>();
const activeTranslation=computed(()=>russian.value?dictionary.value:undefined);
const tr=(s:string)=>translatedText(s,activeTranslation.value);
function resetTranslation(){
  russian.value=false;translating.value=false;translationError.value='';dictionary.value=undefined;
}
async function toggleLanguage(){
  if(!selected.value||!detail.value||translating.value)return;
  if(dictionary.value){russian.value=!russian.value;return;}
  const ticket=detailSeq;
  const active=()=>ticket===detailSeq;
  translating.value=true;translationError.value='';
  try{
    const texts=[selected.value.description,...markdownTexts(body.value),
      ...gallery.value.flatMap(g=>[g.title||'',g.description||''])];
    const key='ru:'+selected.value.project_id+':'+detail.value.updated
    const saved=localStorage.getItem(key)
    const translations=saved?new Map<string,string>(JSON.parse(saved)):await translateLines(texts,requestRussian,active)
    if(!saved)try{
      const keys=Object.keys(localStorage).filter(k=>k.startsWith('ru:'))
      if(keys.length>=24)localStorage.removeItem(keys[0])
      localStorage.setItem(key,JSON.stringify([...translations]))
    }catch{ /* quota */ }
    if(active()){dictionary.value=translations;russian.value=true;}
  }catch(e){if(active())translationError.value=cleanError(e);}
  finally{if(active())translating.value=false;}
}
function scroller(){return document.querySelector<HTMLElement>('.page-scroll');}
async function openDetail(hit:Hit){
  if(!selected.value)scrollY=scroller()?.scrollTop||0;
  resetTranslation();selected.value=hit;detail.value=null;detailError.value='';slide.value=0;broken.value=[];
  const ticket=++detailSeq;
  pane.value=0;versions.value=[];versionsError.value=''
  void mod('versions',{project:hit.project_id,kind:kind.value}).then(v=>{if(ticket===detailSeq)versions.value=v}).catch(e=>{if(ticket===detailSeq)versionsError.value=cleanError(e)})
  void nextTick(()=>{scroller()?.scrollTo(0,0);document.getElementById('back-catalog')?.focus();});
  try{
    const result=await invoke<Detail>('modrinth',{payload:{action:'detail',project:hit.project_id}});
    if(ticket===detailSeq){detail.value=result;if(automatic.value)void toggleLanguage()}
  }catch(e){if(ticket===detailSeq)detailError.value=cleanError(e);}
}
function back(){
  const id=selected.value?.project_id;
  resetTranslation();++detailSeq;selected.value=null;detail.value=null;
  void nextTick(()=>{
    document.getElementById('mod-'+id)?.focus({preventScroll:true});
    scroller()?.scrollTo(0,scrollY);
  });
}
</script>

<template>
  <div class="pack">
    <header class="heading">
      <div><small>AURACRAFT · FABRIC {{ version }}</small><h1>Моя сборка</h1></div>
      <div class="tabs">
        <button :class="{active:!library}" @click="tab(false)"><AuraIcon name="folder" :size="16"/>Мои файлы</button>
        <button :class="{active:library}" @click="tab(true)"><AuraIcon name="cube" :size="16"/>Modrinth</button>
      </div>
    </header>
    <div v-if="!state.profile" class="notice">Войдите в аккаунт, чтобы изменять сборку.<button @click="setPage('home')">Войти</button></div>
    <div v-if="isBusy()" class="notice">{{ state.launch.message }}<button @click="setPage('downloads')">К загрузкам</button></div>
    <div v-if="error && !project" class="notice warn" role="alert">{{ error }}<button @click="error=''">Закрыть</button></div>
    <template v-if="!library">
      <div class="panel intro">
        <div><h2>Файлы сборки · {{ rows.length }}</h2><p>Обязательные файлы обновляются перед игрой. Остальные выбираете вы.</p></div>
        <button class="primary" :disabled="blocked" @click="sync"><AuraIcon name="refresh" :size="16"/>Обновить сборку</button>
      </div>
      <div class="bar">
        <button v-for="g in groups" :key="g[0]" :class="{active:filter===g[0]}" @click="filter=g[0]">{{ g[1] }}</button>
        <input v-model="query" placeholder="Поиск по файлам" aria-label="Поиск по файлам"/>
      </div>
      <div class="bar"><button :disabled="blocked||checking" @click="check(false)">{{ checking?'Проверяем…':'Проверить обновления' }}</button>
        <button v-if="available.length" class="primary" :disabled="blocked||checking" @click="update(available)">Обновить всё · {{ available.length }}</button>
      </div>
      <details v-if="warnings.length" class="panel warn"><summary>Проверить совместимость · {{ warnings.length }}</summary><p v-for="w in warnings" :key="w">{{ w }}</p></details>
      <section class="panel list">
        <div v-for="f in visible" :key="f.path+String(f.enabled)" class="row">
          <span class="tile"><AuraIcon :name="f.path.startsWith('mods/')?'cube':'folder'" :size="20"/></span>
          <div class="name"><strong>{{ f.path.split('/')[1] }}</strong><p>{{ dirs[f.path.split('/')[0]] }} · {{ size(f.size) }} · {{ f.group==='personal'?'Личный':f.group==='optional'?(recommendations[f.path]?'Рекомендуется · '+recommendations[f.path]:'На выбор'):'Обязательный' }}{{ f.enabled && !f.ready?' · Ожидает загрузки':'' }}</p></div>
          <span v-if="f.group==='required'" class="locked"><AuraIcon name="shield" :size="16"/>Сервер</span>
          <template v-else>
            <button v-if="f.enabled && next(f)" :disabled="blocked" @click="update([f])">Обновить · {{ audit[f.path].newLabel }}</button>
            <button v-if="f.group==='personal'&&f.enabled&&f.previous" :disabled="blocked" @click="act('rollback',{path:f.path,sha1:f.sha1})">Откатить</button>
            <button class="switch" role="switch" :aria-label="f.path" :aria-checked="String(f.enabled)" :class="{on:f.enabled}" :disabled="blocked" @click="f.group==='optional'?act('optional',{path:f.path,enabled:!f.enabled}):act('toggle',{path:f.path,enabled:f.enabled})"><i/></button>
            <button v-if="f.group==='personal'" :disabled="blocked" @click="removing===f.path?act('remove',{path:f.path,enabled:f.enabled}):removing=f.path">{{ removing===f.path?'Подтвердить':'Убрать' }}</button>
          </template>
        </div>
        <div v-if="!visible.length" class="empty">
          <span class="tile"><AuraIcon name="cube" :size="27"/></span>
          <h2>{{ busy?'Проверяем файлы…':rows.length?'Файлы не найдены':'Добавьте первый мод' }}</h2>
          <p>Откройте каталог Fabric {{ version }} или выберите файл на компьютере.</p>
          <button @click="tab(true)">Открыть Modrinth →</button>
        </div>
      </section>
      <div class="panel intro">
        <div><h2>Добавить с компьютера</h2><p>До 64 МБ. Устанавливайте моды только из доверенных источников.</p></div>
        <div class="bar">
          <select v-model="importDir" aria-label="Тип файла"><option value="mods">Мод · JAR</option><option value="resourcepacks">Ресурспак · ZIP</option><option value="shaderpacks">Шейдеры · ZIP</option></select>
          <input ref="picker" hidden type="file" :accept="importDir==='mods'?'.jar':'.zip'" @change="upload"/>
          <button :disabled="blocked" @click="pick">Выбрать файл</button>
        </div>
      </div>
    </template>
    <template v-else>
      <section v-if="selected" class="details" @keydown.esc="full ? full=false : !project && back()">
        <div class="bar"><button id="back-catalog" @click="back">← К каталогу</button><small>MODRINTH</small>
          <button v-if="detail" class="translate" :disabled="translating" :aria-pressed="russian" title="Текст страницы переводится через Google Переводчик" @click="toggleLanguage">
            {{ translating?'Переводим…':russian?'Показать оригинал':'Перевести на русский' }}
          </button>
        </div>
        <div v-if="translationError" class="notice warn" role="alert">{{ translationError }}<button @click="toggleLanguage">Повторить</button></div>
        <div class="panel intro">
          <CachedImage v-if="selected.icon_url && selected.icon_url.startsWith('https://cdn.modrinth.com/')" class="logo" :src="selected.icon_url" alt="" @error="selected.icon_url=''"/>
          <div class="summary">
            <small>{{ selected.author }} · FABRIC {{ version }}</small>
            <h1>{{ selected.title }}</h1><p>{{ tr(selected.description) }}</p>
            <div class="bar"><span class="locked"><AuraIcon name="download" :size="16"/>{{ downloads(selected.downloads) }}</span>
              <span v-if="detail">♥ {{ downloads(detail.followers) }}</span>
              <span v-for="tag in detail && detail.categories" :key="tag" class="tag">{{ tag }}</span>
            </div>
          </div>
          <button v-if="state.profile" class="primary" :disabled="blocked" @click="inspect(selected)"><AuraIcon name="download" :size="16"/>Добавить в сборку</button>
          <button v-else class="primary" @click="setPage('home')">Войти для установки</button>
        </div>
        <div v-if="detailError" class="notice warn">{{ detailError }}<button @click="openDetail(selected)">Повторить</button></div>
        <div v-else-if="!detail" class="panel empty" role="status">Загружаем страницу мода…</div>
        <div v-else class="columns">
          <div class="details">
            <div class="bar"><button v-for="(s,i) in sections" :key="s" :class="{active:pane===i}" @click="pane=i">{{ s }}</button></div>
            <section v-if="pane>=2" class="panel">
              <p v-if="!versions.length">{{ versionsError||'Нет совместимых версий' }}</p>
              <article v-for="v in versions" :key="v.id" class="release">
                <div class="heading"><strong>{{ v.version_number }} · {{ v.version_type }}</strong>{{ date(v.date_published) }}
                <button v-if="pane===2" :disabled="blocked" @click="inspect(selected,v.id)">Выбрать</button></div>
                <MarkdownText v-if="pane===3" :source="v.changelog||'Нет описания изменений'"/>
                <template v-if="pane===4"><p v-if="!v.dependencies.length">Нет зависимостей</p>
                <p v-for="(d,j) in v.dependencies" :key="j">{{ dependency[d.dependency_type] }} · {{ d.file_name||d.project_id||d.version_id }}</p></template>
              </article>
            </section>
            <p v-if="pane===1&&!photo">Скриншотов пока нет</p>
            <section v-if="pane===1&&photo" class="panel gallery">
              <button v-if="full" class="veil zoom" @click="full=false"><CachedImage :src="photo.url" alt="Закрыть"/></button>
              <div class="heading"><h2>Галерея</h2>
                <div v-if="gallery.length>1" class="bar">
                  <button aria-label="Предыдущий скриншот" @click="slide=(slide+gallery.length-1)%gallery.length">←</button>
                  {{ slide+1 }} / {{ gallery.length }}
                  <button aria-label="Следующий скриншот" @click="slide=(slide+1)%gallery.length">→</button>
                </div>
              </div>
              <CachedImage @click="full=true" class="screen" :key="photo.url" :src="photo.url" :alt="photo.title||selected.title" referrerpolicy="no-referrer" @error="broken.push(photo.url);slide=0"/>
              <strong v-if="photo.title">{{ tr(photo.title) }}</strong><p v-if="photo.description">{{ tr(photo.description) }}</p>
              <div v-if="gallery.length>1" class="thumbs">
                <button v-for="(image,i) in gallery" :key="image.url" :aria-label="'Скриншот '+(i+1)" :aria-pressed="slide===i" @click="slide=i"><CachedImage :src="image.url" loading="lazy" alt="" referrerpolicy="no-referrer"/></button>
              </div>
            </section>
            <section v-if="pane===0" class="panel"><h2>Описание</h2><MarkdownText v-if="body" :source="body" :translations="activeTranslation"/><p v-else>{{ tr(selected.description) }}</p></section>
          </div>
          <aside class="panel"><h2>О проекте</h2>
            <p>Автор</p>{{ selected.author }}
            <p>Загрузки</p>{{ selected.downloads.toLocaleString('ru-RU') }}
            <p>Опубликован</p>{{ date(detail.published) }}
            <p>Обновлён</p>{{ date(detail.updated) }}
            <p>Лицензия</p>{{ detail.license.name || detail.license.id || 'Не указана' }}
          </aside>
        </div>
      </section>
      <template v-else>
      <div class="bar">
        <button v-for="k in kinds" :key="k[0]" :class="{active:kind===k[0]}" @click="kind=k[0];category='';search()">{{ k[1] }}</button>
        <button :class="{active:favorites}" @click="favorites=!favorites;search()">★ Избранное</button>
        <label v-if="!favorites"><input type="checkbox" v-model="openSource" @change="search()"/> Открытый код</label>
        <label title="Через Google Переводчик"><input type="checkbox" v-model="automatic"/> Автоперевод</label>
      </div>
      <form class="bar panel" @submit.prevent="search()">
        <input v-model="query" aria-label="Название мода" placeholder="Поиск на Modrinth" maxlength="100"/>
        <select v-model="category" aria-label="Категория" @change="search()">
          <option value="">Все категории</option><option v-for="c in categories[kind]" :key="c[0]" :value="c[0]">{{ c[1] }}</option>
        </select>
        <select v-if="!favorites" v-model="sort" aria-label="Сортировка" @change="search()"><option value="downloads">Популярные</option><option value="relevance">По совпадению</option><option value="updated">Обновлённые</option><option value="newest">Новые</option></select>
        <button type="submit" class="primary"><AuraIcon name="search" :size="16"/>Найти</button>
      </form>
      <div v-if="loading || searchError || !hits.length" class="panel empty">{{ loading?'Загружаем Modrinth…':searchError||'Нет совпадений для Fabric '+version }}</div>
      <div v-else class="heading"><h2>Для Minecraft {{ version }}</h2><span>{{ offset+1 }}–{{ offset+hits.length }} из {{ count }}</span></div>
      <div class="catalog">
        <article v-for="hit in hits" :key="hit.project_id" class="panel card" @click="openDetail(hit)">
          <div class="row">
            <CachedImage v-if="hit.icon_url && hit.icon_url.startsWith('https://cdn.modrinth.com/')" :src="hit.icon_url" @error="hit.icon_url=''" referrerpolicy="no-referrer" alt=""/>
            <span v-else class="tile"><AuraIcon name="cube" :size="23"/></span>
            <div class="name"><h2><button class="open-mod" :id="'mod-'+hit.project_id" :title="hit.title" @click.stop="openDetail(hit)">{{ hit.title }}</button></h2><p>{{ hit.author }}</p></div>
          <button class="star" :aria-pressed="stars.includes(hit.project_id)" title="Избранное" @click.stop="star(hit.project_id)">{{ stars.includes(hit.project_id)?'★':'☆' }}</button></div>
          <p class="desc">{{ hit.description }}</p>
          <div class="heading"><span class="locked"><AuraIcon name="download" :size="15"/>{{ downloads(hit.downloads) }}</span><button class="install" :disabled="blocked" @click.stop="inspect(hit)">{{ installed(hit.project_id) }}</button></div>
        </article>
      </div>
      <div v-if="hits.length" class="bar pages"><button :disabled="offset===0" @click="search(offset-12)">← Назад</button><span>{{ Math.floor(offset/12)+1 }}</span><button :disabled="offset+12>=count" @click="search(offset+12)">Далее →</button></div>
      </template>
      <div v-if="project" class="veil" @click.self="!busy && (project=null)">
        <section class="panel dialog" role="dialog" aria-modal="true" aria-label="Установка мода">
          <small>MODRINTH · FABRIC {{ version }}</small><h2>{{ project.title }}</h2>
          <p v-if="busy">{{ preview.length?'Загрузка и проверка файлов…':'Проверяем совместимость и зависимости…' }}</p>
          <p v-if="error" class="warn" role="alert">{{ error }}</p>
          <template v-if="preview.length">
            <ManifestManager v-if="state.profile && state.profile.role==='admin'" :items="preview"/>
            <p>Проект и обязательные зависимости · {{ totalSize }}</p>
            <div v-for="file in preview" :key="file.path" class="row">
              <div class="name"><strong>{{ file.path.split('/')[1] }}</strong><p>{{ file.label }} · {{ file.channel }}</p></div>{{ size(file.size) }}
            </div>
            <p>Моды исполняют код на вашем компьютере. Проверьте автора и список файлов перед установкой.</p>
          </template>
          <div class="bar"><button :disabled="busy" @click="project=null;error=''">Закрыть</button><button v-if="preview.length" class="primary" :disabled="blocked" @click="act('install',{kind:kind,version:pin,project:project.project_id,plan:preview})">Установить</button></div>
        </section>
      </div>
    </template>
  </div>
</template>

<style scoped>
.pack {display:flex;flex-direction:column;gap:18px;color:var(--text);font-size:13px;padding-bottom:24px}
.heading,.bar,.intro,.row,.notice,.locked,.tabs,button {display:flex;align-items:center;gap:12px}
.heading,.intro,.notice {justify-content:space-between;flex-wrap:wrap}
.bar,.tabs {flex-wrap:wrap;gap:8px}
small,.locked {color:var(--accent-2);font-weight:800}
small {font-size:11px;letter-spacing:1.6px}
h1 {font-size:32px;line-height:1.12;margin-top:6px;letter-spacing:-1px}
h2 {font-size:17px;font-weight:800;letter-spacing:-.4px}
p,.heading>span {color:var(--muted);line-height:1.55;font-size:12.5px}
.intro p {margin-top:5px}
.panel,.notice {padding:20px;border:1px solid var(--stroke);border-radius:23px;background:var(--card);box-shadow:var(--shadow-card)}
.intro {background:linear-gradient(115deg,#762f40,#401724 75%)}
button,select,input,.tabs {border-radius:14px;border:1px solid var(--stroke);background:rgba(255,230,220,.055);color:inherit;font:inherit}
button,select,input {height:40px;padding:0 15px;min-width:0}
input {flex:1 1 175px;background:rgba(26,6,14,.32)}
input[hidden] {display:none}
button,select {cursor:pointer;font-weight:750}
button {justify-content:center;gap:8px}
button:hover:not(:disabled),select:hover {background-color:rgba(255,229,220,.13);border-color:var(--stroke-strong)}
button:disabled {opacity:.48;cursor:default}
button:focus-visible,input:focus,select:focus {outline:2px solid var(--accent-2)}
option {background:#391423;color:#ffefe8}
.tabs {padding:4px;background:#1f0a1177;border-radius:18px;gap:2px}
.tabs button {border:none;background:none;height:38px}
.tabs button.active,button.primary {background:var(--grad-accent);color:white;box-shadow:0 10px 24px -11px #ef5363cc}
.bar button.active {background:#ffe5d4;color:#552439}
.list {padding:6px 18px}
.row {padding:12px 0}
.list .row+.row,.dialog .row {border-top:1px solid var(--stroke)}
.name {flex:1;min-width:0}
.name strong,.name h2,.name p {display:block;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.name strong {font-size:14px}
.tile,img {width:46px;height:46px;border-radius:15px;flex:none;object-fit:cover}
.tile {display:grid;place-items:center;background:linear-gradient(135deg,#ff9e793d,#d93a6c38);color:#ffc19d;border:1px solid var(--stroke)}
.empty {display:grid;justify-items:center;gap:10px;padding:36px 10px;text-align:center}
.empty .tile {height:60px;width:60px;border-radius:20px}
.locked {gap:6px;font-size:12px}
.switch {width:44px;height:25px;padding:3px;justify-content:flex-start;background:#2c111b}
.switch i {width:17px;height:17px;background:#fff2e6;border-radius:50%;transition:transform .2s}
.switch.on {background:var(--grad-accent)}
.switch.on i {transform:translateX(19px)}
.catalog {display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,290px),1fr));gap:14px}
.card {display:flex;flex-direction:column;gap:15px;min-width:0}
.card .row {padding:0}
.desc {display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden;overflow-wrap:anywhere}
.card .heading {margin-top:auto}
.card button,.empty button {color:#ffd2b8;background:#ff95851a}
.pages {justify-content:center}
.veil {position:fixed;inset:0;display:grid;place-items:center;background:#17070cd9;z-index:60;padding:24px;backdrop-filter:blur(8px)}
.dialog {width:min(480px,95%);max-height:80vh;overflow:auto;background:linear-gradient(150deg,#592332,#2f111d);display:grid;gap:14px}
.dialog h2 {font-size:22px}
.dialog .bar {justify-content:flex-end}
.warn {color:#ffb095}
.card{position:relative;cursor:pointer}
.card:hover,.card:focus-within{border-color:var(--accent-2)}
.card .open-mod{position:static;background:none!important;border:none;padding:0;height:auto;display:block;text-align:left;width:100%;font:inherit;color:inherit;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}

.card .install{position:relative;z-index:1}
.details{display:grid;min-width:0;gap:18px;overflow-wrap:anywhere}
.translate{margin-left:auto;color:var(--accent-2)}
.translate[aria-pressed=true]{background:#ff958521}
.summary{flex:1 1 270px;min-width:0}
.summary .bar,.details .aura-markdown{margin-top:16px}
.logo{width:84px;height:84px;border-radius:20px}
.tag{background:#ffffff12;border-radius:20px;padding:5px 10px}
.columns{display:grid;grid-template-columns:minmax(0,1fr) 215px;align-items:start;gap:18px}
aside p{margin:18px 0 4px}
.screen{display:block;width:100%;height:clamp(230px,40vh,500px);object-fit:contain;background:#16091090;border-radius:16px;margin:12px 0}
.thumbs{display:flex;gap:8px;overflow:auto;padding:5px 2px;margin-top:8px}
.thumbs button{padding:0;flex:none;width:86px;height:50px;overflow:hidden;border:2px solid transparent}
.thumbs button[aria-pressed=true]{border-color:var(--accent-2)}
.thumbs img{width:100%;height:100%;object-fit:cover}
@media(max-width:980px){.columns{grid-template-columns:minmax(0,1fr)}}
.release {padding:14px 0;border-bottom:1px solid #ffffff20}
.pack input[type=checkbox]{width:auto;min-width:0;height:auto;accent-color:var(--accent)}
.pack .zoom{width:100%;height:100%;justify-content:center;background:#100812ed}
.zoom img{max-width:95vw;max-height:93vh}
.screen{cursor:zoom-in}
.pack .star{padding:0 6px;font-size:21px;color:var(--accent-2);align-self:flex-start}
</style>
