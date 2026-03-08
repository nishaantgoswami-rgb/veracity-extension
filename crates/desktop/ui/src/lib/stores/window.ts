import { onMount } from 'svelte';

/**
 * Window state store for managing window dimensions and resize events.
 * Provides reactive stores for window width/height and handles cleanup automatically.
 */

// Get initial dimensions (safely handle SSR)
function getInitialDimensions() {
  if (typeof window === 'undefined') {
    return { width: 1200, height: 800 };
  }
  return {
    width: window.innerWidth,
    height: window.innerHeight,
  };
}

// Create writable stores with initial values
let width = $state(getInitialDimensions().width);
let height = $state(getInitialDimensions().height);

// Track if listeners are active
let isListening = $state(false);

// Resize handler function
function handleResize() {
  if (typeof window !== 'undefined') {
    width = window.innerWidth;
    height = window.innerHeight;
  }
}

/**
 * Start listening to window resize events.
 * Call this in onMount or when the store is first used.
 */
export function startWindowResizeListener() {
  if (typeof window === 'undefined' || isListening) return;

  window.addEventListener('resize', handleResize);
  isListening = true;
}

/**
 * Stop listening to window resize events.
 * Call this in onDestroy or when cleaning up.
 */
export function stopWindowResizeListener() {
  if (typeof window === 'undefined' || !isListening) return;

  window.removeEventListener('resize', handleResize);
  isListening = false;
}

/**
 * Reactive store for window width.
 * Automatically updates when window is resized.
 */
export function windowWidth() {
  // Ensure listener is started when store is used
  if (typeof window !== 'undefined' && !isListening) {
    startWindowResizeListener();
  }
  return width;
}

/**
 * Reactive store for window height.
 * Automatically updates when window is resized.
 */
export function windowHeight() {
  // Ensure listener is started when store is used
  if (typeof window !== 'undefined' && !isListening) {
    startWindowResizeListener();
  }
  return height;
}

/**
 * Convenience function to get both dimensions at once.
 * Returns an object with width and height properties.
 */
export function windowDimensions() {
  // Ensure listener is started when store is used
  if (typeof window !== 'undefined' && !isListening) {
    startWindowResizeListener();
  }
  return { width, height };
}

/**
 * Check if the window width is below a given breakpoint.
 * Useful for responsive layouts.
 */
export function windowIsBelow(breakpoint: number): boolean {
  return width < breakpoint;
}

/**
 * Check if the window width is above a given breakpoint.
 * Useful for responsive layouts.
 */
export function windowIsAbove(breakpoint: number): boolean {
  return width >= breakpoint;
}

// Auto-start listener on module load (for client-side only)
if (typeof window !== 'undefined') {
  startWindowResizeListener();
}
