<script setup lang="ts">
import {computed,ref,watch} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {state,cleanError,isBusy,setPage} from '../app/store'
import {diagnose} from '../app/diagnosis'
import AuraIcon from './AuraIcon.vue'
const operations=[
 ['check','Проверить целостность','Игра, библиотеки, ресурсы и выбранные файлы сервера. Без исправлений.'],
 ['repair','Восстановить клиент','Заменить повреждённые файлы, обновить библиотеки без хеша и синхронизировать сборку.'],
 ['fabric','Переустановить Fabric','Заново скачать загрузчик и библиотеки Fabric для версии сервера.'],
 ['server','Восстановить сборку','Сверить обязательные и выбранные файлы с манифестом сервера.'],
 ['safe','Без личных модов','Запустить в новой отдельной папке только с обязательной сборкой. Миры и настройки останутся в основном профиле. Папка тестового запуска сохраняется.'],
 ['undo','Отменить последнее изменение','Вернуть состояние до последней операции с файлами или выбором сборки. Текущие заменяемые файлы будут сохранены.'],
 ['backup','Создать резервную копию','Сохранить личные моды, включая отключённые, в отдельной папке.'],
 ['report','Экспортировать отчёт','Сохранить JSON с категорией ошибки и параметрами среды. Без логов, имён игроков, путей и токенов.']
]
const pending=ref(''),waiting=ref(false),result=ref(''),problem=ref(false),active=ref(false)
const blocked=computed(()=>isBusy()||waiting.value)
const progress=computed(()=>state.launch.progress)
const percent=computed(()=>progress.value?.total?Math.min(100,Math.round(progress.value.current*100/progress.value.total)):0)
watch(()=>state.launch.status,(status)=>{
 if(active.value&&(status==='idle'||status==='error'||status==='running')){
   active.value=false;problem.value=status==='error'
   result.value=problem.value?'Операция не завершена. Откройте лог для подробностей.':state.launch.message
 }
})
async function run(action:string){
 if(blocked.value)return
 if(['undo','repair','server','fabric'].includes(action)&&pending.value!==action){pending.value=action;return}
 pending.value='';waiting.value=true;problem.value=false;result.value=''
 try{
  const category=diagnose(state.logs.map(l=>l.line).join('\n')+'\n'+(state.launch.error||'')).category
  active.value=!['backup','report'].includes(action)
  const data=await invoke<any>('pack_action',{payload:{action,confirmed:true,category}})
  if(!data.started)active.value=false
  if(data.location)result.value=(action==='backup'?'Скопировано модов: '+data.count+' · ':'Отчёт сохранён · ')+data.location
  else if(!data.started)result.value='Последнее изменение отменено'
 }catch(e){active.value=false;problem.value=true;result.value=cleanError(e)}finally{waiting.value=false}
}
</script>
<template>
 <details id="recovery" class="recovery">
  <summary><AuraIcon name="shield" :size="23"/><h2>Центр восстановления</h2><span>Открыть</span></summary>
  <button class="logs" @click="setPage('downloads')">Лог запуска →</button>
  <p>Личные миры, настройки и скриншоты сохраняются. Перед откатом можно сделать копию модов.</p>
  <div v-if="active||waiting" role="status" class="result">{{ waiting?'Подготовка…':state.launch.message }}<progress v-if="progress" max="100" :value="percent"/></div>
  <div v-else-if="result" class="result" role="status" :class="{problem}">{{ result }}</div>
  <div class="tools">
   <div v-for="op in operations" :key="op[0]" class="tool">
    <button :disabled="blocked" @click="run(op[0])"><AuraIcon :name="op[0]==='safe'?'play':op[0]==='backup'?'folder':op[0]==='report'?'download':'refresh'" :size="16"/>{{ pending===op[0]?'Подтвердить':op[1] }}</button>
    <p>{{ op[2] }}</p><button v-if="pending===op[0]" @click="pending=''">Отмена</button>
   </div>
  </div>
 </details>
</template>
<style scoped>
.recovery{background:var(--card);border:1px solid var(--stroke);border-radius:24px;padding:24px;margin:20px 0;color:var(--text);scroll-margin-top:16px}
summary,button{display:flex;align-items:center;gap:10px;color:var(--accent-2)}
summary h2{color:var(--text);font-size:20px}summary{cursor:pointer}summary span{margin-left:auto;font-size:13px}.recovery[open] summary span{font-size:0}.recovery[open] summary span:after{content:"Свернуть";font-size:13px}.logs{margin:14px 0}
button{font-weight:750;font-size:14px;text-align:left;cursor:pointer}button:disabled{opacity:.5;cursor:default}
.tools{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(240px,100%),1fr));gap:10px;margin-top:18px}
.tool,.result{background:#ffffff08;border-radius:16px;border:1px solid var(--stroke);padding:16px}
.tool:hover{background:#ffffff10}
p{font-size:13px;line-height:1.55;color:var(--muted);margin:7px 0 0}
.result{font-size:14px;color:var(--mint);overflow-wrap:anywhere;margin-top:14px}.problem{color:#ffb095}
progress{display:block;width:100%;margin-top:8px;accent-color:var(--accent)}
</style>