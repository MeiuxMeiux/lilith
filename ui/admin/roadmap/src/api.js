// Ideas board endpoints (DS-61, lilithd staff API, signed in). Calls go through the shell's
// client `.api` (CSRF header on writes).
// GET  /items -> {voting, manage, items: [{id, title, status, public, tags, votes, mine}]}
// POST /items/{id}/vote -> {item, votes, mine, cast}; 409 voting_off, 404 no_item, 429 rate_limited
// PUT  /items/{id}/public {public} -> {item, public} (roadmap.manage)
// PUT  /voting {on} -> {on} (roadmap.manage)
export const BASE = '/admin/api/roadmap';
const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const list = (v) => (Array.isArray(v) ? v : []);
const seg = (id) => encodeURIComponent(str(id));

export function need(api) {
  if (!api?.get || !api?.post || !api?.put) throw new Error('The admin connection is not ready, so ideas cannot load.');
  return api;
}

const item = (i) => ({
  id: str(i?.id),
  title: str(i?.title),
  status: str(i?.status),
  public: i?.public === true,
  tags: list(i?.tags).map(str),
  votes: int(i?.votes),
  mine: i?.mine === true,
});

export async function board(api) {
  const d = await need(api).get(`${BASE}/items`);
  return { voting: d?.voting === true, manage: d?.manage === true, items: list(d?.items).map(item) };
}

export async function vote(api, id) {
  const d = await need(api).post(`${BASE}/items/${seg(id)}/vote`, {});
  return { votes: int(d?.votes), mine: d?.mine === true };
}

export const publish = (api, id, on) => need(api).put(`${BASE}/items/${seg(id)}/public`, { public: on === true });
export const setVoting = (api, on) => need(api).put(`${BASE}/voting`, { on: on === true });

/** Plain words for a refusal. */
export function why(e) {
  const code = e?.body?.error;
  if (code === 'voting_off') return 'Voting is off right now.';
  if (code === 'rate_limited') return 'That is a lot of votes at once. Try again in a minute.';
  if (code === 'no_item') return 'That idea is not open for votes.';
  if (code === 'roadmap_off') return 'The ideas board is turned off.';
  if (code === 'forbidden') return 'Your account cannot do that.';
  return e?.message || 'The request failed.';
}
