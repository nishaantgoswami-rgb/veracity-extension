import { writable } from 'svelte/store';

// Store for maximized state
export const isMaximized = writable(false);

// Window control functions
export const windowStore = {
  async minimize(): Promise<void> {
    try {
      const { isTauri } = await import("@tauri-apps/api/core");
      if (!isTauri()) return;
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().minimize();
    } catch (e) {
      console.warn('minimize not available:', e);
    }
  },

  async maximize(): Promise<void> {
    try {
      const { isTauri } = await import("@tauri-apps/api/core");
      if (!isTauri()) return;
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().toggleMaximize();
    } catch (e) {
      console.warn('maximize not available:', e);
    }
  },

  async close(): Promise<void> {
    try {
      const { isTauri } = await import("@tauri-apps/api/core");
      if (!isTauri()) return;
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().close();
    } catch (e) {
      console.warn('close not available:', e);
    }
  },

  async init(): Promise<() => void> {
    try {
      const { isTauri } = await import("@tauri-apps/api/core");
      if (!isTauri()) return () => {};
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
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
