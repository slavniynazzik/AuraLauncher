<script setup lang="ts">
import {ref,computed} from 'vue'
import {mod,account,browse} from '../app/library'
import {cleanError,setPage,showToast,loadAdminClientFiles} from '../app/store'
const props=defineProps<{items?:any[]}>()
const cat=ref<any>(null),history=ref<any[]>([]),target=ref<any>(null)
const type=ref('optional'),note=ref(''),busy=ref(false),error=ref('')
const pending=ref<any>(null),changes=ref<string[]>([]),versions=ref<any[]>([]),choice=ref('')
const types:Record<string,string>={required:'Обязательный',recommended:'Рекомендуемый',optional:'Дополнительный'}
const files=computed(()=>cat.value?.files.filter((f:any)=>!f.path.startsWith('config/'))||[])
const call=(data:any)=>account({...data,admin:true})
const kind=()=>target.value.path.startsWith('mods/')?'mod':target.value.path.startsWith('shaderpacks/')?'shader':'resourcepack'
async function run(fn:()=>Promise<void>){
 if(busy.value)return
 busy.value=true;error.value=''
 try{await fn()}catch(e){error.value=cleanError(e)}finally{busy.value=false}
}
function refresh(action:any={op:'catalog'}){
 return run(async()=>{
  const result=await call(action)
  cat.value=result.catalog;history.value=result.history.sort((a:any,b:any)=>b.date-a.date)
  pending.value=target.value=null
  if(action.op!=='catalog'){showToast('Манифест сохранён');if(!props.items)void loadAdminClientFiles()}
 })
}
function select(f:any){
 target.value=f;type.value=f.type;note.value=f.note||'';versions.value=[];choice.value=''
 if(f.project)void run(async()=>{versions.value=await mod('versions',{project:f.project,kind:kind()})})
}
function preview(revision=''){
 return run(async()=>{
  const current=cat.value.files
  let next:any[]=[],action:any={base:cat.value.version,type:type.value,note:note.value}
  if(revision){
    action={...action,op:'restore',revision}
    next=(await call({op:'preview',revision})).files
  }else if(props.items||choice.value){
    const items=props.items||await mod('plan',{kind:kind(),project:target.value.project,version:choice.value})
    action={...action,op:'publish',items}
    next=current.filter((f:any)=>!items.some((i:any)=>i.project===f.project))
    for(const [index,i] of items.entries()){
      const old=current.find((f:any)=>f.project===i.project)
      if(next.some(f=>f.path.toLowerCase()===i.path.toLowerCase()))throw Error('Имя уже занято: '+i.path)
      next.push({...i,type:index&&old?.type==='required'?'required':type.value,note:note.value})
    }
  }else{
    action={...action,op:'type',path:target.value.path}
    next=current.map((f:any)=>f===target.value?{...f,type:type.value,note:note.value}:f)
  }
  const lines=(a:any[],b:any[],prefix:string)=>a.filter(f=>!b.some(g=>g.path===f.path&&g.sha1===f.sha1&&g.type===f.type&&(g.note||'')===(f.note||'')&&g.project===f.project&&(g.versionId||g.version)===(f.versionId||f.version))).map(f=>prefix+f.path+' · '+types[f.type]+' '+(f.label||'')+' '+(f.note||''))
  changes.value=[...lines(current,next,'− '),...lines(next,current,'+ ')]
  pending.value=action
 })
}
function library(){browse.value=true;setPage('pack')}
</script>
<template>
 <details class="manager" @toggle="!cat && $event.target.open && refresh()">
  <summary>{{ items?'Добавить в манифест сервера':'Манифест сервера · Modrinth' }}</summary>
  <div class="actions"><button :disabled="busy" @click="refresh()">Обновить список</button>
    <button v-if="!items" @click="library">Открыть Modrinth →</button></div>
  <p v-if="error" role="alert">{{ error }}</p><p v-if="busy">Проверяем файлы…</p>
  <fieldset v-if="cat" :disabled="busy">
    <strong>Сборка {{ cat.version }}</strong>
    <template v-if="pending">
      <p>Предпросмотр изменений для всех игроков</p>
      <p v-for="line in changes" :key="line">{{ line }}</p>
      <button :disabled="!changes.length" @click="refresh(pending)">{{ changes.length?'Подтвердить публикацию':'Изменений нет' }}</button>
      <button @click="pending=null">Отмена</button>
    </template>
    <template v-else-if="items||target">
      <p>{{ items?items[0].path:target.path }}</p>
      <select v-if="versions.length" v-model="choice"><option value="">Оставить текущую версию</option><option v-for="v in versions" :key="v.id" :value="v.id">{{ v.version_number }} · {{ v.version_type }}</option></select>
      <select v-model="type"><option v-for="(label,id) in types" :key="id" :value="id">{{ label }}</option></select>
      <input v-model="note" maxlength="500" placeholder="Описание рекомендации"/>
      <button @click="preview()">Предпросмотр</button><button v-if="target" @click="target=null">Назад</button>
    </template>
    <template v-else>
      <p>Личные файлы остаются у игрока. Для смены типа или версии выберите файл.</p>
      <button v-for="f in files" :key="f.path" @click="select(f)">{{ f.path }} · {{ types[f.type] }} {{ f.label }}</button>
      <details><summary>История · восстановить сборку</summary>
      <button v-for="h in history" :key="h.version" :disabled="cat.version===h.version" @click="preview(h.version)">{{ new Date(h.date).toLocaleString('ru-RU') }} · {{ h.version }}</button></details>
    </template>
  </fieldset>
 </details>
</template>
<style scoped>
.manager{padding:16px;margin:12px 0;background:#ffffff08;border:1px solid #ffffff20;border-radius:18px;overflow-wrap:anywhere}
summary{cursor:pointer;color:var(--accent-2);font-weight:700}
fieldset{border:0;display:grid;gap:8px;min-width:0}
button,select,input{padding:10px 12px;border-radius:12px;color:var(--text);background:#ffffff10;text-align:left;margin:4px;max-width:100%}
button:hover{background:#ff657548}button:disabled{opacity:.5}option{background:#331922}
.actions{margin:10px 0}p[role]{color:#ff9797}
</style>
