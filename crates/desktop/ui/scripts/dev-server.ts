#!/usr/bin/env bun
/**
 * Dev server wrapper that ensures Vite is ready before Tauri connects.
 * 
 * This prevents the "Connection refused" race condition by:
 * 1. Starting Vite
 * 2. Polling until the server responds
 * 3. Keeping the process alive
 */

import { spawn } from 'child_process';

const PORT = 1420;
const HOST = '127.0.0.1';
const MAX_RETRIES = 50;
const RETRY_DELAY_MS = 100;

async function waitForServer(): Promise<boolean> {
  for (let i = 0; i < MAX_RETRIES; i++) {
    try {
      const response = await fetch(`http://${HOST}:${PORT}/`, {
        signal: AbortSignal.timeout(500),
      });
      if (response.ok || response.status === 404) {
        // Server is responding (404 is fine, means Vite is up)
        return true;
      }
    } catch {
      // Connection refused or timeout, keep trying
    }
    await new Promise(resolve => setTimeout(resolve, RETRY_DELAY_MS));
  }
  return false;
}

async function main() {
  console.log('Starting Vite dev server...');
  
  // Start Vite
  const vite = spawn('bun', ['run', 'vite'], {
    stdio: 'inherit',
    env: { ...process.env },
  });

  vite.on('error', (err) => {
    console.error('Failed to start Vite:', err);
    process.exit(1);
  });

  vite.on('exit', (code) => {
    process.exit(code ?? 0);
  });

  // Wait for server to be ready
  console.log(`Waiting for server at http://${HOST}:${PORT}...`);
  const ready = await waitForServer();
  
  if (ready) {
    console.log('✓ Vite dev server is ready!');
  } else {
    console.error('✗ Timed out waiting for Vite server');
    vite.kill();
    process.exit(1);
  }

  // Keep process alive (Vite is still running)
  process.on('SIGINT', () => {
    vite.kill('SIGINT');
  });
  process.on('SIGTERM', () => {
    vite.kill('SIGTERM');
  });
}

main();
