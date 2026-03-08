const FOCUSABLE_SELECTORS = [
  "a[href]",
  "button:not([disabled])",
  "textarea:not([disabled])",
  "input:not([disabled])",
  "select:not([disabled])",
  "[tabindex]:not([tabindex=\"-1\"])",
  "[contenteditable]:not([contenteditable=\"false\"])",
  "details > summary",
].join(", ");

function getFocusable(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTORS)).filter(
    (el) => {
      // Use offsetHeight > 0 instead of offsetParent — works correctly inside position:fixed
      if (el.offsetHeight === 0 && el.offsetWidth === 0) return false;
      // Skip elements inside hidden containers
      if (el.closest("[hidden]")) return false;
      return true;
    }
  );
}

/**
 * Traps keyboard focus inside the given container element.
 * Auto-focuses the first focusable element on call.
 * Returns a cleanup function to remove the event listener.
 */
export function trapFocus(container: HTMLElement): () => void {
  const focusable = getFocusable(container);

  // Auto-focus first focusable element
  if (focusable.length > 0) {
    // Use requestAnimationFrame to ensure the element is painted before focusing
    requestAnimationFrame(() => focusable[0].focus());
  }

  function handleKeydown(e: KeyboardEvent): void {
    if (e.key !== "Tab") return;

    const focusable = getFocusable(container); // Re-query in case DOM changed
    if (focusable.length === 0) {
      e.preventDefault();
      return;
    }

    const first = focusable[0];
    const last = focusable[focusable.length - 1];

    if (e.shiftKey) {
      // Shift+Tab: if on first element, wrap to last
      if (document.activeElement === first) {
        e.preventDefault();
        last.focus();
      }
    } else {
      // Tab: if on last element, wrap to first
      if (document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }

  container.addEventListener("keydown", handleKeydown);
  return () => container.removeEventListener("keydown", handleKeydown);
}
