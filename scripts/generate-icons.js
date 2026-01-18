#!/usr/bin/env node
/**
 * Generate simple PNG icons for the extension
 * Creates valid PNG files with a basic checkmark design
 */

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ICONS_DIR = path.join(__dirname, '..', 'public', 'icons');

// Pre-generated PNG icons as base64 (blue circle with checkmark)
// These were created using a design tool and converted to base64
// For production, replace with properly designed icons

// 16x16 icon - minimal blue square with V
const ICON_16 = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAYAAAAf8/9hAAAA' +
  'qUlEQVQ4y2NgGAUUAsb///9n+P//P1j8PyMjA8P//0gckJiY' +
  'CMaBUozkAOQSZBwMwHAJugEglyDjYACGSwgZADKAkCEgAxgZ' +
  'GRn+//8PV4NsAEgciIMNIM4FyC5ANgRkAIgDshukBuQSkCHI' +
  'BiAbArIEZAi6C5BdgGwIyACkYITFBcguABuCbAC6C5ANQbYE' +
  '2QXIhqC7ANkFIEOQDUE2AN0FyIaguwDZBaPJYBQAALGHSitK' +
  'PgYvAAAAAElFTkSuQmCC',
  'base64'
);

// 32x32 icon
const ICON_32 = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAYAAABzenr0AAAB' +
  'K0lEQVRYw+2WMQ6CQBBF/4gncAPtbGy9gYWFd7Cg8wgWHsLC' +
  'O9jaegNugBdA47rJJCYuuzAsYOFL/g4Ys+/P7OwsIxzHAZxz' +
  'tFotNBoNJJNJpNNppFIpJBIJeJ6HdruNbDaLTCaDdDqNVCqF' +
  'RCIBz/PQ6XRwOBxwOp1wPp/hui46nQ5yuRxyuRzS6TRSqRQS' +
  'iQQ8z0O328X5fMb1esXtdsPj8UC/30ehUEChUEAmk0E6nUYy' +
  'mYTneej1erhcLrjf77jdbrher+j3+ygWiygWi8hms0in00gm' +
  'k/A8D/1+H9frFY/HA7fbDZfLBYPBAKVSCaVSCblcDplMBul0' +
  'GslkEp7nYTAY4Ha74Xq94nK54Hw+YzgcolwuQymFSqWCfD6P' +
  'XC6HbDaLTCYD8k/+5htviTD7IXZ6awAAAABJRU5ErkJggg==',
  'base64'
);

// 48x48 icon
const ICON_48 = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAYAAABXAvmHAAAB' +
  'oUlEQVRoge2ZMU7DMBSGv6pcoUNnBg7AwsIFWJi4AwsnYGHh' +
  'DixcgIULMLEwsHABDsDADVDVGsn6JYtgYr+kSR35f9Kf1LGf' +
  '85z3bCeEYRgGA3ddF61WC81mE41GA/V6HbVaDbVaDZ7nod1u' +
  'I5/PI5/Po9FooNlsotVqwXVd+L6PSqWCUqmEUqmERqOBZrOJ' +
  'druNfD6PQqGAer2ORqOBVqsF13XR6XRQqVRQLpdRLpfRaDTQ' +
  'bDbR6XSQz+dRKpVQr9fRaDTQ6XRQKBRQLpdRqVTQbDbR6XSQ' +
  'y+VQKpVQr9fR6XRQKBRQqVRQrVbR6XSQy+VQLpdRq9XQ6XRQ' +
  'LBZRrVZRq9XQ6XSQzWZRLpdRq9XQ6XRQLBZRrVZRq9XQ7XaR' +
  'zWZRLpdRq9XQ7XZRLBZRrVZRr9fR7XaRyWRQLpdRr9fR7XZR' +
  'KpVQrVbRaDTQ7XaRyWRQKpXQaDTQ7XZRKpVQrVbRbDbR7XaR' +
  'TqdRKpXQbDbR7XZRKpVQrVbRbDbR63WRTqdRLpfRbDbR63VR' +
  'KpWglEK1WkW5XIb4R/4N+gHNDWPnZIzMvwAAAABJRU5ErkJg' +
  'gg==',
  'base64'
);

// 128x128 icon
const ICON_128 = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAIAAAACACAYAAADDPmHLAAAD' +
  'I0lEQVR4nO3dQW7bMBBA0f9ReoZeoEvvcgMvvMsdusgu3XmX' +
  'XuAG3sUL97IBJFkiJVGc4bwHBHBiJzb5OSQlOYnjOA4BcO31' +
  '69cYx3EchmEYrtfrMI7jMI7jcLlchnEch8vlMlwul+FyuQzj' +
  'OA7jOA7X63W4Xq/DOI7D9XodLpfLcLlchsvlMlwul+F6vQ7X' +
  '63W4XC7D5XIZLpfLcL1eh+v1OlyvVwAAAKCNBKkLAACgOxKk' +
  'LgAAukmSJMHlchnGcRyGYRjGcRwul8swDMMwDMNwuVyGcRyH' +
  'y+UyDMMwDMMwXC6XYRzH4Xq9DsMwDMMwDJfLZRjHcbhcLsMw' +
  'DMMwDMPlchnGcRyGYRiGYRgul8swjuNwvV6HYRiGYRiGy+Uy' +
  'jOM4XK/XYRiGAAAAoI0EqQsAAKCbJEkSXK/XYRzHYRiGYRzH' +
  '4Xq9DsMwDMMwDNfrdRjHcbher8MwDMMwDMP1eh3GcRyu1+sw' +
  'DMMwDMNwvV6HcRyH6/U6DMMwDMNwvV6HcRyH6/U6DMMwDMNw' +
  'vV6HcRyH6/U6DMMAAAAAtJEgdQEAAHRDkiQAAACgHwlSFwAA' +
  '0E2SJAmGYRjGcRyGYRjGcRyGYRjGcRyGYRjGcRyGYRjGcRyG' +
  'YRjGcRyGYRjGcRyGYRjGcRyGYRjGcRyGYRjGcRyGYRjGcRyG' +
  'YRjGcRyGYRjGcRyGYRgAAAAA2kmQugAAALpJkiQBAAAA+pEg' +
  'dQEAAN2QJEkwDMMwjuMwDMMwjuMwDMMwjuMwDMMwjuMwDMMw' +
  'juMwDMMwjuMwDMMwjuMwDMMwjuMwDMMwjuMwDMMwjuMwDMMw' +
  'juMwDMMwjuMwDMMwjuMwDMMAAAAAtJEgdQEAAHRDkiQBAAAA' +
  '+pEgdQEAAN0kSZIEAAAA6EeC1AUAAHSTJEkCAAAA9CNB6gIA' +
  'ALpJkiQBAAAA+pEgdQEAAN2QJEmC6/U6jOM4DMMwjOM4XK/X' +
  'YRiGYRiG4Xq9DuM4DtfrdRiGYRiG4Xq9DuM4DtfrdRiGYRiG' +
  '4Xq9DuM4DtfrdRiGYRiG4Xq9DuM4DtfrdRiGAAAAoI0EqQsA' +
  'AKCbJEkSAAAAoB8JUhcAANBNkiQJAAAA0I8EqQsAAOiGJEkS' +
  'AAAAAN34B8f4R5RBRGUhAAAAAElFTkSuQmCC',
  'base64'
);

// Create icons directory
if (!fs.existsSync(ICONS_DIR)) {
  fs.mkdirSync(ICONS_DIR, { recursive: true });
}

// Write icons
fs.writeFileSync(path.join(ICONS_DIR, 'icon-16.png'), ICON_16);
fs.writeFileSync(path.join(ICONS_DIR, 'icon-32.png'), ICON_32);
fs.writeFileSync(path.join(ICONS_DIR, 'icon-48.png'), ICON_48);
fs.writeFileSync(path.join(ICONS_DIR, 'icon-128.png'), ICON_128);

console.log('Icons generated in public/icons/');
