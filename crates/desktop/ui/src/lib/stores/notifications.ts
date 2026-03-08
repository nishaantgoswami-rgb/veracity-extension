import { writable, get } from 'svelte/store';

export type NotificationType = "error" | "warning" | "info" | "success";

export interface Notification {
  id: string;
  type: NotificationType;
  message: string;
  action?: { label: string; handler: () => void };
}

const pendingTimers = new Map<string, ReturnType<typeof setTimeout>>();

// Use Svelte store for reactivity
function createNotificationStore() {
  const { subscribe, update } = writable<Notification[]>([]);

  return {
    subscribe,
    show(
      type: NotificationType,
      message: string,
      action?: { label: string; handler: () => void }
    ): void {
      const id = crypto.randomUUID();
      const notification: Notification = { id, type, message, action };
      update(notifications => [...notifications, notification]);

      // Auto-dismiss non-errors after 5 seconds
      if (type !== "error") {
        const timer = setTimeout(() => {
          update(notifications => notifications.filter(n => n.id !== id));
          pendingTimers.delete(id);
        }, 5000);
        pendingTimers.set(id, timer);
      }
    },
    dismiss(id: string): void {
      const timer = pendingTimers.get(id);
      if (timer !== undefined) {
        clearTimeout(timer);
        pendingTimers.delete(id);
      }
      update(notifications => notifications.filter(n => n.id !== id));
    }
  };
}

export const notificationStore = createNotificationStore();

// Convenience exports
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

export const showError = (msg: string, action?: { label: string; handler: () => void }) =>
  showNotification("error", msg, action);
export const showSuccess = (msg: string) => showNotification("success", msg);
export const showWarning = (msg: string) => showNotification("warning", msg);
export const showInfo = (msg: string) => showNotification("info", msg);
