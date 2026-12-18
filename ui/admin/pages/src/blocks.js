// Page body <-> editor rows. The body is content's block model (plugins/content/src/blocks,
// a JSON array tagged by `kind`). Editable kinds get a field form; any other kind (gallery,
// embed, code, quote, columns, plugin, mix_list) is kept untouched and shown as a label. Every KINDS
// entry is a kind the pages PUT accepts (apps/lilithd/src/wire/pages_blocks.rs). Text only:
// rich text is spans + marks, never HTML.

export const KINDS = { heading: 'Heading', rich_text: 'Rich text', image: 'Image', list: 'List', cta: 'Button', hero: 'Hero', links: 'Links', text_fx: 'Animated heading', booking_form: 'Booking form', quote_card: 'Price card', marquee: 'Ribbon' };
export const RIBBON_MAX = 16;
export const RIBBON_LEN = 80;
export const MARKS = ['bold', 'italic', 'underline', 'strike', 'code'];
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const lvl = (v) => (Number.isInteger(v) && v >= 1 && v <= 6 ? v : 2);
let seq = 0;
const key = () => `b${++seq}`;

/** A rich-text span as editor fields: text, one flag per simple mark, link href ('' = none). */
function spanIn(s) {
  const marks = list(s?.marks);
  const has = (m) => marks.some((x) => x === m);
  const link = marks.find((x) => x && typeof x === 'object' && 'link' in x);
  const bare = !Array.isArray(s?.marks); // a stored span with no marks key stays without one
  return { text: str(s?.text), ...Object.fromEntries(MARKS.map((m) => [m, has(m)])), href: str(link?.link?.href), bare };
}
function spanOut(s) {
  const marks = MARKS.filter((m) => s[m]);
  if (s.href.trim()) marks.push({ link: { href: s.href.trim() } });
  return s.bare && !marks.length ? { text: s.text } : { text: s.text, marks };
}
const linkIn = (l) => ({ label: str(l?.label), href: str(l?.href) });

/** Editor fields for one stored block, or null for a kind the editor keeps as is. */
function fields(b) {
  switch (b?.kind) {
    case 'heading': return { level: lvl(b.level), text: str(b.text) };
    case 'rich_text': return { spans: list(b.spans).map(spanIn) };
    case 'image': return { src: str(b.src), alt: str(b.alt) };
    case 'list': return { ordered: b.ordered === true, items: list(b.items).map(str) };
    case 'marquee': return { items: list(b.items).map(str) };
    case 'cta': return linkIn(b);
    case 'hero': return { title: str(b.title), text: str(b.text), cta: linkIn(b.cta) };
    case 'links': return { title: str(b.title), items: list(b.items).map((i) => ({ ...linkIn(i), note: str(i?.note) })) };
    case 'text_fx': return { text: str(b.text), effect: str(b.effect), seed: Number.isInteger(b.seed) ? String(b.seed) : '', level: lvl(b.level) };
    case 'quote_card': return {
      title: str(b.title), note: str(b.note), min: String(b.min_hours ?? ''), max: String(b.max_hours ?? ''),
      rate: Number.isInteger(b.rate_cents) ? String(b.rate_cents / 100) : '',
      pct: Number.isInteger(b.gratuity_bps) ? String(b.gratuity_bps / 100) : '',
    };
    default: return null;
  }
}

/** Editor rows from a body: {key, kind, f (fields) | null, raw (kept block)}. */
export const rows = (body) => list(body).map((b) => ({ key: key(), kind: str(b?.kind) || 'unknown', f: fields(b), raw: b }));

const BLANK = {
  heading: { kind: 'heading', level: 2, text: '' },
  rich_text: { kind: 'rich_text', spans: [{ text: '', marks: [] }] },
  image: { kind: 'image', src: '', alt: '' },
  list: { kind: 'list', ordered: false, items: [''] },
  cta: { kind: 'cta', label: '', href: '' },
  hero: { kind: 'hero', title: '', text: '' },
  links: { kind: 'links', items: [{ label: '', href: '' }] },
  text_fx: { kind: 'text_fx', text: '', effect: 'type' },
  booking_form: { kind: 'booking_form', title: 'Book a date', fields: [] },
  quote_card: { kind: 'quote_card', title: 'Charter the bus', rate_cents: 15000, min_hours: 4, max_hours: 12, gratuity_bps: 2000 },
  marquee: { kind: 'marquee', items: [''] },
};
export const blank = (kind) => rows([BLANK[kind]])[0];
export const blankSpan = () => spanIn({ marks: [] });

/** One row back to its stored block (kept kinds pass through unchanged). */
export function block(r) {
  const f = r.f;
  if (!f) return r.raw;
  const k = { kind: r.kind };
  switch (r.kind) {
    case 'rich_text': return { ...k, spans: f.spans.map(spanOut) };
    case 'list': return { ...k, ordered: f.ordered, items: [...f.items] };
    case 'marquee': return { ...k, items: [...f.items] };
    case 'hero': {
      const out = { ...k, title: f.title, text: f.text };
      if (f.cta.label.trim() || f.cta.href.trim()) out.cta = { label: f.cta.label, href: f.cta.href };
      return out;
    }
    case 'links': {
      const items = f.items.map((i) => ({ label: i.label, href: i.href, ...(i.note.trim() ? { note: i.note } : {}) }));
      return { ...k, ...(f.title.trim() ? { title: f.title } : {}), items };
    }
    case 'text_fx': {
      const out = { ...k, text: f.text, effect: f.effect, level: f.level };
      if (/^\d+$/.test(f.seed)) out.seed = Number(f.seed);
      return out;
    }
    case 'quote_card': {
      const num = (v) => (/^\d+(\.\d+)?$/.test(v.trim()) ? Number(v) : 0);
      const out = { ...k, rate_cents: Math.round(num(f.rate) * 100), min_hours: Math.round(num(f.min)), max_hours: Math.round(num(f.max)), gratuity_bps: Math.round(num(f.pct) * 100) };
      if (f.title.trim()) out.title = f.title;
      if (f.note.trim()) out.note = f.note;
      return out;
    }
    default: return { ...k, ...f };
  }
}

/** Client checks that block a save: [{index, reason}]. Image alt text is required; ribbon caps. */
export function problems(rs) {
  const out = [];
  rs.forEach((r, index) => {
    if (r.kind === 'image' && r.f && !r.f.alt.trim()) out.push({ index, reason: 'An image needs alt text (describe it for screen readers).' });
    if (r.kind === 'image' && r.f && !r.f.src.trim()) out.push({ index, reason: 'An image needs a source (an uploaded file path).' });
    if (r.kind === 'marquee' && r.f) { // the content block's caps (plugins/content/src/blocks/marquee.rs)
      if (r.f.items.length > RIBBON_MAX) out.push({ index, reason: `A ribbon holds at most ${RIBBON_MAX} phrases.` });
      else if (r.f.items.some((i) => !i.trim() || [...i].length > RIBBON_LEN)) out.push({ index, reason: `Each ribbon phrase needs text, at most ${RIBBON_LEN} characters.` });
    }
  });
  return out;
}

/** Move row i by d (-1 up, +1 down); returns a new array, or the same one at an edge. */
export function move(rs, i, d) {
  const j = i + d;
  if (j < 0 || j >= rs.length) return rs;
  const next = [...rs];
  [next[i], next[j]] = [next[j], next[i]];
  return next;
}
