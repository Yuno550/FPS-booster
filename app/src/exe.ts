// Game file names, in one small file with no imports, so both the store and
// the game profiles can use it without importing each other.

/** Same cleanup as the Rust side: "C:\Games\CS2.EXE" becomes "cs2.exe". */
export function normalizeExe(input: string): string | null {
  const name = (input.trim().replace(/^"+|"+$/g, '').split(/[\\/]/).pop() ?? '').trim().toLowerCase();
  if (!name.endsWith('.exe') || name.length <= 4 || name.length > 100) return null;
  return /^[\p{L}\p{N} ._\-+()[\]]+$/u.test(name) ? name : null;
}
