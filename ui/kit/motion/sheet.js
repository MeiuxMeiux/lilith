// Island styles as constructable sheets (CSSOM, so CSP style-src 'self' holds; no style
// attribute, no <style>). If the engine lacks them, the classes stay inert and the content
// shows as served: armed states only exist inside these sheets.
const sheets = new Map();

export function adopt(key, css) {
  if (sheets.has(key)) return sheets.get(key);
  let s = null;
  try {
    s = new CSSStyleSheet();
    s.replaceSync(css);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, s];
  } catch {
    s = null;
  }
  sheets.set(key, s);
  return s;
}

/** Remove a sheet again (level dropped to off). */
export function drop(key) {
  const s = sheets.get(key);
  sheets.delete(key);
  if (s) document.adoptedStyleSheets = document.adoptedStyleSheets.filter((x) => x !== s);
}
