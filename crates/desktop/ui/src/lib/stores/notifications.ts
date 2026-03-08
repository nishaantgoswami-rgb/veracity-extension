// Svelte 5 runes store — must live in a .ts file, not .svelte
// $state in .ts files requires the svelte compiler — this is valid in SvelteKit/Vite+Svelte projects

export type NotificationType = "error" | "warning" | "info" | "success";

export interface Notification {
  id: string;
  type: NotificationType;
  message: string;
  action?: { label: string; handler: () => void };
}

// Module-level reactive state using Svelte 5 runes
// In a plain .ts file used by Svelte components, use a class pattern for $state:
class NotificationStore {
  notifications = $state<Notification[]>([]);

  show(
    type: NotificationType,
    message: string,
    action?: { label: string; handler: () => void }
  ): void {
    const id = crypto.randomUUID();
    const notification: Notification = { id, type, message, action };
    this.notifications = [...this.notifications, notification];
    // Auto-dismiss non-errors after 5 seconds
    if (type !== "error") {
      const timer = setTimeout(() => this.dismiss(id), 5000);
      // Store timer so dismiss can cancel it
      pendingTimers.set(id, timer);
    }
  }

  dismiss(id: string): void {
    const timer = pendingTimers.get(id);
    if (timer !== undefined) {
      clearTimeout(timer);
      pendingTimers.delete(id);
    }
    this.notifications = this.notifications.filter((n) => n.id !== id);
  }
}

const pendingTimers = new Map<string, ReturnType<typeof setTimeout>>();
export const notificationStore = new NotificationStore();

// Convenience exports matching the required interface
export function showNotification(
  type: NotificationType,
  message: string,
  action?: { label: string; handler: () => void }
): void {
  notificationStore.show(type, message, action);
}

export function dismissNotification(id: string): void {
  notificationStore.dismiss(id);
}

// Named convenience wrappers (keep for backward compat with components that already use them)
export const showError = (msg: string, action?: { label: string; handler: () => void }) =>
  showNotification("error", msg, action);
export const showSuccess = (msg: string) => showNotification("success", msg);
export const showWarning = (msg: string) => showNotification("warning", msg);
export const showInfo = (msg: string) => showNotification("info", msg);
