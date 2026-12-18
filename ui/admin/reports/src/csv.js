// Client-side CSV for tables built in the browser (cert expiries, audit). Same rules as the
// server export: every cell quoted, quotes doubled, a leading formula sign (= + - @ tab CR)
// defused with a leading apostrophe so a spreadsheet never runs it.

/** One CSV cell. */
export function cell(v) {
  let s = v === null || v === undefined ? '' : String(v);
  if (/^[=+\-@\t\r]/.test(s)) s = `'${s}`;
  return `"${s.replaceAll('"', '""')}"`;
}

/** Header + rows, CRLF-free (\n) like the server. */
export const csv = ({ cols, rows }) => [cols, ...rows].map((r) => r.map(cell).join(',')).join('\n') + '\n';

/** A download href for a browser-built table. */
export const href = (t) => `data:text/csv;charset=utf-8,${encodeURIComponent(csv(t))}`;
