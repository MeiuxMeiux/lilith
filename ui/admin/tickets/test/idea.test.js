// DS-61: an idea ticket goes on the roadmap once (one POST, then the ticket refetches and
// shows the link with its votes); bugs show no roadmap control; without triage only a link shows.
import { afterEach, describe, expect, it } from 'vitest';
import { act, mount, pick, q, text } from './helpers.js';
import { B } from './mock.js';

afterEach(() => document.body.replaceChildren());

describe('idea -> roadmap', () => {
  it('Put on roadmap: one POST, then the link shows (private, 0 votes)', async () => {
    const { el, s } = await mount();
    await pick(el, s, 8);
    expect(q(el, '[data-linked]')).toBeNull();
    await act(el, 'roadmap');
    expect(s.lines()).toEqual([`POST ${B}/8/roadmap`, `GET ${B}/8`]);
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[data-linked]').dataset.linked).toBe('rm-8');
    expect(text(el, '[data-rm-public]')).toBe('Private');
    expect(text(el, '[data-rm-votes]')).toBe('0 votes');
    expect(q(el, 'li-button[data-act="roadmap"]')).toBeNull();
  });
  it('bugs carry no roadmap control', async () => {
    const { el, s } = await mount();
    await pick(el, s, 7);
    expect(q(el, '[data-roadmap]')).toBeNull();
  });
  it('without triage: no button; a linked idea still shows its votes', async () => {
    const { el, s } = await mount({ perms: ['tickets.view'] });
    s.db[8].roadmap = { item: 'rm-8', status: 'next', public: true, votes: 3 };
    await pick(el, s, 8);
    expect(q(el, 'li-button[data-act="roadmap"]')).toBeNull();
    expect(text(el, '[data-rm-status]')).toBe('Next');
    expect(text(el, '[data-rm-votes]')).toBe('3 votes');
  });
});
