<script lang="ts">
// Keep the most recent decoded textures across page changes.
const textures = new Map<string, HTMLImageElement>();
</script>
<script setup lang="ts">
import { onMounted, ref } from 'vue';

const props = defineProps<{ skin?: string | null }>();
const ready = ref(false);
const src = ref('');
onMounted(() => {
  const id = props.skin;
  if (!id || !/^[a-f0-9]{32,64}$/.test(id)) return;
  const image = textures.get(id) || new Image();
  if (!image.src) {
    image.referrerPolicy = 'no-referrer';
    image.src = 'https://textures.minecraft.net/texture/' + id;
  }
  textures.delete(id);
  textures.set(id, image);
  if (textures.size > 128) textures.delete(textures.keys().next().value!);
  image.decode().then(() => {
    if (image.naturalWidth !== 64 || ![32,64].includes(image.naturalHeight)) return;
    src.value = image.src;
    ready.value = true;
  }).catch(() => textures.delete(id));
});
</script>

<template>
  <span class="head" aria-hidden="true">
    <template v-if="ready">
      <img :src="src" alt="" referrerpolicy="no-referrer" />
      <img class="hat" :src="src" alt="" referrerpolicy="no-referrer" />
    </template>
    <svg v-else viewBox="0 0 8 8" shape-rendering="crispEdges">
      <path fill="#cb8e6d" d="M0 0h8v8H0z"/>
      <path fill="#482c23" d="M0 0h8v3H7V2H1v1H0zM2 6h1v1h2V6h1v2H2z"/>
      <path fill="#fff" d="M1 4h2v1H1zM5 4h2v1H5z"/>
      <path fill="#434293" d="M2 4h1v1H2zM5 4h1v1H5z"/>
      <path fill="#994e40" d="M3 5h2v1H3z"/>
    </svg>
  </span>
</template>
<style scoped>
.head { position:relative; flex:none; width:36px; height:36px; overflow:hidden; border-radius:8px; box-shadow:0 3px 8px #17081055 }
img { position:absolute; width:800%; max-width:none; height:auto; left:-100%; top:-100%; image-rendering:pixelated }
img.hat { left:-500% }
</style>
