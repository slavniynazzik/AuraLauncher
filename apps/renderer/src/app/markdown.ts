import MarkdownIt from 'markdown-it';

// Keep articles self-contained. No raw HTML, external images or navigation in WebView.
const parser = new MarkdownIt({ html: false, breaks: true, linkify: false })
  .disable(['image', 'autolink']);
parser.renderer.rules.link_open = () => '<span class="reference">';
parser.renderer.rules.link_close = () => '</span>';
export function renderMarkdown(source: string): string {
  return parser.render(source);
}
