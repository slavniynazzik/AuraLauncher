// Batch visible text only. Keep Markdown structure and code outside the translator.
export async function translateLines(texts:string[], request:(q:string)=>Promise<string>, active:()=>boolean) {
  const values = [...new Set(texts.flatMap(s=>s.split('\n')).map(s=>s.trim())
    .filter(s=>/\p{L}/u.test(s) && !/^https?:\/\//i.test(s)))];
  const result = new Map<string,string>();
  const encoder = new TextEncoder();
  const length = (s:string)=>encoder.encode(s).length;
  async function send(lines:string[]):Promise<void> {
    if (!active() || !lines.length) return;
    const response = (await request(lines.join('\n'))).trim().split(/\r?\n/);
    if (lines.length===1) result.set(lines[0],response.join(' '));
    else if (response.length===lines.length && response.every(s=>s.trim())) {
      lines.forEach((s,i)=>result.set(s,response[i].trim()));
    } else {
      const mid=Math.floor(lines.length/2);
      await send(lines.slice(0,mid));
      await send(lines.slice(mid));
    }
  }
  let batch:string[]=[], bytes=0;
  for (const value of values) {
    if (!active()) break;
    const size=length(value);
    if (bytes+size>2100) { await send(batch); batch=[]; bytes=0; }
    if (size>2100) {
      let remaining=value;
      const parts:string[]=[];
      while (remaining && active()) {
        const chunk=Array.from(remaining).slice(0,520).join('');
        const cut=chunk.length<remaining.length && chunk.lastIndexOf(' ')>250 ? chunk.lastIndexOf(' ') : chunk.length;
        parts.push(await request(remaining.slice(0,cut)));
        remaining=remaining.slice(cut).trimStart();
      }
      result.set(value,parts.join(' '));
    } else { batch.push(value); bytes+=size+1; }
  }
  await send(batch);
  return result;
}

export async function requestRussian(q:string):Promise<string> {
  const params=new URLSearchParams({client:'gtx',sl:'auto',tl:'ru',dt:'t',q});
  const timer=new AbortController();
  const timeout=setTimeout(()=>timer.abort(),20000);
  try {
    const response=await fetch('https://translate.googleapis.com/translate_a/single?'+params,{
      credentials:'omit',referrerPolicy:'no-referrer',redirect:'error',signal:timer.signal
    });
    if(response.status===429) throw new Error('Лимит переводов Google. Попробуйте позже.');
    if(!response.ok) throw new Error('Ошибка перевода HTTP '+response.status);
    const data=await response.json();
    const text=data[0].map((part:unknown[])=>typeof part?.[0]==='string'?part[0]:'').join('');
    if(!text.trim())throw new Error('Получен пустой перевод');
    return text;
  } catch(e) {
    if(e instanceof Error && /^(Лимит|Ошибка перевода|Получен)/.test(e.message))throw e;
    throw new Error('Google Переводчик недоступен. Попробуйте позже.');
  } finally {clearTimeout(timeout);}
}
