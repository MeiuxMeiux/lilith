import { afterEach, describe, expect, it } from 'vitest';
import '../src/profile.js';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, pick, q, qa, wait } from './helpers.js';
import { KID, profileServer } from './profile_mock.js';
import { notes, profile } from '../src/profile_api.js';

afterEach(() => cleanup());
async function mount(opts = {}) {
  const s = profileServer(opts);
  const shown = [];
  const el = Object.assign(document.createElement('li-admin-profile'), { kind: 'kid', pid: 'k1', api: s.api, show: (u) => shown.push(u) });
  document.body.append(el);
  await wait();
  return { el, s, shown };
}
const text = (el, sel) => q(el, sel)?.textContent.trim() ?? '';
const view = (el, v) => pick(q(el, '[data-field="view"]'), v);
const file = (name, size, type) => new File([new Uint8Array(size)], name, { type });

describe('profile model', () => {
  it('cleans the profile: junk rows and tags dropped, pinned notes first, newest first', () => {
    const p = profile(KID());
    expect(p.tags).toEqual(['early pickup']);
    expect(p.notes.map((n) => n.id)).toEqual(['n2', 'n1']);
    expect(p.timeline.map((e) => e.type)).toEqual(['payment', 'booking', 'incident']);
    expect(() => profile({ id: 'x', kind: 'parent' })).toThrow(/malformed/);
    expect(notes([{ id: 'a', at: '1', pinned: false }, { id: 'b', at: '2' }]).map((n) => n.id)).toEqual(['b', 'a']);
  });
});

describe('li-admin-profile', () => {
  it('loads a kid profile (one logged view): name, guardian, consent, tags, pinned note on top', async () => {
    const { el, s } = await mount();
    expect(s.log).toEqual(['view']);
    expect(s.calls[0].path).toBe('/p/household/api/admin/profiles/kid/k1');
    expect(text(el, 'h2')).toBe('Wren');
    expect(text(el, '[data-consent]')).toMatch(/No photo consent/);
    expect(q(el, '[data-field="tags"]').value).toEqual(['early pickup']);
    expect(qa(el, '[data-note]').map((n) => n.dataset.note)).toEqual(['n2', 'n1']);
    expect(q(el, '[data-note="n2"] [data-pinned]')).not.toBeNull();
  });

  it('adds a pinned note with CSRF, pins and unpins, refuses an empty note', async () => {
    const { el, s } = await mount();
    await act(el, 'note-add');
    expect(text(el, '[data-notes-err]')).toMatch(/Write the note/);
    await pick(q(el, '[data-field="note"]'), 'Allergic to bees, epipen with staff');
    q(el, '[data-field="note-pin"]').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { pressed: true } }));
    await act(el, 'note-add');
    const post = s.calls.find((c) => c.method === 'POST');
    expect(post.body).toEqual({ body: 'Allergic to bees, epipen with staff', pinned: true });
    expect(post.headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(qa(el, '[data-note]')[0].textContent).toMatch(/bees/);
    expect(q(el, '[data-field="note"]').value).toBe('');
    await act(el, 'pin', '[data-note="n1"]');
    expect(s.calls.at(-1).body).toEqual({ pinned: true });
    await act(el, 'pin', '[data-note="n2"]');
    expect(qa(el, '[data-note]').at(-1).dataset.note).toBe('n2');
  });

  it('tags: picking and adding a new tag PUTs the cleaned list', async () => {
    const { el, s } = await mount();
    await pick(q(el, '[data-field="tags"]'), ['early pickup', 'sibling']);
    expect(s.calls.at(-1).body).toEqual({ tags: ['early pickup', 'sibling'] });
    await pick(q(el, '[data-field="tag-new"]'), '  Late   Arrival ');
    await act(el, 'tag-add');
    expect(s.calls.at(-1).body.tags).toContain('late arrival');
    expect(q(el, '[data-field="tags"]').options.map((o) => o.value ?? o)).toContain('late arrival');
  });

  it('files: drop uploads multipart, kid photo refused without consent, open is logged and shown', async () => {
    const { el, s, shown } = await mount();
    await view(el, 'files');
    const drop = q(el, 'li-file-drop');
    expect(drop.accept).toMatch(/pdf/);
    drop.dispatchEvent(new CustomEvent('files', { detail: { files: [file('id-card.png', 2048, 'image/png')], rejected: [{ name: 'x.exe', reason: 'type not allowed' }] } }));
    await wait();
    const up = s.calls.find((c) => c.form);
    expect(up.form.get('kind')).toBe('doc');
    expect(qa(el, '[data-file]').map((f) => f.dataset.file)).toContain('f9');
    expect(text(el, '[data-files-err]')).toMatch(/x\.exe: type not allowed/);
    await pick(q(el, '[data-field="file-kind"]'), 'photo');
    drop.dispatchEvent(new CustomEvent('files', { detail: { files: [file('face.jpg', 10, 'image/jpeg')], rejected: [] } }));
    await wait();
    expect(text(el, '[data-files-err]')).toMatch(/consent/);
    expect(s.calls.filter((c) => c.form)).toHaveLength(1);
    await act(el, 'open', '[data-file="f1"]');
    expect(s.log).toContain('open f1');
    expect(shown).toEqual(['/p/household/files/f1?t=short']);
  });

  it('timeline filters by event type; audit lists who viewed or changed what', async () => {
    const { el } = await mount();
    await view(el, 'timeline');
    expect(qa(el, '[data-event]')).toHaveLength(3);
    await pick(q(el, '[data-field="types"]'), ['incident']);
    expect(qa(el, '[data-event]').map((e) => e.dataset.event)).toEqual(['incident']);
    await view(el, 'audit');
    expect(qa(el, '[data-viewer]')).toHaveLength(2);
    expect(text(el, '[data-viewer="1"]')).toMatch(/Ash.*added note/);
    expect(q(el, '[data-viewer="1"] [data-change]')).not.toBeNull();
  });

  it('guardian link opens the guardian profile; denied shows a plain message', async () => {
    const { el, s } = await mount();
    s.data = { ...KID(), id: 'g1', kind: 'guardian', name: 'Morgan Vale', guardian: null };
    await act(el, 'guardian');
    expect(s.calls.at(-1).path).toBe('/p/household/api/admin/profiles/guardian/g1');
    expect(text(el, 'h2')).toBe('Morgan Vale');
    expect(q(el, '[data-consent]')).toBeNull();
    const d = await mount({ status: 403 });
    expect(text(d.el, '[data-state="denied"]')).toMatch(/permission/);
  });
});
