// Copies everything in public/ (index.html, styles.css, the logo) into dist/.
// TypeScript already wrote the compiled JavaScript to dist/js, so after this
// step dist/ holds the whole app and Tauri can load it.
import { cpSync, mkdirSync } from 'node:fs';

mkdirSync('dist', { recursive: true });
cpSync('public', 'dist', { recursive: true });
console.log('Copied public/ into dist/');
