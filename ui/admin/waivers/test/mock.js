// Mock waivers admin server (fixture product "Nocturne"), shaped like the DD-04 contract.
// Requests go through the shell's real admin client (real CSRF header). Publish answers
// 403 step_up until a step-up succeeds; drafts append a version (insert-only).
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const FIX = () => ({
  docs: [{
    id: 'd1', slug: 'nocturne-run', title: 'Nocturne run release',
    versions: [
      { n: 1, sha256: 'a1'.repeat(32), body_md: 'Runs are at night.\nBring a lamp.', published_at: '2026-10-01T00:00:00Z', valid_days: 365 },
      { n: 2, sha256: 'b2'.repeat(32), body_md: 'Runs are at night.\nBring a headlamp.\n[initials] Staff may call for help.', published_at: null, valid_days: null, season_end: '2027-03-31' },
    ],
  }],
});
export const ROWS = [
  { id: 's1', dependent: 'k1', signer: 'Morgan Vale', version: 1, signed_at: '2026-10-02T10:00:00Z', expires_at: '2027-10-02T00:00:00Z' },
  { id: 's2', dependent: 'k2', signer: 'Morgan Vale', version: 1, signed_at: '2026-10-03T10:00:00Z', expires_at: '2026-12-20T00:00:00Z', revoked: true },
];

export const KIDS = { rows: [{ id: 'g1', guardian: 'Morgan Vale', kids: [{ id: 'k1', name: 'Wren' }, { id: 'k2', name: 'Ash <b>x</b>' }] }] };

// families: 200 = kid names, else that status on the household list; chain: true | false | 403
export function server({ data = FIX(), status = 200, stepped = false, families = 200, chain = true } = {}) {
  const s = { calls: [], steppedUp: stepped, published: [], drafts: [], revoked: [], created: [] };
  const rows = ROWS.map((r) => ({ ...r }));
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ path: u.pathname, q: Object.fromEntries(u.searchParams), method, body, headers: new Headers(init.headers) });
    if (status !== 200) return json({ error: 'forbidden' }, status);
    if (u.pathname === '/p/household/api/admin/households') return families === 200 ? json(KIDS) : json({ error: 'forbidden' }, families);
    if (u.pathname === '/p/waivers/api/chain') return chain === 403 ? json({ error: 'forbidden' }, 403) : json({ ok: chain, broken_seq: chain ? null : 7 });
    const rv = /^\/p\/waivers\/api\/signatures\/([\w-]+)\/revoke$/.exec(u.pathname);
    if (method === 'POST' && rv) {
      const r = rows.find((x) => x.id === rv[1]);
      if (!r) return json({ ok: false, error: 'unknown' }, 404);
      if (r.revoked) return json({ ok: false, error: 'revoked' }, 409);
      return s.revoked.push({ id: r.id, reason: body.reason }), (r.revoked = true), json({ ok: true });
    }
    if (method === 'POST' && u.pathname === '/p/waivers/api/docs') {
      if (data.docs.some((d) => d.slug === body.slug)) return json({ ok: false, error: 'exists' }, 409);
      s.created.push(body);
      data.docs.push({ id: `d${data.docs.length + 9}`, slug: body.slug, title: body.title, versions: [] });
      return json({ ok: true, id: 'd9' });
    }
    const p = u.pathname.replace('/p/waivers/api/admin', '');
    if (method === 'GET' && p === '/docs') return json(data);
    if (method === 'GET' && p === '/signatures') return json({ rows: rows.filter((r) => r.dependent.toLowerCase().includes((u.searchParams.get('q') || '').toLowerCase())) });
    const doc = data.docs[0];
    if (method === 'POST' && p === '/docs/d1/versions') {
      const n = doc.versions.length + 1;
      doc.versions.push({ n, sha256: 'c3'.repeat(32), body_md: body.body_md, published_at: null, valid_days: body.valid_days ?? null, season_end: body.season_end ?? null });
      s.drafts.push(body);
      return json({ n });
    }
    const m = /^\/docs\/d1\/versions\/(\d+)\/publish$/.exec(p);
    if (method === 'POST' && m) {
      if (!s.steppedUp) return json({ ok: false, error: 'step_up' }, 403);
      s.published.push(+m[1]);
      doc.versions.find((v) => v.n === +m[1]).published_at = '2026-12-08T00:00:00Z';
      return json({ ok: true });
    }
    return json({}, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
