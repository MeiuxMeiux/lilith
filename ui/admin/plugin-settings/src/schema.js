// Plugin settings schema -> field list. The manifest's `settings` names a JSON schema
// file (crates/lilith-sdk/src/manifest.rs); the server serves it as JSON. Supported
// subset: string, number, integer, boolean, enum, array of enum (checks, or a sortable
// list when marked `x-lilith-order`, labelled by sibling titles), object one level deep;
// minimum/maximum, minLength/maxLength, pattern, format; default; title/description.
// A property marked `x-lilith-secret` is a vault secret: it becomes a link to Keys and
// never carries a value. Anything outside the subset becomes an `unsupported` field so a
// new schema never needs UI code, it only renders a note for what it cannot edit.

export const SECRET = 'x-lilith-secret';
export const ORDER = 'x-lilith-order';
export const FORMATS = new Set(['email', 'uri', 'date', 'time', 'color']);

const titleOf = (key) => key.replace(/[_-]+/g, ' ').replace(/^./, (c) => c.toUpperCase());
const num = (v) => (typeof v === 'number' && Number.isFinite(v) ? v : undefined);

function kindOf(p, depth) {
  if (!p || typeof p !== 'object') return 'unsupported';
  if (p[SECRET]) return 'secret';
  if (Array.isArray(p.enum) && p.enum.length && p.type !== 'array') return 'enum';
  if (p.type === 'array' && p[ORDER] && Array.isArray(p.items?.enum) && p.items.enum.length) return 'order';
  if (p.type === 'array') return Array.isArray(p.items?.enum) && p.items.enum.length ? 'multi' : 'unsupported';
  if (p.type === 'object') return depth === 0 && p.properties ? 'object' : 'unsupported';
  return ['string', 'number', 'integer', 'boolean'].includes(p.type) ? p.type : 'unsupported';
}

function fieldOf(key, p, required, depth, parent) {
  const kind = kindOf(p, depth);
  const path = parent ? `${parent}.${key}` : key;
  const f = { key, path, kind, label: String(p?.title ?? titleOf(key)), help: String(p?.description ?? ''), required };
  if (kind === 'secret') f.secret = typeof p[SECRET] === 'string' ? p[SECRET] : key;
  if (kind === 'enum') f.options = structuredClone(p.enum);
  if (kind === 'multi' || kind === 'order') f.options = structuredClone(p.items.enum);
  if (kind === 'object') f.children = list(p, depth + 1, path);
  if (kind === 'string') {
    Object.assign(f, { minLength: num(p.minLength), maxLength: num(p.maxLength) });
    if (typeof p.pattern === 'string') f.pattern = p.pattern;
    if (FORMATS.has(p.format)) f.format = p.format;
  }
  if (kind === 'number' || kind === 'integer') Object.assign(f, { min: num(p.minimum), max: num(p.maximum) });
  if (kind !== 'secret' && kind !== 'unsupported' && kind !== 'object' && p.default !== undefined) f.default = p.default;
  return f;
}

function list(schema, depth = 0, parent = '') {
  const props = schema?.properties && typeof schema.properties === 'object' ? schema.properties : {};
  const req = new Set(Array.isArray(schema?.required) ? schema.required : []);
  const out = Object.keys(props).map((k) => fieldOf(k, props[k], req.has(k), depth, parent));
  for (const f of out.filter((x) => x.kind === 'order')) {
    f.labels = Object.fromEntries(f.options.map((o) => [o, String(props[o]?.title ?? titleOf(String(o)))]));
    f.linked = f.options.filter((o) => o !== f.key && Object.hasOwn(props, o));
  }
  return out;
}

// A multi option that is a dotted path into the schema reads as "Group: Title" (a title's
// trailing note in brackets is dropped: "Socials (https links)" -> "Socials").
function pathLabel(schema, o) {
  const names = [];
  let node = schema;
  for (const k of String(o).split('.')) {
    node = node?.properties && Object.hasOwn(node.properties, k) ? node.properties[k] : null;
    if (!node) return String(o);
    names.push(String(node.title ?? titleOf(k)).replace(/\s*\([^)]*\)\s*$/, '') || titleOf(k));
  }
  return names.join(': ');
}

function labelPaths(schema, fs) {
  for (const f of fs) {
    if (f.kind === 'multi') f.labels = Object.fromEntries(f.options.map((o) => [String(o), pathLabel(schema, o)]));
    if (f.children) labelPaths(schema, f.children);
  }
  return fs;
}

/** Field list for a settings schema (top level must be an object with properties). */
export function fields(schema) {
  if (!schema || schema.type !== 'object') throw new Error('The settings schema must be an object with properties.');
  return labelPaths(schema, list(schema));
}

/** Paths of every secret field (dotted for one-level objects). */
export function secretPaths(fs) {
  return fs.flatMap((f) => (f.kind === 'secret' ? [f.path] : f.children ? secretPaths(f.children) : []));
}

/** Default values for every editable field; secrets and unsupported fields get none. */
export function defaults(fs) {
  const out = {};
  for (const f of fs) {
    if (f.kind === 'object') out[f.key] = defaults(f.children);
    else if (f.default !== undefined) out[f.key] = JSON.parse(JSON.stringify(f.default)); // fs may be a state proxy: structuredClone throws on it
    else if (f.kind === 'boolean') out[f.key] = false;
    else if (f.kind === 'multi' || f.kind === 'order') out[f.key] = [];
  }
  return out;
}
