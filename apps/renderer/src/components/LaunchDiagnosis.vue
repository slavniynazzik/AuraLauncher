<script setup lang="ts">
import {ref,watch,nextTick} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {state,setPage,cleanError,showToast,isBusy} from '../app/store'
import {mod} from '../app/library'
import {diagnose} from '../app/diagnosis'
import AuraIcon from './AuraIcon.vue'
const open=ref(false),issue=ref(diagnose('')),busy=ref(false),reason=ref(''),offender=ref(''),plan=ref<any[]>([])
let seq=0
const disconnected=ref(false)
let notified=false
watch(()=>state.logs[state.logs.length-1],line=>{
 if(!line||/\[chat\]/i.test(line.line)||notified||state.launch.status!=='running')return
 if(!/failed to connect to (?:the )?server|couldn.t connect to server|connection (?:lost|timed out)|не удалось подключиться к серверу/i.test(line.line))return
 notified=true;disconnected.value=true;issue.value=diagnose('failed to connect');open.value=true
})
function go(page:'downloads'|'settings'|'pack'){
 open.value=false
 setPage(page)
 if(page==='settings')void nextTick(()=>{const section=document.getElementById('recovery') as HTMLDetailsElement|null;if(section){section.open=true;section.scrollIntoView({block:'start'})}})
}
watch(()=>state.launch.status,async status=>{
 disconnected.value=false;notified=false
 const ticket=++seq
 open.value=false;offender.value='';plan.value=[];reason.value=''
 if(status!=='error')return
 const logs=await invoke<{line:string}[]>('launch_logs').catch(()=>state.logs)
 if(seq!==ticket)return
 const info=diagnose(logs.map(l=>l.line).join('\n')+'\n'+(state.launch.error||''))
 issue.value=info
 if(info.category==='unknown'&&!/кодом|exception|error|failed/i.test(state.launch.error||''))return
 open.value=true
 if(info.modId&&['missing','version','conflict'].includes(info.category)){
   try{
    const pack=await invoke<any>('pack_action',{payload:{action:'list'}})
    const candidates=pack.files.filter((f:any)=>f.enabled&&f.meta?.id===info.modId&&!pack.server.some((s:any)=>s.path.toLowerCase()===f.path.toLowerCase()))
    if(seq===ticket&&candidates.length===1)offender.value=candidates[0].path
   }catch{ /* manual management remains available */ }
 }
})
async function fix(action:string){
 if(busy.value||isBusy())return
 busy.value=true;reason.value=''
 try{
  if(action==='install'&&!plan.value.length){
    plan.value=await mod('plan',{project:issue.value.project,kind:'mod'})
    return
  }
  const input=action==='install'?{project:issue.value.project,kind:'mod',plan:plan.value}:action==='toggle'?{path:offender.value,enabled:true,expectedId:issue.value.modId}:{}
  await invoke('pack_action',{payload:{action,...input}})
  open.value=false
  if(action!=='safe')showToast('Сборка изменена. Повторите запуск Minecraft.')
 }catch(e){reason.value=cleanError(e)}finally{busy.value=false}
}
</script>
<template>
 <v-dialog v-model="open" :persistent="busy" max-width="570">
  <section class="diagnosis" role="alertdialog" aria-labelledby="diagnosis-title">
   <header><span><AuraIcon name="alert" :size="24"/></span><h2 id="diagnosis-title">{{ disconnected?'Нет подключения к серверу':state.launch.message==='Не удалось обновить сборку'?'Не удалось завершить восстановление':'Minecraft не удалось запустить' }}</h2>
   <button aria-label="Закрыть" :disabled="busy" @click="open=false">×</button></header>
   <h3>Возможная причина · {{ issue.title }}</h3>
   <p>{{ issue.message }}</p>
   <p v-if="offender">Личный мод · {{ offender }}</p>
   <div v-if="plan.length"><strong>Установка из Modrinth</strong><p v-for="file in plan" :key="file.path">{{ file.path }} · {{ file.label }}</p></div>
   <p v-if="reason" class="warning-text">{{ reason }}</p>
   <footer>
    <button v-if="issue.project" class="primary" :disabled="busy" @click="fix('install')">{{ plan.length?'Подтвердить установку':'Установить зависимость' }}</button>
    <button v-if="offender" :disabled="busy" @click="fix('toggle')">Отключить мод</button>
    <button v-if="issue.category==='conflict'||issue.category==='version'||(issue.category==='missing'&&!issue.project)" :disabled="busy" @click="go('pack')">Моя сборка</button>
    <button :disabled="busy" @click="go('settings')">Центр восстановления</button>
    <button :disabled="busy" @click="go('downloads')">Подробнее →</button>
   </footer>
  </section>
 </v-dialog>
</template>
<style scoped>
.diagnosis{background:linear-gradient(145deg,#582331,#29121f);color:#fff3ec;border:1px solid #ffffff24;border-radius:22px;padding:26px;overflow-wrap:anywhere}
header,footer{display:flex;align-items:center;gap:12px}header span{display:grid;place-items:center;flex:none;width:46px;height:46px;background:#ff958527;color:#ffad98;border-radius:16px}
h2{font-size:20px;line-height:1.28}h3{font-size:15px;margin-top:22px;color:#ffbfaa}
p{font-size:14px;line-height:1.65;margin:10px 0;color:#ead5d6}
button{color:inherit;font-weight:700;font-size:13px;border-radius:14px;background:#ffffff10;padding:11px 14px;cursor:pointer}
header button{margin-left:auto;font-size:20px;background:none}button:hover{background:#ffffff24}button:disabled{opacity:.55}
footer{flex-wrap:wrap;margin-top:20px;gap:8px}.primary{background:var(--grad-accent)}.warning-text{color:#ffb69e}
</style>