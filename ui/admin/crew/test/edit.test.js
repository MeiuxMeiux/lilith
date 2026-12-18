import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { check, rules } from '../src/edit.js';
import { act, fire, mount, q, qa } from './helpers.js';
import { RULES } from './mock_edit.js';

afterEach(() => cleanup());
const M1 = '[data-member="m1"]';
const view = async (el, v) => fire(q(el, '[data-field="view"]'), { value: v });

describe('li-admin-crew edit + archive (A2-07)', () => {
  it('edits name, phone and tier with the CSRF header', async () => {
    const { el, s } = await mount();
    await act(el, 'edit', M1);
    await fire(q(el, `${M1} [data-field="edit-name"]`), { value: ' Bo Reed-Ames ' });
    await fire(q(el, `${M1} [data-field="edit-phone"]`), { value: '555-0199' });
    await fire(q(el, `${M1} [data-field="edit-tier"]`), { value: 'junior' });
    await act(el, 'save-edit', M1);
    const c = s.calls.find((x) => x.path === '/p/crew/api/members/m1');
    expect(c.body).toEqual({ name: 'Bo Reed-Ames', tier: 'junior', phone: '555-0199' });
    expect(c.headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, `${M1} h3`).textContent).toBe('Bo Reed-Ames');
  });

  it('archiving someone on a future trip warns with the trip and seats over; restore brings them back', async () => {
    const { el } = await mount();
    await act(el, 'archive', M1);
    expect(q(el, `${M1} [data-archived]`)).not.toBeNull();
    const r = q(el, `${M1} [data-edit-result]`);
    expect(r.className).toBe('err');
    expect(r.textContent).toMatch(/Bo Reed archived: not assigned or counted\. Still on Nocturne run 1 \(2026-12-13\): 4 booked over the crew limit, nothing cancelled/);
    expect(q(el, `${M1} li-button[data-act="edit"]`)).toBeNull();
    await view(el, 'runs');
    const opts = qa(el, '[data-run="n2"] [data-field="member"] li-option').map((o) => o.getAttribute('value'));
    expect(opts).not.toContain('m1');
    await view(el, 'roster');
    await act(el, 'restore', M1);
    expect(q(el, `${M1} [data-archived]`)).toBeNull();
  });
});

describe('li-admin-crew rules (A2-07)', () => {
  it('loads, changes every rule and saves the whole document', async () => {
    const { el, s } = await mount();
    await view(el, 'rules');
    expect(q(el, '[data-field="ratio"]').value).toBe('8');
    await fire(q(el, '[data-field="ratio"]'), { value: '6' });
    await fire(q(el, '[data-field="min_adults"]'), { value: '1' });
    await fire(q(el, '[data-field="tier_adult"]'), { value: 'Chaperone' });
    await fire(q(el, '[data-kind="1"] [data-field="required"]'), { checked: true });
    await act(el, 'add-kind');
    await fire(q(el, '[data-kind="2"] [data-field="kind"]'), { value: 'driver_cdl' });
    await fire(q(el, '[data-kind="2"] [data-field="label"]'), { value: 'Bus licence' });
    await fire(q(el, '[data-field="roles"]'), { value: 'lead, crew, driver' });
    await act(el, 'save-rules');
    const c = s.calls.find((x) => x.method === 'PUT');
    expect(c.body).toEqual({ ...RULES(), ratio: 6, min_adults: 1, tier_adult: 'Chaperone', kinds: [...RULES().kinds, { kind: 'driver_cdl', label: 'Bus licence' }], required: ['background', 'cpr'], roles: ['lead', 'crew', 'driver'] });
    expect(q(el, '[data-rules-result]').textContent).toMatch(/Rules saved/);
  });

  it('refuses bad rules before sending, and says so when the server refuses', async () => {
    const { el, s } = await mount();
    await view(el, 'rules');
    await fire(q(el, '[data-field="ratio"]'), { value: '0' });
    await act(el, 'save-rules');
    expect(q(el, '[data-rules-result]').textContent).toBe('Kids per adult must be a whole number from 1 to 50.');
    expect(s.calls.some((x) => x.method === 'PUT')).toBe(false);
    const base = rules(RULES());
    expect(check({ ...base, roles: ' ' }).error).toMatch(/roles/);
    expect(check({ ...base, kinds: [...base.kinds, { kind: 'cpr', label: 'Again', required: false }] }).error).toBe('Two certificates share a code.');
    expect(check({ ...base, tier_junior: 'a:b' }).error).toMatch(/tiers a name/);
    expect(check({ ...base, kinds: [{ kind: 'Bad Code', label: 'x' }] }).error).toMatch(/codes/);
    expect(check(base).doc.ratio).toBe(8);
  });
});
