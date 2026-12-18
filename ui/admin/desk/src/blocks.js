// Story body <-> editor rows. The body is content's block model (a JSON array): the editor
// edits `rich_text` paragraphs and `heading`s as plain text; any other block (image, list,
// quote, embed...) is kept untouched and shown as a labelled placeholder. A paragraph whose
// text did not change keeps its original spans (and their marks). Text only, never HTML.

const str = (v) => (typeof v === 'string' ? v : '');
const spanText = (b) => (Array.isArray(b?.spans) ? b.spans.map((s) => str(s?.text)).join('') : '');
const NAMES = { image: 'Image', list: 'List', quote: 'Quote', embed: 'Embed', cta: 'Button', hero: 'Hero', columns: 'Columns' };
let seq = 0;
const key = () => `r${++seq}`;

/** Editor rows from a body: {key, kind: 'p'|'h'|'keep', text, block}. */
export function rows(body) {
  return (Array.isArray(body) ? body : []).map((b) => {
    if (b?.kind === 'rich_text') return { key: key(), kind: 'p', text: spanText(b), block: b };
    if (b?.kind === 'heading') return { key: key(), kind: 'h', text: str(b.text), block: b };
    return { key: key(), kind: 'keep', text: (NAMES[b?.kind] ?? str(b?.kind)) || 'Block', block: b };
  });
}

export const row = (kind) => ({ key: key(), kind, text: '', block: null });

/** The body to save. Empty text rows are dropped; kept blocks pass through unchanged. */
export function body(list) {
  const out = [];
  for (const r of list) {
    if (r.kind === 'keep') out.push(r.block);
    else if (!r.text.trim()) continue;
    else if (r.kind === 'h') out.push({ kind: 'heading', level: r.block?.level ?? 2, text: r.text });
    else if (r.block && spanText(r.block) === r.text) out.push(r.block);
    else out.push({ kind: 'rich_text', spans: [{ text: r.text }] });
  }
  return out;
}

/** Word count of the editable text (the checklist wants 300). */
export const words = (list) => list.filter((r) => r.kind !== 'keep').map((r) => r.text).join(' ').split(/\s+/).filter(Boolean).length;
