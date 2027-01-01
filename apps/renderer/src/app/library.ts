import {ref} from 'vue'
import {invoke} from '@tauri-apps/api/core'
export const mod=(action:string,data:Record<string,unknown>={}):Promise<any>=>invoke('modrinth',{payload:{action,...data}})
export const account=(input:Record<string,unknown>={})=>mod('library',{input})
export const browse=ref(false)
export const offer=ref<any[]>([])
let answer:((ok:boolean)=>void)|undefined
export function respond(value:boolean){answer?.(value)}
let asking=false
export async function recommendations(){
 if(asking)return false
 asking=true
 try{return await promptFiles()}finally{asking=false}
}
async function promptFiles(){
  if(answer)return false
  const prefs=await account().catch(()=>null)
  const c=prefs?.catalog
  if(!c||prefs.seen===c.version)return true
  const files=c.files.filter((f:any)=>f.type==='recommended')
  if(!files.length)return true
  offer.value=files
  const ok=await new Promise<boolean>(resolve=>{answer=resolve})
  offer.value=[];answer=undefined
  if(ok)await invoke('pack_action',{payload:{action:'choose',paths:files.map((f:any)=>f.path)}})
  await account({seen:c.version}).catch(()=>null)
  return true
}

function matches(version:string,range:unknown):boolean{
  if(Array.isArray(range))return range.some(r=>matches(version,r))
  if(!version||typeof range!=='string')return true
  return range.split('||').some(r=>r.trim().split(/\s+/).every(term=>{
    const m=/^(>=|<=|>|<|=|~|\^)?(\d+(?:\.\d+)*)(\.x|\.\*)?$/.exec(term)
    if(!m||!/^\d+(\.\d+)*$/.test(version))return true
    const a=version.split('.').map(Number),b=m[2].split('.').map(Number)
    const diff=Array.from({length:m[3]?b.length:Math.max(a.length,b.length)},(_,i)=>(a[i]||0)-(b[i]||0)).find(Boolean)||0
    switch(m[1]){
      case '>':return diff>0
      case '<':return diff<0
      case '>=':return diff>=0
      case '<=':return diff<=0
      case '^':return diff>=0&&a[0]===b[0]
      case '~':return diff>=0&&a[0]===b[0]&&(b.length===1||a[1]===b[1])
      default:return diff===0
    }
  }))
}
export function diagnostics(files:any[],audit:Record<string,any>,game:string){
 const warnings=new Set<string>(),ids=new Map<string,string>([['minecraft',game],['java','25'],['fabricloader','']])
 const active=files.filter(f=>f.enabled&&f.path.startsWith('mods/'))
 const projects=new Set(active.map(f=>audit[f.path]?.project))
 for(const f of active){
   const m=f.meta
   if(!m?.id){warnings.add(f.path+' · нет метаданных Fabric');continue}
   if(ids.has(m.id))warnings.add('Дубликат · '+m.id)
   ids.set(m.id,m.version)
   for(const alias of m.provides||[])ids.set(alias,m.version)
 }
 for(const f of active){
   const m=f.meta,v=audit[f.path]
   if(m?.environment==='server'||v?.compatible===false)warnings.add(f.path+' · несовместим с клиентом Fabric '+game)
   for(const [id,r] of Object.entries(m?.depends||{})){
     if(!ids.has(id))warnings.add(f.path+' · не найден '+id)
     else if(!matches(ids.get(id)!,r))warnings.add(f.path+' · нужен '+id+' '+r)
   }
   for(const [id,r] of Object.entries({...m?.conflicts,...m?.breaks})){
     if(ids.has(id)&&matches(ids.get(id)!,r))warnings.add(f.path+' · конфликт с '+id)
   }
   for(const d of v?.dependencies||[]){
     if(!d.project_id)continue
     if(d.dependency_type==='incompatible'&&projects.has(d.project_id))warnings.add(f.path+' · конфликт с '+d.project_id)
     if(d.dependency_type==='required'&&!projects.has(d.project_id))warnings.add(f.path+' · проверьте зависимость '+d.project_id)
   }
 }
 return [...warnings]
}
