// Small helpers for building the page out of text.
//
// Security lesson: putting text into innerHTML is how "XSS" (cross-site
// scripting) bugs happen. If a game name or a scan result ever contained
// something like <img src=x onerror=...>, the browser would run it.
// The html`` helper below escapes every value by default, so only markup we
// wrote ourselves (wrapped in raw()) is treated as HTML.

/** Text that is already safe HTML. Only make these from markup we wrote. */
export class SafeHtml {
  constructor(readonly value: string) {}
  toString(): string {
    return this.value;
  }
}

export const raw = (markup: string): SafeHtml => new SafeHtml(markup);

/** Turns characters with special meaning in HTML into harmless codes. */
export function esc(value: unknown): string {
  return String(value)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

// null, undefined and false print nothing, so ${cond && html`...`} works.
// For ARIA states write ${String(on)}, because aria-checked="" is not "false".
function piece(value: unknown): string {
  if (value === null || value === undefined || value === false) return '';
  if (value instanceof SafeHtml) return value.value;
  if (Array.isArray(value)) return value.map(piece).join('');
  return esc(value);
}

/**
 * A "tagged template". Use it like html`<p>${name}</p>`.
 * Every ${value} is escaped unless it is SafeHtml (for example another html``).
 */
export function html(strings: TemplateStringsArray, ...values: unknown[]): SafeHtml {
  let out = strings[0];
  values.forEach((v, i) => {
    out += piece(v) + strings[i + 1];
  });
  return new SafeHtml(out);
}

/**
 * Our security policy (CSP) blocks style="..." in HTML, which stops injected
 * styles. So widths are written as data-w="42" and set here with JavaScript,
 * which the policy allows.
 */
export function applyWidths(root: ParentNode): void {
  root.querySelectorAll<HTMLElement>('[data-w]').forEach((el) => {
    el.style.width = `${el.dataset.w}%`;
  });
}
