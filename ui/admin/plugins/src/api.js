// Plugin catalog + pack endpoints (served by the kernel; mocked in tests). The shell
// hands every panel its admin client as `.api` (CSRF, step-up prompt + one retry).
// GET  /admin/api/plugins            -> { plugins: [entry] } (P4-02 registry state +
//      lilith-sdk manifest: id, name, version, kind, enabled, requires, capabilities,
//      egress, secrets [{ name, set }], budget { unit, cap, estimate { cost, per } }|null,
//      permissions [{ id, default_roles }]: src/grants.js previews them, P11)
// PUT  /admin/api/plugins/:id        { enabled } -> entry (enable is an install: step-up)
// GET  /admin/api/packs              -> { packs: [installed row] }
// POST /admin/api/packs  zip body    -> { installed } | { rejected } (step-up)
// DELETE /admin/api/packs/:id        -> { restored: row|null }
export const URLS = { plugins: '/admin/api/plugins', packs: '/admin/api/packs' };
export const ID = /^[a-z0-9][a-z0-9-]{0,63}$/;
const one = (base, id) => {
  if (!ID.test(id ?? '')) throw new Error('That id is not valid.');
  return `${base}/${id}`;
};
const need = (api) => {
  if (!api?.request) throw new Error('The admin connection is not ready, so plugins cannot load.');
  return api;
};
const list = (v) => (Array.isArray(v) ? v : []);
const getJson = async (api, url, init) => {
  const res = await need(api).request(url, init);
  return res.status === 204 ? null : res.json();
};

/** One catalog entry with every field defaulted, so the UI never guards shapes. */
export function entry(p) {
  const b = p?.budget;
  return {
    id: String(p?.id ?? ''),
    name: String(p?.name ?? p?.id ?? ''),
    version: String(p?.version ?? ''),
    kind: String(p?.kind ?? ''),
    enabled: p?.enabled === true,
    requires: list(p?.requires).map(String),
    capabilities: list(p?.capabilities).map(String),
    egress: p?.egress && typeof p.egress === 'object' ? p.egress : {},
    secrets: list(p?.secrets).map((s) => (typeof s === 'string' ? { name: s, set: false } : { name: String(s?.name ?? ''), set: s?.set === true })),
    budget: b && typeof b === 'object' ? { unit: String(b.unit ?? 'usd'), cap: Number(b.cap) || 0, estimate: b.estimate ?? null } : null,
    permissions: list(p?.permissions),
  };
}

export async function plugins(api) {
  const doc = await getJson(api, URLS.plugins);
  return list(doc?.plugins).map(entry).filter((p) => ID.test(p.id));
}

/** Dependency hints: required ids not enabled (or not compiled in), enabled dependents. */
export function deps(p, all) {
  const by = new Map(all.map((x) => [x.id, x]));
  const name = (id) => by.get(id)?.name ?? id;
  return {
    off: p.requires.filter((id) => by.get(id) && !by.get(id).enabled).map(name),
    missing: p.requires.filter((id) => !by.has(id)),
    users: all.filter((x) => x.enabled && x.requires.includes(p.id)).map((x) => x.name),
  };
}

/** `$0.00`; sub-cent prices keep up to four decimals. */
export function money(n) {
  const v = Number(n) || 0;
  return v > 0 && v < 0.01 ? `$${v.toFixed(4).replace(/0+$/, '')}` : `$${v.toFixed(2)}`;
}

/** Plain cost line for a paid plugin, or '' when it has no estimate. */
export function costText(budget) {
  const e = budget?.estimate;
  if (!e || !Number.isFinite(Number(e.cost))) return '';
  return `About ${money(e.cost)} per ${String(e.per ?? 'use')}.`;
}

/** Turn a plugin on or off. 409 = dependency order; the message names what to do. */
export async function toggle(api, p, enabled, all) {
  try {
    const doc = await getJson(api, one(URLS.plugins, p.id), { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ enabled }) });
    return doc ? entry(doc) : { ...p, enabled };
  } catch (e) {
    if (e?.status !== 409) throw e;
    const d = deps(p, all);
    const names = enabled ? [...d.off, ...d.missing] : d.users;
    const what = names.length ? names.join(', ') : 'the plugins it is linked to';
    throw new Error(enabled ? `Enable ${what} first; ${p.name} needs it.` : `Disable ${what} first; it depends on ${p.name}.`);
  }
}

export async function packs(api) {
  return list((await getJson(api, URLS.packs))?.packs);
}

export async function upload(api, file) {
  const body = await file.arrayBuffer();
  return (await getJson(api, URLS.packs, { method: 'POST', headers: { 'content-type': 'application/zip' }, body })) ?? {};
}

export async function uninstall(api, id) {
  return (await getJson(api, one(URLS.packs, id), { method: 'DELETE' })) ?? {};
}
