<script setup lang="ts">
import { renderMarkdown } from '../app/markdown';
defineProps<{source: string;translations?:Map<string,string>}>();
</script>
<template><div class="aura-markdown" v-html="renderMarkdown(source, translations)" /></template>
<style>
.aura-markdown {font-size:14px;line-height:1.75;overflow-wrap:anywhere;user-select:text;overflow:auto}
.aura-markdown > * {margin:0 0 .85em}
.aura-markdown h1,.aura-markdown h2,.aura-markdown h3 {line-height:1.3;margin-top:1em;font-weight:800}
.aura-markdown :first-child {margin-top:0}
.aura-markdown blockquote {border-left:3px solid #ff997e;padding:4px 14px;background:#ffffff09}
.aura-markdown ul,.aura-markdown ol {padding-left:24px}
.aura-markdown code,.aura-markdown pre {background:#140e1766;border-radius:6px;padding:3px 6px}
.aura-markdown pre {padding:12px;overflow:auto}
.aura-markdown th,.aura-markdown td {padding:5px 10px;border:1px solid #ffffff30}
.aura-markdown .reference {color:#ffb591}
</style>
