// Settings endpoints (served by the kernel; mocked in tests). The shell hands every
// panel its admin client as `.api`; `request(url, init)` resolves to an ok Response.
// GET returns `{ schema, values }`; PUT takes `{ settings }` built by clean(), so a
// secret value can never ride along. The list endpoint names plugins with a schema.
import { clean } from './transfer.js';

export const PLUGIN_ID = /^[a-z0-9][a-z0-9-]{0,63}$/;
export const LIST = '/admin/api/plugins/settings';
export const endpoint = (plugin) => {
  if (!PLUGIN_ID.test(plugin ?? '')) throw new Error('That plugin id is not valid.');
  return `/admin/api/plugins/${plugin}/settings`;
};

const need = (api) => {
  if (!api?.request) throw new Error('The admin connection is not ready, so settings cannot load.');
  return api;
};

/** Plugins that declare a settings schema: `[{ id, label }]`. */
export async function plugins(api) {
  const doc = await (await need(api).request(LIST)).json();
  const list = Array.isArray(doc) ? doc : Array.isArray(doc?.plugins) ? doc.plugins : []; // lilithd sends a bare array
  return list.filter((p) => PLUGIN_ID.test(p?.id ?? '')).map((p) => ({ id: p.id, label: String(p.label ?? p.id) }));
}

/** `{ schema, values }` for one plugin. */
export async function load(api, plugin) {
  const doc = await (await need(api).request(endpoint(plugin))).json();
  return { schema: doc?.schema, values: doc?.values ?? {} };
}

/** Save the declared, non-secret settings. */
export async function save(api, plugin, fs, values) {
  const init = { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ settings: clean(fs, values) }) };
  await need(api).request(endpoint(plugin), init);
}
