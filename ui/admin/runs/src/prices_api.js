// Prices (A1-08) over plugins/runs/src/{prices,promos,addons}.rs + web_prices.rs (perm runs.manage):
// GET prices -> { promos: [{ id, name, kind, value, run, starts_ms, ends_ms, active }],
//   coupons: [{ id, kind, value, max_uses, stacks, active }] (codes are stored hashed: never listed),
//   addons: [{ id, name, mode, cents, cap, zones: [[zone, cents]], active }] }
// PUT {promos|coupons|addons}/{id}/active { on }; POST promos | coupons | addons -> id.
// Promo kind: fixed = sale price, off = cents off, pct = percent off. Coupon: off | pct.
import { BASE, cents, data, money } from './api.js';

const nat = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const str = (v, n = 80) => (typeof v === 'string' ? v.trim().slice(0, n) : '');
const arr = (v) => (Array.isArray(v) ? v : []);
const okId = (v) => typeof v === 'string' && /^[A-Za-z0-9_-]{1,64}$/.test(v);
const int = (s) => (/^\d{1,9}$/.test(String(s ?? '').trim()) ? Number(String(s).trim()) : NaN);
export const KINDS = [{ value: 'fixed', label: 'Sale price' }, { value: 'off', label: '$ off' }, { value: 'pct', label: '% off' }];
export const CKINDS = KINDS.slice(1);

/** "$120", "$20 off", "15% off" for a rule's kind + value. */
export const worth = (kind, v) => (kind === 'pct' ? `${nat(v)}% off` : kind === 'off' ? `${money(v)} off` : money(v));

export function prices(v) {
  const on = (x) => x?.active === true;
  return {
    promos: arr(v?.promos).filter((p) => okId(p?.id)).map((p) => ({ id: p.id, name: str(p.name) || 'Promo', kind: str(p.kind, 8), value: nat(p.value),
      run: okId(p.run) ? p.run : '', starts: nat(p.starts_ms), ends: nat(p.ends_ms), active: on(p) })),
    coupons: arr(v?.coupons).filter((c) => okId(c?.id)).map((c) => ({ id: c.id, kind: str(c.kind, 8), value: nat(c.value),
      max: Number.isSafeInteger(c.max_uses) ? c.max_uses : null, stacks: c.stacks === true, active: on(c) })),
    addons: arr(v?.addons).filter((a) => okId(a?.id)).map((a) => ({ id: a.id, name: str(a.name) || 'Add-on', mode: str(a.mode, 8), cents: nat(a.cents),
      cap: Number.isSafeInteger(a.cap) ? a.cap : null, zones: arr(a.zones).map((z) => [str(z?.[0], 40), nat(z?.[1])]), active: on(a) })),
  };
}

export const loadPrices = async (api) => prices(data(await api.get(`${BASE}/prices`)));
export const setActive = async (api, kind, id, on) => data(await api.put(`${BASE}/${kind}/${encodeURIComponent(id)}/active`, { on }));

/** Value field -> cents (fixed/off) or a percent 1..100 (pct); NaN when bad. */
const amount = (kind, s) => (kind === 'pct' ? (int(s) >= 1 && int(s) <= 100 ? int(s) : NaN) : cents(s) ?? NaN);

/** New-rule form -> { body } or { err }. `what` = promos | coupons | addons. */
export function checkNew(what, f) {
  const err = {}, body = {};
  if (what !== 'coupons') { body.name = str(f.name); if (!body.name) err.name = 'Give it a name families will see.'; }
  if (what === 'addons') {
    body.mode = 'flat'; body.cents = cents(f.value) ?? NaN; body.zones = [];
    if (Number.isNaN(body.cents)) err.value = 'Type the price, like 15 or 15.50.';
  } else {
    body.kind = f.kind; body.value = amount(f.kind, f.value);
    if (Number.isNaN(body.value)) err.value = f.kind === 'pct' ? 'A percent from 1 to 100.' : 'Type an amount, like 20 or 20.50.';
  }
  if (what === 'coupons') {
    body.code = str(f.code, 64); body.stacks = !!f.stacks;
    if (!/^[A-Za-z0-9-]{4,64}$/.test(body.code)) err.code = 'A code of 4 or more letters, digits or dashes.';
  }
  if (what !== 'promos') {
    const max = String(f.max ?? '').trim() ? int(f.max) : null;
    if (Number.isNaN(max)) err.max = 'Leave empty for no limit, or a whole number.';
    body[what === 'coupons' ? 'max_uses' : 'cap'] = max;
  }
  return Object.keys(err).length ? { err } : { body };
}
export const create = async (api, what, body) => data(await api.post(`${BASE}/${what}`, body));
