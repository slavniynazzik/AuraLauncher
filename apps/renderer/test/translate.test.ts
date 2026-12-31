import { expect,test,vi } from 'vitest';
import { markdownTexts,renderMarkdown } from '../src/app/markdown';
import { translateLines,requestRussian } from '../src/app/translate';

test('translate text without changing markup, code or destinations',async()=>{
  const md='## Features\n\n**Fast** [Guide](https://example.org) `config.yml`';
  const map=await translateLines(markdownTexts(md),async q=>{
    expect(q).toBe('Features\nFast\nGuide');
    return 'Возможности\nБыстро\n<img src=x>';
  },()=>true);
  const html=renderMarkdown(md,map);
  expect(html).toContain('<h2>Возможности</h2>');
  expect(html).toContain('<strong>Быстро</strong>');
  expect(html).toContain('<code>config.yml</code>');
  expect(html).toContain('&lt;img src=x&gt;');
  expect(renderMarkdown(md)).toContain('Features');
});
test('recover merged lines and deduplicate',async()=>{
  const map=await translateLines(['A','B','A'],async q=>'ru'+q.replace('\n',''),()=>true);
  expect([...map]).toEqual([['A','ruA'],['B','ruB']]);
});
test('split long Unicode text and stop when leaving the project',async()=>{
  let n=0;
  await translateLines(['漢'.repeat(3000),'another'],async q=>{
    expect(new TextEncoder().encode(q).length).toBeLessThan(2200);
    n++;return 'текст';
  },()=>n===0);
  expect(n).toBe(1);
});

test('translation request omits credentials and handles service limits',async()=>{
  const send=vi.fn().mockResolvedValueOnce(new Response(JSON.stringify([[['Привет'],[' мир']]])))
    .mockResolvedValueOnce(new Response(null,{status:429}));
  vi.stubGlobal('fetch',send);
  try {
    expect(await requestRussian('Hello world')).toBe('Привет мир');
    expect(send.mock.calls[0][1].credentials).toBe('omit');
    await expect(requestRussian('Hello')).rejects.toThrow('Лимит');
  } finally {vi.unstubAllGlobals();}
});
