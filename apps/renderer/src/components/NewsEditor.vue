<script setup lang="ts">
import { reactive, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { NewsItem } from '@aura/shared';
import { state, showToast } from '../app/store';
import MarkdownText from './MarkdownText.vue';
const tags = ['Ивенты','Сезон','Обновления','Правила','Объявления'];
const draft = reactive({id:'', title:'', tag:tags[0], excerpt:'', body:''});
const preview = ref(false);
const busy = ref(false);
const error = ref('');
const deleting=ref('');
function change(item?:NewsItem) {
  Object.assign(draft,{id:item?.id || '', title:item?.title || '', tag:item?.tag || tags[0], excerpt:item?.excerpt || '', body:item?.body || ''});
  preview.value=false;
  error.value=deleting.value='';
}
async function remove(id:string) {
  if(busy.value) return;
  if(deleting.value!==id){deleting.value=id;return}
  busy.value=true;
  try {
    state.news=await invoke<NewsItem[]>('admin_publish_news',{payload:{action:'delete',id}});
    if(draft.id===id) change();
    deleting.value='';
    showToast('Публикация удалена');
  } catch(e) { error.value=String(e); } finally {busy.value=false}
}
async function publish() {
  if (busy.value) return;
  error.value = '';
  if (!draft.title.trim() || !draft.body.trim()) { error.value='Заполните заголовок и текст'; return; }
  busy.value=true;
  try {
    state.news=await invoke<NewsItem[]>('admin_publish_news',{payload:{...draft}});
    showToast(draft.id?'Изменения сохранены':'Новость опубликована');
    change();
  } catch(e) { error.value=String(e); } finally { busy.value=false; }
}
</script>
<template>
  <details class="editor">
    <summary>Новости сервера <span>Публикации · {{ state.news.length }}</span></summary>
    <div v-if="state.news.length" class="posts">
      <div v-for="item in state.news" :key="item.id" class="tools">
        <strong>{{ item.title }}</strong><small>{{ item.tag }}</small>
        <button type="button" :disabled="busy" @click="change(item)">Изменить</button>
        <button type="button" :disabled="busy" @click="remove(item.id)">{{ deleting===item.id?'Подтвердить удаление':'Удалить' }}</button>
        <button v-if="deleting===item.id" type="button" @click="deleting=''">Отмена</button>
      </div>
    </div>
    <form @submit.prevent="publish">
      <fieldset :disabled="busy">
        <div class="title-row">
          <label>Заголовок<input v-model="draft.title" maxlength="120" placeholder="Например, открытие нового сезона" /></label>
          <label>Категория<select v-model="draft.tag"><option v-for="tag in tags" :key="tag">{{ tag }}</option></select></label>
        </div>
        <label>Анонс для карточки<input v-model="draft.excerpt" maxlength="240" placeholder="По умолчанию — начало статьи" /></label>
        <div class="tools">
          <button type="button" :aria-pressed="!preview" @click="preview=false">Markdown</button>
          <button type="button" :aria-pressed="preview" @click="preview=true">Предпросмотр</button>
          <small>{{ draft.body.length }} / 16000</small>
        </div>
        <div v-if="preview" class="preview"><small>{{ draft.tag }}</small><h2>{{ draft.title }}</h2><p>{{ draft.excerpt }}</p><MarkdownText :source="draft.body" /></div>
        <textarea v-else v-model="draft.body" maxlength="16000" aria-label="Текст новости" placeholder="## Заголовок&#10;&#10;**Важное** и *курсив*&#10;- Первый пункт&#10;- Второй пункт" />
        <div class="tools"><button class="publish" type="submit">{{ busy ? 'Сохранение…' : draft.id ? 'Сохранить изменения' : 'Опубликовать' }}</button><button v-if="draft.id" type="button" @click="change()">Отмена</button><span v-if="error" role="alert">{{ error }}</span></div>
      </fieldset>
    </form>
  </details>
</template>
<style scoped>
.posts {max-height:210px;overflow:auto;margin-top:12px}
.posts .tools {border-bottom:1px solid #ffffff20;padding:6px;flex-wrap:wrap}
.posts strong {overflow-wrap:anywhere;flex:1}
.posts button {color:#ffd2af}
.editor {border:1px solid #ffffff24;background:#ffffff06;padding:18px 22px;border-radius:18px;margin:18px 0}
summary {cursor:pointer;font-weight:800;font-size:18px}
summary span {float:right;font-size:13px;color:#ffb699}
fieldset {border:0;display:grid;gap:14px;margin-top:20px;min-width:0}
.title-row {display:grid;grid-template-columns:2fr 1fr;gap:16px}
label,small {font-size:13px;font-weight:700}
input,select,textarea,.preview {width:100%;margin-top:6px;border:1px solid #ffffff25;border-radius:12px;background:#130e1866;color:inherit;padding:12px}
option {background:#311a28;color:white}
textarea,.preview {min-height:200px;resize:vertical;user-select:text}
textarea {font:14px/1.6 Consolas,monospace}
.tools {display:flex;align-items:center;gap:10px;font-size:13px}
.tools small {margin-left:auto}
button {border-radius:20px;padding:8px 15px;color:inherit;font-weight:700}
button[aria-pressed=true] {background:#ffffff1a}
.publish {background:#ffe5d4;color:#552439}
[role=alert] {color:#ffad98}
</style>
