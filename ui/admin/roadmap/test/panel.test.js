// li-roadmap: members see public ideas and vote once while voting is on; managers see
// private ideas, flip the voting switch and publish; refusals read in plain words.
import { describe, expect, it } from 'vitest';
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
const q = (el, sel) => el.shadowRoot.querySelector(sel);
const all = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
const text = (el, sel) => q(el, sel)?.textContent.trim() ?? '';

async function mount(opts) {
  const s = server(opts);
  const el = document.createElement('li-roadmap');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}

describe('li-roadmap', () => {
  it('voting off: public ideas with counts, no vote button, no manager switch', async () => {
    const { el } = await mount();
    expect(all(el, '[data-item]').length).toBe(1);
    expect(text(el, '[data-votes]')).toBe('2 votes');
    expect(q(el, '[data-act="vote"]')).toBeNull();
    expect(q(el, '[data-voting]')).toBeNull();
    expect(el.shadowRoot.querySelector('input, select')).toBeNull();
  });

  it('voting on: one press casts the vote, then the button stays pressed', async () => {
    const { el, s } = await mount({ voting: true });
    q(el, '[data-act="vote"]').click();
    await wait();
    expect(s.lines()).toContain('POST /admin/api/roadmap/items/nocturne-queue/vote');
    expect(text(el, '[data-votes]')).toBe('3 votes');
    const b = q(el, '[data-act="vote"]');
    expect(b.textContent.trim()).toBe('Voted');
    expect(b.disabled).toBe(true);
    expect(text(el, '[data-result]')).toContain('Vote counted');
  });

  it('managers see private ideas, switch voting on and publish', async () => {
    const { el, s } = await mount({ manage: true });
    expect(all(el, '[data-item]').length).toBe(2);
    expect(q(el, '[data-private]')).not.toBeNull();
    q(el, '[data-voting]').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { checked: true } }));
    await wait();
    expect(s.voting).toBe(true);
    expect(text(el, '[data-result]')).toBe('Voting is on.');
    const pub = q(el, '[data-item="nocturne-notes"] [data-public]');
    pub.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { checked: true } }));
    await wait();
    expect(s.items[1].public).toBe(true);
    expect(q(el, '[data-private]')).toBeNull();
  });

  it('a refusal reads in plain words', async () => {
    const { el, s } = await mount({ voting: true });
    s.voting = false;
    q(el, '[data-act="vote"]').click();
    await wait();
    expect(text(el, '[data-result]')).toBe('Voting is off right now.');
  });
});
