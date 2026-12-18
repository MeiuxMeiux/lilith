// textfx island (happy-dom): upgrades the server <li-textfx> in place; real heading text
// stays; canvas aria-hidden; reduced motion = final frame, no rAF; clock only on-screen;
// no 2d context or wrapped text = plain heading. Plus the gzip budget for the module graph.
import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { dirname, relative, resolve } from 'node:path';
import { beforeEach, describe, expect, it } from 'vitest';
import upgrade from '../textfx.js';

const ROOT = resolve(process.cwd()); // vitest runs from ui/site-islands
let ios, raf, drawn, reduce, ctx;
beforeEach(() => {
  document.body.innerHTML = '';
  ios = [];
  raf = { calls: 0, live: 0, f: null };
  drawn = [];
  reduce = false;
  ctx = true;
  window.matchMedia = () => ({ matches: reduce, addEventListener() {}, removeEventListener() {} });
  globalThis.IntersectionObserver = class {
    constructor(cb) { this.cb = cb; ios.push(this); }
    observe() {} disconnect() {}
  };
  globalThis.requestAnimationFrame = (f) => { raf.calls++; raf.live = 1; raf.f = f; return raf.calls; };
  globalThis.cancelAnimationFrame = () => { raf.live = 0; };
  HTMLCanvasElement.prototype.getContext = function () {
    if (!ctx) return null;
    return {
      measureText: (s) => ({ width: s.length * 10 }),
      clearRect() { drawn.length = 0; },
      fillText(ch) { drawn.push(ch); },
      setTransform() {}, beginPath() {}, arc() {}, fill() {}, drawImage() {},
    };
  };
});

const SERVED = '<li-textfx data-island="textfx" effect="scramble+dust" seed="7"><h2>Nocturne</h2></li-textfx>';
const mount = () => {
  document.body.innerHTML = SERVED;
  return document.querySelector('li-textfx');
};
const see = (v) => ios.forEach((i) => i.cb([{ isIntersecting: v }]));

describe('textfx island', () => {
  it('upgrades in place: real heading text stays, canvas hidden from readers', () => {
    const el = mount();
    expect(typeof upgrade(el)).toBe('function');
    const h = el.querySelector('h2');
    expect(h.textContent).toBe('Nocturne');
    const c = el.querySelector('canvas');
    expect(c.getAttribute('aria-hidden')).toBe('true');
    expect([c.style.position, c.parentElement.style.pointerEvents]).toEqual(['absolute', 'none']);
    expect(h.style.color).toBe('transparent');
    expect(el.querySelectorAll('canvas').length).toBe(1);
    expect(upgrade(el)).toBe(null); // idempotent: no second canvas
  });

  it('runs only on-screen, then rests on the plain final text', () => {
    upgrade(mount());
    expect(raf.live).toBe(0);
    see(true);
    expect(raf.live).toBe(1);
    see(false);
    expect(raf.live).toBe(0);
    see(true);
    for (let t = 0; t < 400 && raf.live; t++) { raf.live = 0; raf.f(t * 100); }
    expect(raf.live).toBe(0);
    expect(drawn.join('')).toBe('Nocturne');
  });

  it('reduced motion draws the final frame once and schedules no rAF', () => {
    reduce = true;
    upgrade(mount());
    see(true);
    expect(raf.calls).toBe(0);
    expect(drawn.join('')).toBe('Nocturne');
  });

  it('no 2d context leaves the served heading untouched', () => {
    ctx = false;
    const el = mount();
    expect(upgrade(el)).toBe(null);
    expect(el.querySelector('canvas')).toBe(null);
    expect(el.querySelector('h2').style.color).toBe('');
  });

  it('trims the canvas overhang at the viewport edge (long word at 320)', () => {
    document.createRange = undefined; // host and text both start at x 16; pad = 16 px * 0.75 = 12
    Object.defineProperty(document.documentElement, 'clientWidth', { value: 320, configurable: true });
    const at = (w) => {
      const el = mount(), box = () => ({ left: 16, top: 0, width: w, height: 20 });
      el.getBoundingClientRect = el.querySelector('h2').getBoundingClientRect = box;
      const c = (upgrade(el), el.querySelector('canvas')), b = c.parentElement.style;
      return [b.overflow, b.left, b.width, c.style.left];
    };
    expect([at(284), at(300)]).toEqual([['hidden', '-12px', '308px', '0px'], ['hidden', '-12px', '316px', '0px']]);
    delete document.documentElement.clientWidth; // right room 20: untrimmed; room 4: ends at 320
  });
  it('wrapped (multi-line) or empty headings stay plain', () => {
    const el = mount();
    const h = el.querySelector('h2');
    h.getBoundingClientRect = () => ({ left: 0, top: 0, width: 300, height: 200 });
    document.createRange = undefined;
    expect(upgrade(el)).toBe(null);
    document.body.innerHTML = '<li-textfx data-island="textfx" effect="type"><h2> </h2></li-textfx>';
    expect(upgrade(document.querySelector('li-textfx'))).toBe(null);
  });
});

describe('served module graph', () => {
  // keep in step with MODULES in apps/lilithd/src/site/islands.rs (its test checks imports).
  // The loader imports an island's graph only when its element nears the viewport, so the
  // initial graph is the loader plus the largest single island closure (static imports).
  const ENTRIES = ['textfx', 'report', 'quote', ...['reveal', 'marquee', 'scroll', 'sheen', 'transition',
    'ambient', 'level'].map((m) => `motion-${m}`)];
  const lazy = ['report-form.js', 'report-words.js', 'report-shots.js'];
  const read = (f) => readFileSync(resolve(ROOT, f), 'utf8');
  const closure = (f, seen = new Set()) => {
    if (seen.has(f)) return seen;
    seen.add(f);
    for (const [, rel] of read(f).matchAll(/^import (?:.* from )?'(\.[^']+)'/gm)) {
      closure(relative(ROOT, resolve(dirname(resolve(ROOT, f)), rel)), seen);
    }
    return seen;
  };
  const graphs = ENTRIES.map((e) => ['islands.js', ...closure(`${e}.js`)]);
  const all = [...new Set([...graphs.flat(), ...lazy])];
  const src = all.map(read);
  const gz = (fs) => fs.reduce((n, f) => n + gzipSync(read(f), { level: 9 }).length, 0);

  it('each island graph stays under 8 kB gzip, smaller than the old all-at-once graph', () => {
    const sizes = graphs.map(gz);
    for (const [i, n] of sizes.entries()) expect(n, ENTRIES[i]).toBeLessThan(8 * 1024);
    expect(Math.max(...sizes)).toBeLessThan(8121); // DS-08: every island eager was 8121 B
  });

  it('the report form is only a dynamic import', () => {
    const eager = [...new Set(graphs.flat())].map(read).join('\n');
    for (const f of lazy) expect(eager).not.toMatch(new RegExp(`^import .*'\\./${f}'`, 'm'));
    expect(read('report.js')).toMatch(/import\('\.\/report-form\.js'\)/);
    expect(gz(lazy)).toBeLessThan(4608); // BETA-SEC-T4 PoW solver (+407 B)
  });

  it('is CSP-clean: no eval, no style attribute, no other origin', () => {
    for (const s of src) {
      expect(s).not.toMatch(/\beval\(|new Function\(|setAttribute\(['"]style|innerHTML/);
      expect(s).not.toMatch(/https?:\/\//);
    }
  });
});
