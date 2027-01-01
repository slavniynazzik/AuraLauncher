import {describe,it,expect} from 'vitest'
import {diagnostics} from '../src/app/library'

const entry=(id:string,fields:Record<string,unknown>={},enabled=true)=>({
 path:'mods/'+id+'.jar',enabled,meta:{id,version:'1.0',...fields}
})
describe('Fabric metadata',()=>{
 it('ignores disabled files and accepts aliases and matching game ranges',()=>{
  expect(diagnostics([entry('a',{depends:{minecraft:'>=26.2 <27',alias:'1.x'}}),entry('b',{provides:['alias']}),entry('a',{},false)],{},'26.3')).toEqual([])
 })
 it('warns about duplicates, missing dependencies and incompatible versions',()=>{
  const flags=diagnostics([entry('a',{depends:{minecraft:'<26',missing:'*'},breaks:{b:'>=1.0'}}),entry('a'),entry('b')],{},'26.3')
  expect(flags).toHaveLength(4)
 })
 it('uses Modrinth metadata for known conflicts',()=>{
  expect(diagnostics([entry('a'),entry('b')],{'mods/a.jar':{project:'A',dependencies:[{dependency_type:'incompatible',project_id:'B'}]},'mods/b.jar':{project:'B'}},'26.3')).toHaveLength(1)
 })
})
