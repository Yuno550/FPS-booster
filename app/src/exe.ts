// Game file names, in one small file with no imports, so both the store and
// the game profiles can use it without importing each other.

/** Same cleanup as the Rust side: "C:\Games\CS2.EXE" becomes "cs2.exe". */
export function normalizeExe(input: string): string | null {
  const name = (input.trim().replace(/^"+|"+$/g, '').split(/[\\/]/).pop() ?? '').trim().toLowerCase();
  // Letters (code points), not UTF-16 units, the same as the Rust side counts.
  const letters = [...name].length;
  if (!name.endsWith('.exe') || letters <= 4 || letters > 100) return null;
  return /^[\p{L}\p{N} ._\-+()[\]]+$/u.test(name) ? name : null;
}
