<svelte:options
  customElement={{
    tag: 'li-color-wheel',
    shadow: 'open',
    props: { value: { type: 'String', reflect: true }, disabled: { type: 'Boolean', reflect: true } },
    extend: kit(CSS, { form: true }),
  }}
/>

<script module>
  // OKLCH <-> #rrggbb, same constants as crates/lilith-skin/src/derive_color.rs.
  const cl = (v, a, b) => Math.min(b, Math.max(a, v));
  const lin = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  const gam = (v) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
  function rgbOf(l, c, h) {
    const a = c * Math.cos((h * Math.PI) / 180), b = c * Math.sin((h * Math.PI) / 180);
    const L = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3, M = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
    const S = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
    return [4.0767416621 * L - 3.3077115913 * M + 0.2309699292 * S, -1.2684380046 * L + 2.6097574011 * M - 0.3413193965 * S,
      -0.0041960863 * L - 0.7034186147 * M + 1.707614701 * S];
  }
  const inGamut = (v) => v.every((x) => x >= -1e-9 && x <= 1 + 1e-9);
  /** OKLCH -> '#rrggbb'; lightness and hue kept, chroma reduced into the sRGB gamut. */
  export function toHex(l, c, h) {
    l = cl(l, 0, 1);
    let lo = 0, hi = Math.max(0, c);
    if (inGamut(rgbOf(l, hi, h))) lo = hi;
    else for (let i = 0; i < 32; i++) { const m = (lo + hi) / 2; if (inGamut(rgbOf(l, m, h))) lo = m; else hi = m; }
    return '#' + rgbOf(l, lo, h).map((v) => Math.round(gam(cl(v, 0, 1)) * 255).toString(16).padStart(2, '0')).join('');
  }
  /** '#rrggbb' -> { l, c, h } in OKLCH, or null. */
  export function fromHex(s) {
    const m = String(s ?? '').trim().toLowerCase().match(/^#([0-9a-f]{6})$/);
    if (!m) return null;
    const [r, g, b] = [0, 2, 4].map((i) => lin(parseInt(m[1].slice(i, i + 2), 16) / 255));
    const x = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    const y = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    const z = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    const A = 1.9779984951 * x - 2.428592205 * y + 0.4505937099 * z, B = 0.0259040371 * x + 0.7827717662 * y - 0.808675766 * z;
    const c = Math.hypot(A, B);
    return { l: 0.2104542553 * x + 0.793617785 * y - 0.0040720468 * z, c, h: c < 1e-4 ? 0 : ((Math.atan2(B, A) * 180) / Math.PI + 360) % 360 };
  }
  export const CMAX = 0.32;
  const CSS = `:host { display: inline-block; }
:host([hidden]) { display: none; }
.label { display: block; margin-block-end: var(--li-space-1); color: var(--li-text); font-size: var(--li-text-sm); }
svg { display: block; inline-size: 12rem; block-size: 12rem; touch-action: none; }
.seg, .cell { stroke: none; cursor: pointer; }
.thumb { fill: none; stroke: var(--li-on-surface); stroke-width: 3; cursor: grab; }
.thumb:focus-visible { outline: none; stroke: var(--li-accent-text); stroke-width: 4; }
.row { display: flex; align-items: center; gap: var(--li-space-2); margin-block-start: var(--li-space-2); }
.preview { inline-size: 2rem; block-size: 2rem; border: 1px solid var(--li-border); border-radius: var(--li-radius-sm); }
.hex { color: var(--li-text); font-family: var(--li-font-mono); }
:host([disabled]) svg { opacity: 0.5; cursor: not-allowed; }`;
</script>

<script>
  // li-color-wheel: OKLCH hue ring + lightness/chroma area drawn in SVG; two role=slider
  // thumbs. Hue: arrows 1 deg, PgUp/PgDn 15, Home/End. Area: Up/Down lightness 1%,
  // PgUp/PgDn 10%, Left/Right chroma, Home/End. Emits '#rrggbb' (`change`, form value).
  // No native control; fills go in through a per-instance constructable sheet of computed hex.
  import { emit, formValue, kit } from '../src/host.js';

  let { value = '', name = '', label = 'Colour', disabled = false } = $props();
  const me = $host();
  let hue = $state(280), lit = $state(0.6), chr = $state(0.15), svg;
  const out = $derived(toHex(lit, chr, hue));
  const ring = Array.from({ length: 24 }, (_, i) => i * 15);
  const cells = Array.from({ length: 64 }, (_, i) => [i % 8, Math.floor(i / 8)]);
  const arc = (d) => {
    const p = (r, a) => `${100 + r * Math.cos(((a - 90) * Math.PI) / 180)} ${100 + r * Math.sin(((a - 90) * Math.PI) / 180)}`;
    return `M${p(98, d - 7.5)}A98 98 0 0 1 ${p(98, d + 7.5)}L${p(76, d + 7.5)}A76 76 0 0 0 ${p(76, d - 7.5)}Z`;
  };
  const hx = $derived(100 + 87 * Math.cos(((hue - 90) * Math.PI) / 180));
  const hy = $derived(100 + 87 * Math.sin(((hue - 90) * Math.PI) / 180));
  let own = null;
  try { own = new CSSStyleSheet(); } catch { own = null; }

  $effect(() => {
    const p = fromHex(value);
    if (!p || toHex(p.l, p.c, p.h) === toHex(lit, chr, hue)) return;
    lit = p.l;
    chr = Math.min(CMAX, p.c);
    if (p.c >= 1e-4) hue = p.h;
  });
  $effect(() => {
    const root = me.shadowRoot;
    if (own && root && !root.adoptedStyleSheets.includes(own)) root.adoptedStyleSheets = [...root.adoptedStyleSheets, own];
    const rules = ring.map((d, i) => `.seg[data-i="${i}"]{fill:${toHex(0.72, 0.15, d)}}`);
    cells.forEach(([x, y], i) => rules.push(`.cell[data-i="${i}"]{fill:${toHex(1 - (y + 0.5) / 8, ((x + 0.5) / 8) * CMAX, hue)}}`));
    rules.push(`.preview{background:${out}}`);
    own?.replaceSync(rules.join('\n'));
  });
  $effect(() => formValue(me, out));

  function set(h, l, c) {
    if (disabled) return;
    const before = out;
    hue = ((Math.round(h) % 360) + 360) % 360;
    lit = cl(Math.round(l * 100) / 100, 0, 1);
    chr = cl(Math.round(c * 100) / 100, 0, CMAX);
    if (out === before) return;
    value = out;
    me.value = out;
    emit(me, 'change', { value: out, name });
  }
  const keyed = (e, map) => {
    const f = map[e.key];
    if (f) (e.preventDefault(), f());
  };
  const hueKeys = (e) => keyed(e, { ArrowRight: () => set(hue + 1, lit, chr), ArrowUp: () => set(hue + 1, lit, chr),
    ArrowLeft: () => set(hue - 1, lit, chr), ArrowDown: () => set(hue - 1, lit, chr), PageUp: () => set(hue + 15, lit, chr),
    PageDown: () => set(hue - 15, lit, chr), Home: () => set(0, lit, chr), End: () => set(359, lit, chr) });
  const areaKeys = (e) => keyed(e, { ArrowUp: () => set(hue, lit + 0.01, chr), ArrowDown: () => set(hue, lit - 0.01, chr),
    PageUp: () => set(hue, lit + 0.1, chr), PageDown: () => set(hue, lit - 0.1, chr), ArrowRight: () => set(hue, lit, chr + 0.01),
    ArrowLeft: () => set(hue, lit, chr - 0.01), Home: () => set(hue, 0, chr), End: () => set(hue, 1, chr) });
  function at(e) {
    const r = svg.getBoundingClientRect();
    if (r.width > 0) return [((e.clientX - r.left) / r.width) * 200, ((e.clientY - r.top) / r.height) * 200];
  }
  function ringDown(e) {
    const p = at(e);
    if (p) set((Math.atan2(p[1] - 100, p[0] - 100) * 180) / Math.PI + 90, lit, chr);
    e.currentTarget.querySelector?.('.thumb')?.focus();
  }
  function areaDown(e) {
    const p = at(e);
    if (p) set(hue, 1 - (p[1] - 45) / 110, ((p[0] - 45) / 110) * CMAX);
  }
</script>

<span id="l" class="label">{label}</span>
<svg bind:this={svg} viewBox="0 0 200 200" part="wheel" role="group" aria-labelledby="l">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <g class="ring" onpointerdown={ringDown}>
    {#each ring as d, i (d)}<path class="seg" data-i={i} d={arc(d)}></path>{/each}
  </g>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <g class="area" onpointerdown={areaDown}>
    {#each cells as [x, y], i (i)}<rect class="cell" data-i={i} x={45 + x * 13.75} y={45 + y * 13.75} width="13.75" height="13.75"></rect>{/each}
  </g>
  <circle class="thumb" data-focus cx={hx} cy={hy} r="9" role="slider" tabindex={disabled ? -1 : 0} aria-label={`${label} hue`}
    aria-valuemin="0" aria-valuemax="359" aria-valuenow={Math.round(hue)} aria-valuetext={`hue ${Math.round(hue)} degrees`}
    aria-disabled={disabled ? 'true' : undefined} onkeydown={hueKeys}></circle>
  <circle class="thumb" cx={45 + (chr / CMAX) * 110} cy={45 + (1 - lit) * 110} r="7" role="slider" tabindex={disabled ? -1 : 0}
    aria-label={`${label} lightness and chroma`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(lit * 100)}
    aria-valuetext={`lightness ${Math.round(lit * 100)}%, chroma ${chr.toFixed(2)}`} aria-disabled={disabled ? 'true' : undefined}
    onkeydown={areaKeys}></circle>
</svg>
<div class="row"><span class="preview" part="preview" aria-hidden="true"></span><output class="hex" part="hex">{out}</output></div>
