import {it,expect} from 'vitest'
import {diagnose} from '../src/app/diagnosis'
it.each([
 ['OutOfMemoryError: Java heap space','memory'],
 ['GLFW error 65542: WGL','gpu'],
 ['UnsupportedClassVersionError','java'],
 ['zip END header not found','files'],
 ['java.net.ConnectException: Connection refused','network'],
 ['Incompatible mods found!\nMod A conflicts with B','conflict'],
 ['Mod X requires version 1.21 of minecraft','version'],
 ['exit status 1','unknown']
])('diagnoses %s',(line,kind)=>expect(diagnose(line).category).toBe(kind))
it('offers a known dependency and identifies the requesting mod',()=>{
 const issue=diagnose("Incompatible mods found!\n - Mod 'Example' (example) 2 requires any version of mod 'Fabric API' (fabric-api), which is missing!")
 expect(issue).toMatchObject({category:'missing',project:'P7dR8mSH',modId:'example'})
 expect(diagnose("Mod 'Test' (x) requires mod 'Unknown' (other), which is missing!").project).toBe('')
})
it.each([
 "Mod 'Example' (example) 2 requires version 0.1 or later of fabric-api, which is missing!",
 "Мод 'Example' (example) требует мод 'Fabric API' (fabric-api), который отсутствует!"
])('understands alternative Fabric dependency messages: %s',line=>{
 expect(diagnose(line+'\nMissing required dependencies')).toMatchObject({category:'missing',project:'P7dR8mSH',modId:'example'})
})
it('ignores chat content when determining the suggested installation',()=>{
 expect(diagnose("[CHAT] Mod 'Bad' (x) requires fabric-api, which is missing!")).toMatchObject({category:'unknown',project:''})
})
