import { isTauri } from "@tauri-apps/api/core";

class WindowStore {
  isMaximized = $state(false);

  async minimize(): Promise<void> {
    if (!isTauri()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().minimize();
  }

  async maximize(): Promise<void> {
    if (!isTauri()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().toggleMaximize();
  }

  async close(): Promise<void> {
    if (!isTauri()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  }

  async init(): Promise<() => void> {
    if (!isTauri()) return () => {};
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const appWindow = getCurrentWindow();
    // Set initial maximize state
    this.isMaximized = await appWindow.isMaximized();
    // Listen for resize events to update maximize state
    const unlisten = await appWindow.onResized(async () => {
      this.isMaximized = await appWindow.isMaximized();
    });
    return unlisten;
  }
}

export const windowStore = new WindowStore();
