// li-viz plumbing: one AudioContext + MediaElementSource per <audio> (the browser allows
// a single source node per media element, ever), and a once-only loader for the vendored
// Vizeiux lite tier (vendor/vizeiux/, pinned by vendor/vizeiux.lock). The engine is not in
// the kit bundle: it is fetched at runtime from `base`, same origin, as a plain <script src>.
const graphs = new WeakMap();
let loading = null;

/** The audio graph for a media element: { ctx, node }, built once, routed to the speakers. */
export function graphFor(media, win = globalThis) {
  if (graphs.has(media)) return graphs.get(media);
  const AC = win.AudioContext || win.webkitAudioContext;
  if (!AC) return null;
  const ctx = new AC();
  const node = ctx.createMediaElementSource(media);
  node.connect(ctx.destination); // keep the sound: the source node takes over the element's output
  const g = { ctx, node };
  graphs.set(media, g);
  return g;
}

/** Load `${base}vizeiux-lite.js` once; resolves to window.VizeiuxLite or rejects. */
export function loadLite(base, doc = document, win = globalThis) {
  if (win.VizeiuxLite) return Promise.resolve(win.VizeiuxLite);
  loading = loading || new Promise((ok, fail) => {
    const s = doc.createElement('script');
    s.src = `${base}vizeiux-lite.js`;
    s.dataset.liViz = '';
    s.onload = () => (win.VizeiuxLite ? ok(win.VizeiuxLite) : fail(new Error('no VizeiuxLite')));
    s.onerror = () => fail(new Error(`could not load ${s.src}`));
    doc.head.append(s);
  }).catch((e) => {
    loading = null; // a later attach may retry
    throw e;
  });
  return loading;
}

/** The deck settings from li-viz props (lite clamps them again). */
export function settings({ mode, preset, seconds, blend, chaos, calm }) {
  const c = calm === 'on' ? true : calm === 'off' ? false : 'auto';
  return { mode: ['auto', 'locked', 'off'].includes(mode) ? mode : 'auto', preset: preset || '', seconds, blend, chaos, calm: c };
}

/** The player element li-viz follows: a node, or the id in `for`. */
export function playerOf(ref, doc = document) {
  if (!ref) return null;
  return typeof ref === 'string' ? doc.getElementById(ref) : ref;
}
