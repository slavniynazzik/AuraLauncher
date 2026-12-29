import { expect, test } from 'vitest';
import { renderMarkdown } from '../src/app/markdown';

test('article formatting', () => {
  const html = renderMarkdown('## Ивент\n\n- **Сезон**\n- *Старт*');
  expect(html).toContain('<h2>Ивент</h2>');
  expect(html).toContain('<strong>Сезон</strong>');
  expect(html).toContain('<em>Старт</em>');
});
test('article cannot run HTML or open network resources', () => {
  expect(renderMarkdown('<script>alert(1)</script>\n![a](https://example.org/a)\n[x](javascript:alert(1))'))
    .not.toMatch(/<script|<img|href=/);
});
