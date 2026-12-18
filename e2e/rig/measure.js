// BETA-UI-02: one in-page pass over the whole DOM, open shadow roots included. Runs inside
// the page (page.evaluate(measure, { panel })), so it must stay self-contained: no imports,
// no closures over module scope. Reports, for the current viewport:
//   page:   html/body horizontal overflow (+ up to 3 boundary-crossing culprits)
//   bars:   visible scrollbars whose overflow is < 4 px (a bar for nothing)
//   colors: visible scrollbars still on the browser default (scrollbar-color: auto)
//   native: native select / checkbox / radio / file inputs (hidden ones count too, bar the kit picker)
//   seen:   how many visible bars were measured (specs assert > 0: the check is live)
// Each item names its element (`host > host >> tag.class`) and its owner: 'panel' when it
// sits in (or is) the panel element `panel`, 'site' on a page without the shell, else 'shell'.
export function measure({ panel }) {
  const html = document.documentElement;
  const shell = document.querySelector('li-admin-shell');
  const all = [];
  const walk = (root) => {
    for (const el of root.querySelectorAll('*')) {
      all.push(el);
      if (el.shadowRoot) walk(el.shadowRoot);
    }
  };
  walk(document);

  const hostsOf = (el) => {
    const out = [];
    for (let h = el.getRootNode().host; h; h = h.getRootNode().host) out.unshift(h.localName);
    return out;
  };
  const desc = (el) => {
    const cls = [...el.classList].slice(0, 2).map((c) => `.${c}`).join('');
    const data = [...el.attributes].find((a) => a.name.startsWith('data-'));
    return `${el.localName}${el.id ? `#${el.id}` : ''}${cls}${data ? `[${data.name}]` : ''}`;
  };
  const name = (el) => {
    const hs = hostsOf(el);
    return (hs.length ? `${hs.join(' > ')} >> ` : '') + desc(el);
  };
  const owner = (el) => {
    if (!shell) return 'site';
    const chain = [...hostsOf(el), el.localName];
    return panel && chain.includes(panel) ? 'panel' : 'shell';
  };
  const item = (el, extra = {}) => ({ el: name(el), owner: owner(el), ...extra });
  const shown = (el) => el.getClientRects().length > 0 && (el.checkVisibility?.({ visibilityProperty: true }) ?? true);
  const px = (v) => parseFloat(v) || 0;

  // Page overflow: html/body wider than the viewport, and who crosses the right edge.
  const vw = html.clientWidth;
  const page = {
    html: html.scrollWidth - html.clientWidth,
    body: document.body ? document.body.scrollWidth - document.body.clientWidth : 0,
    culprits: [],
  };
  if (page.html > 0 || page.body > 0) {
    // Boundary crossers (parent inside, self past the edge); else the deepest crossers.
    const out = all.filter((el) => shown(el) && el.getBoundingClientRect().right > vw + 0.5);
    const up = (el) => el.parentElement ?? el.getRootNode().host;
    const edge = out.filter((el) => !out.includes(up(el)));
    const parents = new Set(out.map(up));
    let pick = edge.length ? edge : out.filter((el) => !parents.has(el));
    // Text spilling out of a box that is itself inside (a long word): the box overflows.
    if (!pick.length) pick = all.filter((el) => shown(el) && el.children.length === 0 && el.scrollWidth > el.clientWidth + 1 && getComputedStyle(el).overflowX === 'visible');
    page.culprits = pick.slice(0, 3).map((el) => item(el, { right: Math.round(el.getBoundingClientRect().right), vw }));
  }

  // Scroll containers with a visible bar.
  const bars = [];
  let seen = 0; // visible bars measured: proves the check is live
  const colors = [];
  const scrolls = (v) => v === 'auto' || v === 'scroll' || v === 'overlay';
  const check = (el, cs, vbar, hbar, who) => {
    const dy = el.scrollHeight - el.clientHeight;
    const dx = el.scrollWidth - el.clientWidth;
    if (vbar && dy < 4) bars.push(item(el, { axis: 'y', overflow: dy }));
    if (hbar && dx < 4) bars.push(item(el, { axis: 'x', overflow: dx, ...who }));
    seen += (vbar ? 1 : 0) + (hbar ? 1 : 0);
    if ((vbar || hbar) && cs.scrollbarColor === 'auto') colors.push(item(el, { axis: vbar ? 'y' : 'x' }));
  };
  const hcs = getComputedStyle(html);
  // The page's x bar belongs to whoever spills past the edge (page.culprits), if anyone.
  const spill = page.culprits[0] ? { owner: page.culprits[0].owner, by: page.culprits[0].el } : {};
  check(html, hcs, window.innerWidth - html.clientWidth > 0, window.innerHeight - html.clientHeight > 0, spill);
  for (const el of all) {
    const cs = getComputedStyle(el);
    if (!scrolls(cs.overflowX) && !scrolls(cs.overflowY)) continue;
    if (!shown(el)) continue;
    const gutterX = el.offsetWidth - el.clientWidth - px(cs.borderLeftWidth) - px(cs.borderRightWidth);
    const gutterY = el.offsetHeight - el.clientHeight - px(cs.borderTopWidth) - px(cs.borderBottomWidth);
    check(el, cs, gutterX > 0.5, gutterY > 0.5);
  }

  // Native form controls the kit replaces.
  const NATIVE = new Set(['checkbox', 'radio', 'file']);
  // The one allowed: the kit picker's hidden, labelled file input in its own shadow root
  // (the only portable file dialog, Tauri webviews included; notes/ui.md).
  const PICKERS = new Set(['li-file-drop', 'li-upload']);
  const picker = (el) => el.type === 'file' && PICKERS.has(el.getRootNode().host?.localName) && el.hidden
    && !shown(el) && !!(el.getAttribute('aria-label')?.trim() || el.labels?.length);
  const native = all
    .filter((el) => el.localName === 'select' || (el.localName === 'input' && NATIVE.has(el.type) && !picker(el)))
    .map((el) => item(el, { kind: el.localName === 'select' ? 'select' : el.type }));

  return { page, bars, colors, native, seen };
}
