/**
 * Notification state management.
 * Handles displaying, dismissing, and queuing notifications.
 */

import { writable, get } from 'svelte/store';

// ============================================================================
// Types
// ============================================================================

export type NotificationType = 'error' | 'warning' | 'info' | 'success';

export interface NotificationAction {
  label: string;
  handler: () => void;
}

export interface Notification {
  id: string;
  type: NotificationType;
  message: string;
  action?: NotificationAction;
  autoDismiss?: boolean;
}

// ============================================================================
// Store
// ============================================================================

function createNotificationsStore() {
  const { subscribe, set, update } = writable<Notification[]>([]);

  /**
   * Show a new notification.
   * @param type - The notification type (error, warning, info, success)
   * @param message - The notification message
   * @param options - Optional configuration (action, autoDismiss)
   * @returns The notification id
   */
  function show(
    type: NotificationType,
    message: string,
    options?: { action?: NotificationAction; autoDismiss?: boolean }
  ): string {
    const id = crypto.randomUUID();
    const notification: Notification = {
      id,
      type,
      message,
      action: options?.action,
      autoDismiss: options?.autoDismiss ?? (type !== 'error'),
    };

    update(notifications => [...notifications, notification]);

    // Auto-dismiss non-error notifications after 5 seconds
    if (notification.autoDismiss) {
      setTimeout(() => dismiss(id), 5000);
    }

    return id;
  }

  /**
   * Dismiss a notification by id.
   * @param id - The notification id to dismiss
   */
  function dismiss(id: string): void {
    update(notifications => notifications.filter(n => n.id !== id));
  }

  /**
   * Dismiss all notifications.
   */
  function dismissAll(): void {
    set([]);
  }

  /**
   * Get the current notifications.
   */
  function getAll(): Notification[] {
    return get({ subscribe });
  }

  return {
    subscribe,
    show,
    dismiss,
    dismissAll,
    getAll,
  };
}

export const notifications = createNotificationsStore();

// ============================================================================
// Convenience Functions
// ============================================================================

/**
 * Show an error notification.
 */
export function showError(message: string, options?: { action?: NotificationAction; autoDismiss?: boolean }): string {
  return notifications.show('error', message, options);
}

/**
 * Show a warning notification.
 */
export function showWarning(message: string, options?: { action?: NotificationAction; autoDismiss?: boolean }): string {
  return notifications.show('warning', message, options);
}

/**
 * Show an info notification.
 */
export function showInfo(message: string, options?: { action?: NotificationAction; autoDismiss?: boolean }): string {
  return notifications.show('info', message, options);
}

/**
 * Show a success notification.
 */
export function showSuccess(message: string, options?: { action?: NotificationAction; autoDismiss?: boolean }): string {
  return notifications.show('success', message, options);
}

/**
 * Dismiss a notification by id.
 */
export function dismissNotification(id: string): void {
  notifications.dismiss(id);
}

/**
 * Dismiss all notifications.
 */
export function dismissAllNotifications(): void {
  notifications.dismissAll();
}
