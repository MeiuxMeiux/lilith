// Coin admin endpoints (plugins/coin routes.rs; mocked in tests). Every call goes through
// the shell's client `.api` (CSRF header on POST). Writes need a fresh passkey: a 403
// step_up runs the injected `stepUp()` and retries once.
// GET  /p/coin/admin                         -> { coins: [Coin + has_token, shown, history] }
// POST /p/coin/admin/coins {Coin}            -> { ok, coin }          (coin.manage)
// POST /p/coin/admin/coins/{slug}/repoint {destination} -> { ok, old, destination }
export const BASE = '/p/coin/admin';
const str = (v) => (typeof v === 'string' ? v : '');

/** One coin as the panel edits it (the token is a vault NAME or null, never a value). */
export function shape(c) {
  return {
    slug: str(c?.slug), label: str(c?.label), link: str(c?.link), provider: str(c?.provider),
    key_id: Number.isSafeInteger(c?.key_id) ? c.key_id : 0, key_slug: str(c?.key_slug),
    token: typeof c?.token === 'string' ? c.token : null, front: c?.front ?? null, back: c?.back ?? null,
    destination: str(c?.destination), shown: c?.shown !== false, has_token: c?.has_token === true,
  };
}

/** What `set` takes: the stored settings only. */
const body = (c) => {
  const { link, has_token, ...rest } = c; // eslint-disable-line no-unused-vars
  return rest;
};

/** Every coin, by slug. */
export async function overview(api) {
  const v = await api.get(BASE);
  return (Array.isArray(v?.coins) ? v.coins : []).map(shape).filter((c) => c.slug);
}

export const needsStepUp = (e) => e?.status === 403 && e?.body?.error === 'step_up';
const cancelled = () => Object.assign(new Error('Passkey confirmation was cancelled, so nothing changed.'), { kind: 'step_up_cancelled' });

async function stepped(go, stepUp) {
  try {
    return await go();
  } catch (e) {
    if (!needsStepUp(e)) throw e;
    if (!(await stepUp())) throw cancelled();
    return go();
  }
}

/** Save one coin's settings (show/hide, destination of a show-only coin, a new coin). */
export async function save(api, c, stepUp) {
  const v = await stepped(() => api.post(`${BASE}/coins`, body(c)), stepUp);
  return { ...c, link: str(v?.coin?.link) || c.link };
}

/** Repoint a coin with a token through its provider; resolves to the confirmed destination. */
export const repoint = async (api, slug, destination, stepUp) => str((await stepped(() => api.post(`/p/coin/admin/coins/${encodeURIComponent(slug)}/repoint`, { destination }), stepUp))?.destination);

/** Why a call failed, in plain words. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  const err = e?.body?.error;
  if (e?.status === 401 || (e?.status === 403 && err !== 'step_up')) return 'Only the owner can change coins.';
  if (e?.status === 409) return 'This coin has no provider token, so it cannot be repointed.';
  if (e?.status === 502) return 'The coin provider could not be reached; nothing changed.';
  if (e?.status === 400) return `The server refused that value${typeof err === 'string' ? ` (${err})` : ''}.`;
  return e?.message || 'The request failed.';
}
