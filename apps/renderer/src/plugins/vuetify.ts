import Vue from 'vue';
// Modular ESM build of Vuetify. Only the components the UI actually uses are
// registered (there is no vuetify-loader in this Vite setup), and their SASS
// imports are stubbed out in vite.config.ts (vuetifyCssOnly) because main.ts
// loads the prebuilt vuetify.min.css.
import Vuetify from 'vuetify/lib';
import { VApp, VDialog, VSlider, VSnackbar, VSwitch, VTextField } from 'vuetify/lib/components';

Vue.use(Vuetify, {
  components: { VApp, VDialog, VSlider, VSnackbar, VSwitch, VTextField },
});

/**
 * Vuetify 2 is used with its prebuilt CSS and JS theme object, without compiling
 * its SASS sources. Brand colours and shapes live in CSS variables (styles/main.css).
 */
export default new Vuetify({
  theme: {
    dark: true,
    themes: {
      dark: {
        primary: '#F0645C',
        secondary: '#F59A63',
        accent: '#E6507A',
        info: '#8E7BF5',
        success: '#6FD6B0',
        warning: '#F2C14E',
        error: '#FF6B6B',
        background: '#2A0E16',
        surface: '#4A1D2A',
      },
    },
  },
});
