import Vue from 'vue';
import '@fontsource/manrope/400.css';
import '@fontsource/manrope/500.css';
import '@fontsource/manrope/600.css';
import '@fontsource/manrope/700.css';
import '@fontsource/manrope/800.css';
import 'vuetify/dist/vuetify.min.css';
import './styles/main.css';
import App from './App.vue';
import { installAuraBridge } from './app/bridge';
import vuetify from './plugins/vuetify';

Vue.config.productionTip = false;
Vue.config.devtools = import.meta.env.DEV;

installAuraBridge();

new Vue({
  vuetify,
  render: (h) => h(App),
}).$mount('#app');
