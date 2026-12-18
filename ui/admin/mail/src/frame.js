// HTML mail for a sandboxed srcdoc frame. The frame gets sandbox="" (no scripts, forms,
// popups or same-origin), and this document carries its own CSP: no fetches at all, inline
// mail styles only, images from data: always and from https: only when the reader asked
// for remote images (they track opens). The admin page's own CSP still applies on top.
// The HTML is already sanitized by the server; this is defence in depth, not the filter.

const csp = (remote) =>
  `default-src 'none'; style-src 'unsafe-inline'; font-src data:; img-src data:${remote ? ' https:' : ''}; form-action 'none'; base-uri 'none'`;

const attr = (s) => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

/** True when the HTML references a remote image (img src, srcset, CSS url()). */
export function hasRemote(html) {
  return /(src|srcset|background)\s*=\s*["']?\s*(https?:)?\/\//i.test(html) || /url\(\s*["']?\s*(https?:)?\/\//i.test(html);
}

/** The srcdoc for one message: a CSP meta first, then the mail's own HTML. */
export function srcdoc(html, remote = false) {
  const head = `<meta http-equiv="Content-Security-Policy" content="${attr(csp(remote))}"><meta name="referrer" content="no-referrer">`;
  return `<!doctype html><html><head>${head}</head><body>${html}</body></html>`;
}

/** `12 KB` style sizes for attachment chips. */
export function size(n) {
  if (!Number.isSafeInteger(n) || n < 1024) return `${Number.isSafeInteger(n) && n > 0 ? n : 0} B`;
  return n < 1048576 ? `${Math.round(n / 1024)} KB` : `${(n / 1048576).toFixed(1)} MB`;
}
