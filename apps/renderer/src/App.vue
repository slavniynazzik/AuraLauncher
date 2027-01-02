<script setup lang="ts">
import LaunchDiagnosis from './components/LaunchDiagnosis.vue'
import {offer,respond} from './app/library'
import { onMounted } from 'vue';
import AuraIcon from './components/AuraIcon.vue';
import NewsDialog from './components/NewsDialog.vue';
import Sidebar from './components/Sidebar.vue';
import TopBar from './components/TopBar.vue';
import AdminPage from './pages/AdminPage.vue';
import PackPage from './pages/PackPage.vue';
import DownloadsPage from './pages/DownloadsPage.vue';
import MapPage from './pages/MapPage.vue';
import HomePage from './pages/HomePage.vue';
import NewsPage from './pages/NewsPage.vue';
import ProfilePage from './pages/ProfilePage.vue';
import SettingsPage from './pages/SettingsPage.vue';
import { initApp, state } from './app/store';

onMounted(() => {
  void initApp();
});

function onToastInput(value: boolean): void {
  if (!value) state.toast = null;
}
</script>

<template>
  <v-app class="aura-vapp">
    <div class="app">
      <div class="bg" aria-hidden="true">
        <span class="orb orb-1" />
        <span class="orb orb-2" />
        <span class="orb orb-3" />
        <span class="grain" />
      </div>

      <Sidebar />
      <LaunchDiagnosis/>

      <div class="workspace">
        <TopBar />
        <main class="page-scroll">
          <div v-if="!state.ready" class="boot">
            <template v-if="state.bootError">
              <span class="boot-ico error"><AuraIcon name="alert" :size="26" /></span>
              <strong>Не удалось запустить интерфейс</strong>
              <p>{{ state.bootError }}</p>
            </template>
            <template v-else>
              <span class="spinner" />
              <strong>Загружаем AuraLauncher…</strong>
            </template>
          </div>

          <template v-else>
            <HomePage v-if="state.page === 'home'" />
            <MapPage v-else-if="state.page === 'map'" />
            <NewsPage v-else-if="state.page === 'news'" />
            <PackPage v-else-if="state.page === 'pack'" />
            <DownloadsPage v-else-if="state.page === 'downloads'" />
            <ProfilePage v-else-if="state.page === 'profile'" />
            <AdminPage v-else-if="state.page === 'admin'" />
            <SettingsPage v-else />
          </template>
        </main>
      </div>

      <NewsDialog />

      <v-dialog :value="offer.length>0" persistent max-width="540">
        <section style="padding:28px;background:#381925;color:white;border-radius:20px;max-height:80vh;overflow:auto">
          <h2>Рекомендации сервера</h2><p>Добавить файлы перед запуском?</p>
          <p v-for="f in offer" :key="f.path"><strong>{{ f.path }}</strong> {{ f.note }}</p>
          <button @click="respond(false)">Пропустить</button>
          <button style="float:right;color:var(--accent-2)" @click="respond(true)">Добавить все</button>
        </section>
      </v-dialog>
      <v-snackbar :value="Boolean(state.toast)" :timeout="-1" bottom right transition="v-slide-y-reverse-transition" @input="onToastInput">
        <div v-if="state.toast" class="toast" :class="state.toast.tone">
          <AuraIcon :name="state.toast.tone === 'error' ? 'alert' : 'check'" :size="16" />
          <span>{{ state.toast.text }}</span>
        </div>
      </v-snackbar>
    </div>
  </v-app>
</template>

<style scoped>
.app {
  position: relative;
  display: flex;
  height: 100vh;
  overflow: hidden;
  background:
    radial-gradient(900px 520px at 86% -12%, rgba(240, 100, 92, 0.24), transparent 62%),
    radial-gradient(760px 520px at -8% 108%, rgba(142, 123, 245, 0.16), transparent 64%),
    radial-gradient(600px 420px at 48% 118%, rgba(242, 193, 78, 0.08), transparent 65%),
    linear-gradient(158deg, #3a1420 0%, #2a0e17 52%, #210a12 100%);
}
.bg {
  position: absolute;
  inset: 0;
  z-index: 0;
  pointer-events: none;
  overflow: hidden;
}
.orb {
  position: absolute;
  border-radius: 50%;
  filter: blur(80px);
  opacity: 0.5;
}
.orb-1 {
  width: 360px;
  height: 360px;
  right: 6%;
  top: -140px;
  background: #e6507a;
  opacity: 0.3;
}
.orb-2 {
  width: 320px;
  height: 320px;
  left: 18%;
  bottom: -190px;
  background: #8e7bf5;
  opacity: 0.22;
}
.orb-3 {
  width: 260px;
  height: 260px;
  right: 24%;
  bottom: -160px;
  background: #f2a14e;
  opacity: 0.14;
}
.grain {
  position: absolute;
  inset: 0;
  opacity: 0.07;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='160' height='160'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.85' numOctaves='2' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)'/%3E%3C/svg%3E");
  mix-blend-mode: overlay;
}
.workspace {
  position: relative;
  z-index: 1;
  flex: 1;
  min-width: 0;
  height: 100vh;
  display: flex;
  flex-direction: column;
}
.page-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 2px 24px 20px 10px;
  scrollbar-gutter: stable;
}
.boot {
  height: 100%;
  min-height: 420px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  text-align: center;
  padding: 40px;
}
.boot strong {
  font-size: 15px;
  font-weight: 800;
}
.boot p {
  max-width: 420px;
  font-size: 12.5px;
  line-height: 1.55;
  color: var(--muted);
}
.boot-ico {
  width: 62px;
  height: 62px;
  display: grid;
  place-items: center;
  border-radius: 20px;
  background: var(--grad-cream);
  color: #6a2233;
}
.boot-ico.error {
  background: linear-gradient(135deg, #ffd9d2, #ffb3aa);
  color: #8c2434;
}
.spinner {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  border: 3px solid rgba(255, 233, 226, 0.14);
  border-top-color: var(--accent);
  animation: spin 0.8s linear infinite;
}
.toast {
  display: flex;
  align-items: center;
  gap: 8px;
}
.toast.ok .aura-icon {
  color: var(--mint);
}
.toast.error .aura-icon {
  color: #ff9d96;
}
</style>
