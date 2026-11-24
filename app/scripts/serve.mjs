// A tiny web server so you can look at the UI in a normal browser without
// Tauri or Rust. It only serves files from dist/ and only on this computer
// (127.0.0.1), so nobody else on your network can reach it.
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize, resolve, sep } from 'node:path';

const root = resolve('dist');
const port = Number(process.env.PORT ?? 5173);
const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.map': 'application/json',
};

createServer(async (req, res) => {
  // Build the file path and make sure it stays inside dist/.
  // Without this check, a request like /../../secret.txt could read any file
  // on the PC. That bug is called "path traversal".
  let file;
  try {
    const urlPath = decodeURIComponent(new URL(req.url ?? '/', 'http://x').pathname);
    file = normalize(join(root, urlPath === '/' ? 'index.html' : urlPath));
  } catch {
    res.writeHead(400).end('Bad request'); // a broken %-code in the address
    return;
  }
  // root + sep, so a folder like "dist-old" next to dist/ doesn't count as inside.
  if (!file.startsWith(root + sep)) {
    res.writeHead(403).end('Forbidden');
    return;
  }
  try {
    const body = await readFile(file);
    res.writeHead(200, { 'Content-Type': types[extname(file)] ?? 'application/octet-stream' });
    res.end(body);
  } catch {
    res.writeHead(404).end('Not found');
  }
}).listen(port, '127.0.0.1', () => {
  console.log(`Preview running at http://127.0.0.1:${port}  (Ctrl+C to stop)`);
});
