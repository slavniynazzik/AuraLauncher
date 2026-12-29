<script setup lang="ts">
import { computed } from 'vue';
import MarkdownText from './MarkdownText.vue';
import AuraIcon from './AuraIcon.vue';
import { formatDateRu } from '../app/format';
import { closeNews, state } from '../app/store';

const item = computed(() => state.news.find((n) => n.id === state.activeNewsId) ?? null);

const open = computed({
  get: () => Boolean(state.activeNewsId && item.value),
  set: (value: boolean) => {
    if (!value) closeNews();
  },
});

// Vuetify only redirects focus that enters the dialog; Tab from the last
// control still lands on <body> before the next focusin. Cycle explicitly.
function onDialogKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Tab') return;
  const dialog = document.querySelector<HTMLElement>('.v-dialog__content--active .v-dialog');
  if (!dialog) return;
  const focusables = Array.from(
    dialog.querySelectorAll<HTMLElement>(
      'button:not([disabled]), a[href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ),
  ).filter((el) => el.getClientRects().length > 0);
  if (!focusables.length) return;
  const first = focusables[0]!;
  const last = focusables[focusables.length - 1]!;
  const active = document.activeElement;
  if (event.shiftKey) {
    if (active === first || active === dialog || !dialog.contains(active)) {
      event.preventDefault();
      last.focus();
    }
  } else if (active === last || active === dialog || !dialog.contains(active)) {
    event.preventDefault();
    first.focus();
  }
}
</script>

<template>
  <v-dialog v-model="open" max-width="680" overlay-opacity="0.74" content-class="aura-dialog" @keydown="onDialogKeydown">
    <article v-if="item" class="dialog">
      <header class="dialog-head" :style="{ background: `linear-gradient(135deg, ${item.accent[0]}, ${item.accent[1]})` }">
        <div class="watermark">
          <AuraIcon :name="item.icon" :size="220" :stroke="0.7" />
        </div>
        <button class="close" type="button" aria-label="Закрыть" @click="closeNews">
          <AuraIcon name="close" :size="17" />
        </button>
        <div class="head-meta">
          <span class="tag">{{ item.tag }}</span>
          <span class="date">{{ formatDateRu(item.date) }}</span>
        </div>
        <h2>{{ item.title }}</h2>
      </header>

      <div class="dialog-body">
        <p class="lead">{{ item.excerpt }}</p>
        <MarkdownText :source="item.body" />
        <div class="dialog-foot">
          <span class="foot-note">AuraCraft · новости сервера</span>
          <button class="done-btn" type="button" @click="closeNews">Понятно</button>
        </div>
      </div>
    </article>
  </v-dialog>
</template>

<style scoped>
.dialog {
  overflow: hidden;
  max-height: 86vh;
  display: flex;
  flex-direction: column;
}
.dialog-head {
  position: relative;
  flex: none;
  padding: 24px 28px 22px;
  overflow: hidden;
  isolation: isolate;
}
.dialog-head::after {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  background: linear-gradient(180deg, rgba(26, 8, 16, 0.05) 10%, rgba(34, 10, 20, 0.62) 100%);
}
.watermark {
  position: absolute;
  right: -30px;
  top: -26px;
  z-index: -1;
  color: #fff;
  opacity: 0.16;
  transform: rotate(-14deg);
}
.close {
  position: absolute;
  top: 16px;
  right: 16px;
  width: 36px;
  height: 36px;
  display: grid;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, 0.22);
  border-radius: 50%;
  background: rgba(26, 8, 16, 0.32);
  color: #fff;
  cursor: pointer;
  backdrop-filter: blur(8px);
  transition: background 0.2s ease;
}
.close:hover {
  background: rgba(26, 8, 16, 0.55);
}
.head-meta {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 12px;
  padding-right: 44px;
}
.tag {
  display: inline-flex;
  align-items: center;
  height: 26px;
  padding: 0 11px;
  border-radius: 999px;
  background: rgba(26, 8, 16, 0.36);
  border: 1px solid rgba(255, 255, 255, 0.24);
  font-size: 10.5px;
  font-weight: 800;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: #fff7f1;
}
.date {
  font-size: 11.5px;
  font-weight: 600;
  color: rgba(255, 244, 237, 0.8);
}
.dialog-head h2 {
  padding-right: 30px;
  font-size: 28px;
  line-height: 1.12;
  font-weight: 800;
  letter-spacing: -0.03em;
  color: #fffaf5;
  text-shadow: 0 4px 18px rgba(24, 6, 14, 0.35);
}
.dialog-body {
  padding: 22px 28px 24px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.lead {
  font-size: 14.5px;
  line-height: 1.55;
  font-weight: 700;
  color: #fff2ea;
}
.text {
  font-size: 13.5px;
  line-height: 1.7;
  font-weight: 500;
  color: var(--muted);
  user-select: text;
}
.dialog-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-top: 6px;
  padding-top: 16px;
  border-top: 1px solid var(--stroke);
}
.foot-note {
  font-size: 11px;
  font-weight: 600;
  color: var(--faint);
}
.done-btn {
  height: 40px;
  padding: 0 18px;
  border: 0;
  border-radius: 999px;
  background: var(--grad-accent);
  color: #fff;
  font-size: 12.5px;
  font-weight: 800;
  cursor: pointer;
  box-shadow: 0 12px 22px -10px rgba(240, 85, 92, 0.8);
  transition: transform 0.2s var(--ease), filter 0.2s ease;
}
.done-btn:hover:not(:disabled) {
  transform: translateY(-1px);
  filter: brightness(1.06);
}
</style>
