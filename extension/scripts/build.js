#!/usr/bin/env node
/**
 * Veracity Extension Build Script
 * Copies source files to dist/ for Chrome loading
 */

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const SRC = path.join(ROOT, 'src');
const DIST = path.join(ROOT, 'dist');

/**
 * Ensure directory exists
 */
function ensureDir(dir) {
  if (!fs.existsSync(dir)) {
    fs.mkdirSync(dir, { recursive: true });
  }
}

/**
 * Copy file or directory
 */
function copy(src, dest) {
  const stat = fs.statSync(src);
  
  if (stat.isDirectory()) {
    ensureDir(dest);
    for (const file of fs.readdirSync(src)) {
      copy(path.join(src, file), path.join(dest, file));
    }
  } else {
    fs.copyFileSync(src, dest);
  }
}

/**
 * Build extension
 */
function build() {
  console.log('Building Veracity extension...\n');

  // Clean dist
  if (fs.existsSync(DIST)) {
    fs.rmSync(DIST, { recursive: true });
  }
  ensureDir(DIST);

  // Copy manifest
  console.log('  Copying manifest.json');
  fs.copyFileSync(
    path.join(ROOT, 'manifest.json'),
    path.join(DIST, 'manifest.json')
  );

  // Copy content scripts
  console.log('  Copying content scripts');
  ensureDir(path.join(DIST, 'content'));
  copy(
    path.join(SRC, 'content', 'content.js'),
    path.join(DIST, 'content', 'content.js')
  );
  copy(
    path.join(SRC, 'content', 'content.css'),
    path.join(DIST, 'content', 'content.css')
  );

  // Copy popup
  console.log('  Copying popup files');
  ensureDir(path.join(DIST, 'popup'));
  copy(
    path.join(SRC, 'popup', 'index.html'),
    path.join(DIST, 'popup', 'index.html')
  );
  copy(
    path.join(SRC, 'popup', 'popup.css'),
    path.join(DIST, 'popup', 'popup.css')
  );
  copy(
    path.join(SRC, 'popup', 'popup.js'),
    path.join(DIST, 'popup', 'popup.js')
  );

  // Copy background
  console.log('  Copying background service worker');
  ensureDir(path.join(DIST, 'background'));
  copy(
    path.join(SRC, 'background', 'background.js'),
    path.join(DIST, 'background', 'background.js')
  );

  // Copy icons from public/icons
  console.log('  Copying icons');
  ensureDir(path.join(DIST, 'icons'));
  const publicIcons = path.join(ROOT, 'public', 'icons');
  if (fs.existsSync(publicIcons)) {
    copy(publicIcons, path.join(DIST, 'icons'));
  } else {
    console.log('    Warning: No icons in public/icons, using placeholders');
    generatePlaceholderIcons();
  }

  console.log('\nBuild complete! Load extension from: dist/\n');
}

/**
 * Generate placeholder icons if public/icons doesn't exist
 */
function generatePlaceholderIcons() {
  // Minimal valid PNG (1x1 blue pixel, will be stretched)
  const minimalPNG = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
    'base64'
  );
  
  const sizes = [16, 32, 48, 128];
  for (const size of sizes) {
    fs.writeFileSync(
      path.join(DIST, 'icons', `icon-${size}.png`),
      minimalPNG
    );
  }
}

/**
 * Watch mode
 */
function watch() {
  console.log('Watching for changes...\n');
  
  // Dynamic import for chokidar (optional dependency)
  import('chokidar').then(({ default: chokidar }) => {
    const watcher = chokidar.watch([SRC, path.join(ROOT, 'manifest.json')], {
      ignored: /node_modules/,
      persistent: true,
    });

    watcher.on('change', (filePath) => {
      console.log(`Changed: ${path.relative(ROOT, filePath)}`);
      build();
    });

    watcher.on('add', (filePath) => {
      console.log(`Added: ${path.relative(ROOT, filePath)}`);
      build();
    });
  }).catch(() => {
    console.log('Install chokidar for watch mode: npm install chokidar');
    console.log('Running single build instead...\n');
    build();
  });
}

// Main
const isWatch = process.argv.includes('--watch');

build();

if (isWatch) {
  watch();
}
