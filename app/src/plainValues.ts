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
    || registryNameValue(plain)
    || /^"?[^\s"]+=[^\s"]*;?"?$/.test(plain);
}

/** "AppCaptureEnabled: 0" or "MouseSpeed: \"1\"" is a registry value; a plain
 *  label such as "Discord: on" is not. A registry-style name has two or more
 *  capitals, an underscore or a dot; a raw value is a number, hex or quoted. */
function registryNameValue(v: string): boolean {
  const m = v.match(/^([A-Za-z][\w.]*): (\S.*)$/);
  if (!m) return false;
  const [, name, value] = m;
  return /[A-Z].*[A-Z]|[_.]/.test(name) || /^(-?\d+|0x[0-9a-f]+|".*")$/i.test(value.trim());
}
