import './app.css';
import App from './App.svelte';
import { mount } from 'svelte';

// Mark body for platform-specific CSS
if (typeof window !== 'undefined' && '__TAURI__' in window) {
  document.body.classList.add('tauri');
}

// Restore persisted font settings
{
  const size = localStorage.getItem('veracity_font_size');
  if (size === 'small' || size === 'large') {
    document.documentElement.setAttribute('data-font-size', size);
  }
  const fontMap: Record<string, string> = {
    'system': "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
    'inter': "'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif",
    'source-sans': "'Source Sans 3', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif",
  };
  const ff = localStorage.getItem('veracity_font_family');
  if (ff && fontMap[ff]) {
    document.documentElement.style.setProperty('--font-sans', fontMap[ff]);
  }
}

const app = mount(App, {
  target: document.getElementById('app')!,
});

export default app;
