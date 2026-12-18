// Minimal island loader: server markup already works; this only upgrades it.
// Same-origin modules only: /assets/islands/<V>/site-islands/<name>.js exporting default(el).
// The server swaps __V__ for a hash of every island source at boot, so the whole module
// graph (entry + ../kit imports) is versioned and cached immutably; this file is hashed too.
// Each island's graph loads on demand, once its element nears the viewport (one observer).
const V = '__V__';
const load = (el) => {
  const name = el.dataset.island;
  if (!/^[a-z0-9-]+$/.test(name)) return;
  import(`/assets/islands/${V}/site-islands/${name}.js`)
    .then((m) => m.default?.(el))
    .then(() => el.setAttribute("data-hydrated", ""))
    .catch(() => {}); // stay as server markup
};
const io = typeof IntersectionObserver === "function" &&
  new IntersectionObserver((es) => {
    for (const e of es) if (e.isIntersecting) io.unobserve(e.target), load(e.target);
  }, { rootMargin: "50% 0px" });
for (const el of document.querySelectorAll("[data-island]")) io ? io.observe(el) : load(el);
// A skin [motion_preset] chain (custom property on :root) loads the preset island, lazily.
const fx = (p) => getComputedStyle(document.documentElement).getPropertyValue(p);
if (/[a-z]/.test(fx("--li-fx-heading") + fx("--li-fx-subheading")))
  import(`/assets/islands/${V}/site-islands/motion-preset.js`).then((m) => m.default?.(document.body)).catch(() => {});
