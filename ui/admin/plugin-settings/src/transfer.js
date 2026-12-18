// Settings export/import and the save payload. Only fields the schema declares and that
// are not secrets ever leave or enter: a secret (x-lilith-secret) lives in the vault,
// is set through Keys, and is dropped from every export, import and PUT body. Unknown
// keys are dropped too, so a file cannot smuggle a value the form never showed.

const plain = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);

/** Copy of `values` holding only declared, non-secret, non-unsupported fields. */
export function clean(fs, values) {
  const out = {};
  const src = plain(values) ? values : {};
  for (const f of fs) {
    if (f.kind === 'secret' || f.kind === 'unsupported' || !(f.key in src)) continue;
    if (f.kind === 'object') out[f.key] = clean(f.children, src[f.key]);
    else if (src[f.key] !== undefined) out[f.key] = JSON.parse(JSON.stringify(src[f.key])); // state proxies cannot structuredClone
  }
  return out;
}

/** Dotted paths in `values` that clean() drops (secrets and unknown keys). */
export function dropped(fs, values, parent = '') {
  if (!plain(values)) return [];
  const by = new Map(fs.map((f) => [f.key, f]));
  return Object.keys(values).flatMap((k) => {
    const f = by.get(k);
    const path = parent ? `${parent}.${k}` : k;
    if (!f || f.kind === 'secret' || f.kind === 'unsupported') return [path];
    return f.kind === 'object' ? dropped(f.children, values[k], path) : [];
  });
}

/** Export file text: `{ plugin, settings }` with secrets and unknown keys removed. */
export function exportSettings(plugin, fs, values) {
  return JSON.stringify({ plugin, settings: clean(fs, values) }, null, 2) + '\n';
}

/**
 * Parse an export file and merge it over `current`. Returns `{ values, ignored }`;
 * `ignored` lists the secret and unknown keys that were skipped. Throws a plain message
 * on a file that is not JSON or that belongs to another plugin.
 */
export function importSettings(plugin, fs, current, text) {
  let doc;
  try {
    doc = JSON.parse(text);
  } catch {
    throw new Error('That file is not a settings export (it is not valid JSON).');
  }
  if (!plain(doc)) throw new Error('That file is not a settings export.');
  const wrapped = 'settings' in doc && plain(doc.settings);
  if (wrapped && doc.plugin !== undefined && doc.plugin !== plugin)
    throw new Error(`That file holds settings for "${String(doc.plugin)}", not "${plugin}".`);
  const incoming = wrapped ? doc.settings : doc;
  const add = clean(fs, incoming);
  const values = structuredClone(clean(fs, current));
  for (const f of fs) {
    if (!(f.key in add)) continue;
    values[f.key] = f.kind === 'object' ? { ...(plain(values[f.key]) ? values[f.key] : {}), ...add[f.key] } : add[f.key];
  }
  return { values, ignored: dropped(fs, incoming) };
}

/** New values object with the dotted `path` (one level deep at most) set to `v`. */
export function setAt(values, path, v) {
  const [a, b] = path.split('.');
  const out = { ...values };
  if (b === undefined) out[a] = v;
  else out[a] = { ...(plain(out[a]) ? out[a] : {}), [b]: v };
  if (v === undefined) delete (b === undefined ? out : out[a])[b ?? a];
  return out;
}
