// li-share helpers. Pure: no DOM writes, no network. The QR matrix comes from the server
// (lilith-auth devices::Qr); nothing here encodes QR.
export const QUIET = 4;

/** A square matrix of bool rows (a JSON string is accepted), or null when unusable. */
export function rows(m) {
  let v = m;
  if (typeof v === 'string') {
    try {
      v = JSON.parse(v);
    } catch {
      return null;
    }
  }
  if (!Array.isArray(v) || !v.length || v.length > 177) return null;
  const n = v.length;
  if (!v.every((r) => Array.isArray(r) && r.length === n)) return null;
  return v.map((r) => r.map((c) => c === true || c === 1));
}

/** Path data for the dark modules (runs per row, like the server SVG), quiet zone included. */
export function qrPath(m) {
  let d = '';
  m.forEach((r, y) => {
    for (let x = 0; x < r.length; x++) {
      if (!r[x]) continue;
      const s = x;
      while (x < r.length && r[x]) x++;
      d += `M${s + QUIET} ${y + QUIET}h${x - s}v1h-${x - s}z`;
      x--;
    }
  });
  return d;
}

/** viewBox + path d lifted from a server SVG string; nothing else of it is used. */
export function svgParts(s) {
  if (typeof s !== 'string') return null;
  const vb = s.match(/viewBox="(\d+ \d+ \d+ \d+)"/)?.[1];
  const d = s.match(/<path[^>]*\sd="([MmHhVvZz\d .-]+)"/)?.[1];
  return vb && d ? { vb: vb.split(' ').map(Number), d } : null;
}

/** "quote" + link; an empty quote is the bare link. */
export function quote(text, url) {
  const t = String(text ?? '').replace(/\s+/g, ' ').trim();
  return t ? `“${t}”\n${url}` : url;
}

/** Text of the current selection when it lies inside `box`, else ''. */
export function picked(box, sel = globalThis.getSelection?.()) {
  if (!box || !sel || sel.isCollapsed || !sel.rangeCount) return '';
  const r = sel.getRangeAt(0);
  return box.contains(r.commonAncestorContainer) ? sel.toString().trim() : '';
}

/** Write text to the clipboard: '' on success, else 'unavailable' | 'denied'. */
export async function copy(text) {
  const c = globalThis.navigator?.clipboard;
  if (typeof c?.writeText !== 'function') return 'unavailable';
  try {
    await c.writeText(text);
    return '';
  } catch {
    return 'denied';
  }
}

/** navigator.share, feature-detected; no share URL or script is ever used instead. */
export const canShare = () => typeof globalThis.navigator?.share === 'function';
