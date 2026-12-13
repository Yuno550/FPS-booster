// Plain words first: History and "What will this change?" show a value a
// person can read, and keep the raw registry value, GUID or path behind a
// Technical details toggle.

const GUID = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/i;

/** Drops a trailing technical id: "Balanced (381b…df2e)" -> "Balanced",
 *  "On (1)" -> "On". Anything else comes back as it was. */
export function plainValue(v: string): string {
  const m = v.match(/^(.+?)\s*\((?:\{?[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\}?|-?\d+|0x[0-9a-f]+)\)$/i);
  return m ? m[1] : v;
}

/** A raw value nobody should have to read: "AppCaptureEnabled: 0",
 *  "MouseSpeed: \"1\"", a bare GUID, a registry path or "Name=1;". */
export function looksTechnical(v: string): boolean {
  const plain = plainValue(v);
  return GUID.test(plain)
    || /^HK(LM|CU|EY_)/i.test(plain)
    || /^[A-Za-z][\w.]*: \S/.test(plain)
    || /^"?[^\s"]+=[^\s"]*;?"?$/.test(plain);
}
