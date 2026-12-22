declare module '*.vue' {
  import type { DefineComponent } from 'vue';
  const component: DefineComponent<Record<string, unknown>, Record<string, unknown>, unknown>;
  export default component;
}

declare module 'vuetify/lib' {
  import Vuetify from 'vuetify';
  export default Vuetify;
}

declare module 'vuetify/lib/components' {
  import type { ComponentOptions } from 'vue';
  export const VApp: ComponentOptions<Vue>;
  export const VDialog: ComponentOptions<Vue>;
  export const VSlider: ComponentOptions<Vue>;
  export const VSnackbar: ComponentOptions<Vue>;
  export const VSwitch: ComponentOptions<Vue>;
  export const VTextField: ComponentOptions<Vue>;
}
