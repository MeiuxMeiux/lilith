import { describe, expect, it } from 'vitest';
import { docs, needsStepUp, why } from '../src/api.js';

// DD-04 routes_admin.rs shapes: { ok:false, error } bodies, ISO stamps, YYYY-MM-DD season end.
const http = (status, error) => ({ kind: 'http', status, body: { ok: false, error }, message: `Request failed (${status}).` });

describe('waivers api (DD-04 contract)', () => {
  it('maps the server error words to plain sentences', () => {
    expect(why(http(422, 'bad_expiry'))).toBe('The server refused that change.');
    expect(why(http(404, 'unknown'))).toMatch(/no longer exists/);
    expect(why(http(409, 'exists'))).toMatch(/Someone else changed/);
    expect(why(http(403, 'forbidden'))).toMatch(/waivers permission/);
    expect(needsStepUp(http(403, 'step_up'))).toBe(true);
  });

  it('reads the real docs payload (require_latest, ISO publish, null version fields)', () => {
    const [d] = docs({ docs: [{ id: 'd1', slug: 'night-run', title: 'Nocturne run', require_latest: true,
      versions: [{ n: 1, sha256: 'a'.repeat(64), body_md: 'x', published_at: '2027-01-02T03:04:05Z', valid_days: 365, season_end: null },
        { n: 2, sha256: 'b'.repeat(64), body_md: 'y', published_at: null, valid_days: null, season_end: '2027-03-31' }] }] });
    expect(d.versions.map((v) => [v.n, v.published, v.days, v.seasonEnd])).toEqual([[2, '', 0, '2027-03-31'], [1, '2027-01-02T03:04:05Z', 365, '']]);
  });
});
