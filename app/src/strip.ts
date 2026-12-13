// The game strip page (public/strip.html): one line with CPU, GPU and RAM
// use, read once a second. It only asks `live_stats`, the same reading Home
// uses. It never touches a game: no hooks, no drivers, no downloads.
import { stripText } from './stripText.js';
import type { LiveReading } from './types.js';

const EVERY_MS = 1000;

interface Tauri {
  core: { invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> };
}

const tauri = (window as unknown as { __TAURI__?: Tauri }).__TAURI__;
const line = document.getElementById('strip');

let busy = false;
async function tick(): Promise<void> {
  if (!tauri || !line || busy) return;
  busy = true;
  try {
    line.textContent = stripText(await tauri.core.invoke<LiveReading>('live_stats'));
  } catch {
    line.textContent = stripText(null);
  } finally {
    busy = false;
  }
}

if (line) line.textContent = stripText(null);
void tick();
window.setInterval(() => void tick(), EVERY_MS);
