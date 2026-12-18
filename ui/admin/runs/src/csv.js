// CSV shared by the board and the trips export: a cell that a spreadsheet would run as a
// formula (= + - @ tab CR first) gets a leading quote; quotes, commas and newlines are quoted.
export function cell(v) {
  let s = String(v ?? '');
  if (/^[=+\-@\t\r]/.test(s)) s = `'${s}`;
  return /[",\n\r]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
}
/** Lines (arrays of cells) -> CRLF text with a trailing CRLF. */
export const lines = (rows) => rows.map((l) => l.map(cell).join(',')).join('\r\n') + '\r\n';
