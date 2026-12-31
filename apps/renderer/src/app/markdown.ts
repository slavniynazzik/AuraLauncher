import MarkdownIt from 'markdown-it';

// Keep articles self-contained. No raw HTML, external images or navigation in WebView.
const parser = new MarkdownIt({ html: false, breaks: true, linkify: false })
  .disable(['image', 'autolink']);
parser.renderer.rules.link_open = () => '<span class="reference">';
parser.renderer.rules.link_close = () => '</span>';
export function markdownTexts(source: string): string[] {
  return parser.parse(source, {}).flatMap(block =>
    (block.children || []).filter(t => t.type === 'text').map(t => t.content));
}

export function translatedText(s: string, translations?: Map<string,string>): string {
  if (!translations) return s;
  return s.replace(/\S(?:[^\n]*\S)?/g, part => translations.get(part) ?? part);
}

export function renderMarkdown(source: string, translations?: Map<string,string>): string {
  if (!translations) return parser.render(source);
  const tokens = parser.parse(source, {});
  for (const block of tokens) {
    for (const t of block.children || []) {
      if (t.type === 'text') t.content = translatedText(t.content, translations);
    }
  }
  return parser.renderer.render(tokens, parser.options, {});
}
