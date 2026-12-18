import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, key } from '../../../kit/test/helpers.js';
import { grantText, grants, wide } from '../src/grants.js';
import { button, card, click, flip, mount, status } from './helpers.js';

afterEach(() => (cleanup(), localStorage.clear(), sessionStorage.clear()));
const puts = (s) => s.calls.filter((c) => c.method === 'PUT');
const VOTE = { id: 'nocturne_mail.vote', default_roles: ['member', 'admin', 'nocturne_guest'] };
const MANAGE = { id: 'nocturne_mail.manage', default_roles: [] };

describe('P11 grant preview', () => {
  it('reads grants, words them and finds the roles past admin', () => {
    const p = { permissions: [VOTE, MANAGE, { id: '' }, null] };
    expect(grants(p).map((g) => g.id)).toEqual(['nocturne_mail.vote', 'nocturne_mail.manage']);
    expect(grantText(grants(p)[0])).toBe('nocturne_mail.vote: given to member, admin, nocturne_guest when it is turned on.');
    expect(grantText(grants(p)[1])).toBe('nocturne_mail.manage: nobody gets it until an owner grants it.');
    expect(wide(p)).toEqual(['member', 'nocturne_guest']);
    expect(wide({ permissions: [{ id: 'x.y', default_roles: ['admin'] }] })).toEqual([]);
    expect(grants({ permissions: 'nope' })).toEqual([]);
  });

  it('the card lists grants and asks before a grant reaches past admin', async () => {
    const { el, s } = await mount((x) => ((x.stepped = true), (x.plugins[1].permissions = [VOTE, MANAGE])));
    const mail = card(el, 'nocturne-mail');
    expect([...mail.querySelectorAll('[data-grant]')].map((li) => li.dataset.grant)).toEqual(['nocturne_mail.vote', 'nocturne_mail.manage']);
    await flip(mail);
    expect(puts(s)).toHaveLength(0);
    const box = mail.querySelector('.confirm');
    expect(box.textContent).toMatch(/Enable Guest mail\?/);
    expect(box.querySelector('[data-reach]').textContent).toMatch(/gives member, nocturne_guest the permissions listed above/);
    await key(box, 'Escape');
    expect(status(mail)).toBe('Guest mail stays off.');
    await flip(mail);
    await click(button(mail, 'confirm'));
    expect(puts(s).map((c) => c.body)).toEqual([{ enabled: true }]);
    expect(s.plugins[1].enabled).toBe(true);
  });

  it('admin-only grants are listed but do not ask', async () => {
    const admin = { id: 'nocturne_mail.send', default_roles: ['admin'] };
    const { el, s } = await mount((x) => ((x.stepped = true), (x.plugins[1].permissions = [admin])));
    const mail = card(el, 'nocturne-mail');
    expect(mail.querySelector('[data-grant]').textContent).toBe('nocturne_mail.send: given to admin when it is turned on.');
    await flip(mail);
    expect(mail.querySelector('.confirm')).toBeNull();
    expect(puts(s)).toHaveLength(1);
  });
});
