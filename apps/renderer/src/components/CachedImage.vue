<script setup lang="ts">
import {ref,watch} from 'vue'
import {mod} from '../app/library'
const props=defineProps<{src:string}>()
const image=ref('')
watch(()=>props.src,async url=>{
 image.value=''
 const data=await mod('image',{url}).catch(()=>url)
 if(props.src===url)image.value=data
},{immediate:true})
</script>
<template><img v-if="image" :src="image" v-on="$listeners"/></template>
