export const reasons = {
  missing: ['Не хватает зависимости', 'Установите требуемую библиотеку для вашей версии Minecraft или отключите мод, которому она нужна.'],
  version: ['Несовместимые версии', 'Проверьте версию Minecraft, загрузчик Fabric и требования модификации на вкладке «Версии».'],
  conflict: ['Конфликт модификаций', 'Проверьте дубликаты и конфликты в разделе «Моя сборка». Для проверки попробуйте запуск без личных модов.'],
  memory: ['Недостаточно памяти', 'Закройте лишние приложения. Если исчерпана память Java, увеличьте лимит в настройках. Если Java не удаётся зарезервировать память, уменьшите лимит.'],
  java: ['Неподходящая версия Java', 'Для Minecraft 26.3 нужна Java 25. Очистите указанный вручную путь к Java в настройках, чтобы лаунчер выбрал версию автоматически.'],
  files: ['Повреждены или отсутствуют файлы', 'Проверьте целостность клиента. Если проблема в личном моде, переустановите его отдельно.'],
  gpu: ['Ошибка графики или драйвера', 'Проверьте обновления драйвера видеокарты у производителя и попробуйте запуск без шейдеров и личных модов.'],
  network: ['Не удалось подключиться к серверу', 'Проверьте интернет и доступность сервера. Если соединение прерывается только на этом сервере, повторите попытку позже.'],
  unknown: ['Причину пока не удалось определить', 'Откройте лог запуска или проверьте файлы в центре восстановления.'],
} as const
export type Category=keyof typeof reasons
const patterns:[Category,RegExp][]=[
 ['memory',/outofmemoryerror|out of memory|java heap space|gc overhead limit|could not reserve enough space|insufficient memory|native memory allocation|cannot allocate memory|недостаточно (оперативной )?памяти/i],
 ['java',/unsupportedclassversionerror|unsupported class file major|more recent version of the java runtime|requires.*(?:of |'|\b)java(?:\b|')|java.*(?:несовместим|не найдена|требуется версия)|нужна java/i],
 ['gpu',/glfw error 6554[23]|does not support opengl|failed to create (?:a )?(?:window|opengl context)|pixel format not accelerated|nvoglv64\.dll|atio6axx\.dll|ig[79]icd64\.dll/i],
 ['missing',/which is missing|котор(?:ый|ая|ое) отсутствует|но (?:он|она|оно) отсутствует|missing (?:mandatory |required )?dependenc|requires .*not (?:installed|present)|отсутствует зависимость|requires .*fabric[ -]api.*missing/i],
 ['conflict',/incompatible with|несовместим с|конфликтует с|conflicts? with|duplicate (?:mods?|mod id)|duplicate versions for mod|конфликт мод/i],
 ['version',/wrong version is present|only the wrong version|but only .* is present|установлена другая версия|incompatible mods|requires .*minecraft|requires .*(?:fabric loader|fabricloader)|incompatible mod set|несовместим.*верси/i],
 ['files',/invalid or corrupt jar|corrupt jar|invalid sha1|sha-?1 mismatch|zipexception|zip end header|checksum mismatch|hash mismatch|контрольн.*сумм|поврежд[её]н|не совпадает (?:хеш|размер)|invalid loc header/i],
 ['network',/connectexception|unknownhostexception|sockettimeoutexception|connection (?:refused|reset|timed out|lost)|failed to connect|network is unreachable|нет соединения с сервером|сервер.*недоступен|не удалось подключиться|истекло время ожидания/i]
]
const projects:Record<string,string>={'fabric-api':'P7dR8mSH',fabric:'P7dR8mSH','fabric-language-kotlin':'Ha28R6CL','cloth-config':'9s6osm5g',modmenu:'mOgUt4GM'}
export function diagnose(log:string){
 const lines=log.slice(-300000).split(/\r?\n/).reverse()
 // Prefer specific loader details over the generic heading and later summaries.
 const source=lines.filter(l=>!/\[chat\]/i.test(l))
 const [category,line]=patterns.map(([key,re])=>{
   const hits=source.filter(l=>re.test(l))
   return [key,hits.find(l=>/(?:\bmod|мод)\s+['"]/i.test(l))||hits[0]] as const
 }).find(pair=>pair[1])||['unknown','']
 const match=(line||'').match(/(?:\bmod|мод)\s+['"]([^'"]{1,100})['"] \(([a-z0-9_-]+)\)/i)
 const requirement=(line||'').split(/\brequires\b|требует/i)[1]||''
 const bare=requirement.match(/(?:\bof\s+|^\s*|(?:мод|мода)\s+)['"]?([a-z0-9_-]+)['"]?\s*[,!]/i)?.[1]
 const dep=(requirement.match(/\(([a-z0-9_-]+)\)/i)?.[1]||bare||(/\bfabric[ -]api\b/i.test(requirement)?'fabric-api':'')).toLowerCase()
 const project=category==='missing'&&Object.prototype.hasOwnProperty.call(projects,dep)?projects[dep]:''
 const title=reasons[category][0]
 const message=category==='missing'&&dep?(match?.[1]||'Модификация')+' требует '+(dep==='fabric-api'||dep==='fabric'?'Fabric API':dep)+'.':reasons[category][1]
 return {category,title,message,project,modId:match?.[2]||'',dep}
}
