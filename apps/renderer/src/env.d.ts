/// <reference types="vite/client" />
import type { AuraBridge } from '@aura/shared';

declare global {
  interface Window {
    aura: AuraBridge;
  }
}

export {};
