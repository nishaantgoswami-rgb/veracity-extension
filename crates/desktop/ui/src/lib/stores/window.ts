import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { writable } from 'svelte/store';

// Store for maximized state
export const isMaximized = writable(false);

// Window control functions
export const windowStore = {
  async minimize(): Promise<void> {
    try {
      if (!isTauri()) return;
      await getCurrentWindow().minimize();
    } catch (e) {
      console.warn('minimize not available:', e);
    }
  },

  async maximize(): Promise<void> {
    try {
      if (!isTauri()) return;
      await getCurrentWindow().toggleMaximize();
    } catch (e) {
      console.warn('maximize not available:', e);
    }
  },

  async close(): Promise<void> {
    try {
      if (!isTauri()) return;
      await getCurrentWindow().close();
    } catch (e) {
      console.warn('close not available:', e);
    }
  },

  async init(): Promise<() => void> {
    try {
      if (!isTauri()) return () => {};
      const appWindow = getCurrentWindow();

      // Set initial maximize state
      isMaximized.set(await appWindow.isMaximized());

      // Listen for resize events to update maximize state
      const unlisten = await appWindow.onResized(async () => {
        isMaximized.set(await appWindow.isMaximized());
      });
      return unlisten;
    } catch (e) {
      console.warn('init not available:', e);
      return () => {};
    }
  }
};
