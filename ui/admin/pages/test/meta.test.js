// Create a page and rename it (W7-04c) against the mock W7-04a server: exact POST/PUT
// bodies, the new page selected in the tree, 409 slug_taken beside the slug field, the
// client-side slug check (no / or spaces) and a server refusal still shown.
import { afterEach, describe, expect, it } from 'vitest';
import { act, change, mount, pick, q, qa, text, type } from './helpers.js';
import { B } from './mock.js';

afterEach(() => document.body.replaceChildren());
const field = (el, form, f) => q(el, `[data-meta="${form}"] li-input[data-field="${f}"]`);
async function fill(el, form, title, slug) {
  if (title !== null) await type(field(el, form, 'title'), title);
  await type(field(el, form, 'slug'), slug);
}
const TAKEN = 'Another page here already uses this slug. Pick a different one.';

describe('create', () => {
  it('sends the exact body, then selects the new draft in the tree', async () => {
    const { el, s } = await mount();
    await fill(el, 'create', 'Night radio', 'night-radio');
    await act(el, 'create', '[data-meta="create"]');
    expect(s.lines()).toEqual([`POST ${B}`, `GET ${B}/9`, `GET ${B}/9/history`]);
    expect(s.calls[0].body).toEqual({ parent: '', slug: 'night-radio', title: 'Night radio' });
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(qa(el, '[data-depth="0"] > li').map((n) => n.dataset.node)).toEqual(['1', '2', '9']);
    expect(q(el, '[data-node="9"] li-button[data-act="open"]').pressed).toBe(true);
    expect(text(el, '[data-node="9"] [data-chip]')).toBe('Draft');
    expect(q(el, '[data-page="9"]')).not.toBeNull();
    expect(text(el, '[data-result]')).toBe('Created draft page /night-radio.');
    expect(field(el, 'create', 'slug').value).toBe('');
  });

  it('inside the selected page: parent id sent, branch opened with the new row', async () => {
    const { el, s } = await mount();
    await pick(el, s, 2);
    await change(q(el, '[data-meta="create"] li-switch[data-field="inside"]'), { checked: true });
    await fill(el, 'create', 'Crew', 'crew');
    await act(el, 'create', '[data-meta="create"]');
    expect(s.calls[0].body).toEqual({ parent: '2', slug: 'crew', title: 'Crew' });
    expect(s.lines()).toEqual([`POST ${B}`, `GET ${B}?parent=2`, `GET ${B}/9`, `GET ${B}/9/history`]);
    expect(qa(el, '[data-depth="1"] [data-node]').map((n) => n.dataset.node)).toEqual(['3', '4', '9']);
    expect(q(el, '[data-page="9"]')).not.toBeNull();
  });

  it('the post switch sends kind post; the new post opens with its Post details', async () => {
    const { el, s } = await mount();
    expect(text(el, '[data-meta="create"] li-button[data-act="create"]')).toBe('Create draft page');
    await change(q(el, '[data-meta="create"] li-switch[data-field="post"]'), { checked: true });
    expect(text(el, '[data-meta="create"] li-button[data-act="create"]')).toBe('Create draft post');
    await fill(el, 'create', 'Moth hour', 'moth-hour');
    await act(el, 'create', '[data-meta="create"]');
    expect(s.calls[0].body).toEqual({ parent: '', slug: 'moth-hour', title: 'Moth hour', kind: 'post' });
    expect(s.lines()).toContain(`GET ${B}/9/post`);
    expect(text(el, '[data-result]')).toBe('Created draft post /moth-hour.');
    expect(q(el, '[data-meta="create"] li-switch[data-field="post"]').checked).toBe(false);
  });

  it('409 slug_taken shows inline on the slug field; the tree is unchanged', async () => {
    const { el, s } = await mount();
    await fill(el, 'create', 'Home again', 'home');
    await act(el, 'create', '[data-meta="create"]');
    expect(s.lines()).toEqual([`POST ${B}`]);
    expect(field(el, 'create', 'slug').error).toBe(TAKEN);
    expect(q(el, '[data-err="meta"]')).toBeNull();
    expect(q(el, '[data-node="9"]')).toBeNull();
  });

  it('the slug refuses / and spaces client-side (no call); a server refusal still shows', async () => {
    const { el, s } = await mount();
    await fill(el, 'create', 'Radio', 'night/radio');
    expect(field(el, 'create', 'slug').error).toMatch(/cannot contain \//);
    await act(el, 'create', '[data-meta="create"]');
    await fill(el, 'create', null, 'night radio');
    await act(el, 'create', '[data-meta="create"]');
    expect(field(el, 'create', 'slug').error).toMatch(/cannot contain spaces/);
    expect(s.lines()).toEqual([]);
    await fill(el, 'create', null, 'night.radio');
    await act(el, 'create', '[data-meta="create"]');
    expect(s.lines()).toEqual([`POST ${B}`]);
    expect(field(el, 'create', 'slug').error).toBe('A slug uses letters, numbers, - and _ only (up to 96).');
  });

  it('a blank title is refused before any call', async () => {
    const { el, s } = await mount();
    await fill(el, 'create', '  ', 'blank');
    await act(el, 'create', '[data-meta="create"]');
    expect(s.lines()).toEqual([]);
    expect(field(el, 'create', 'title').error).toBe('A title is required.');
  });
});

describe('rename', () => {
  it('PUT meta with the changed fields; the tree row and heading follow', async () => {
    const { el, s } = await mount();
    await pick(el, s, 2);
    expect(field(el, 'rename', 'slug').value).toBe('about');
    await fill(el, 'rename', 'About us', 'about-us');
    await act(el, 'rename', '[data-meta="rename"]');
    expect(s.lines()).toEqual([`PUT ${B}/2/meta`]);
    expect(s.calls[0].body).toEqual({ title: 'About us', slug: 'about-us' });
    expect(text(el, '[data-node="2"] li-button[data-act="open"]')).toBe('About us');
    expect(text(el, '[data-page] h3.name')).toBe('About us /about-us');
    expect(text(el, '[data-result]')).toBe('Title and slug saved.');
  });

  it('only the title changed = only the title sent; nothing changed = no call', async () => {
    const { el, s } = await mount();
    await pick(el, s, 2);
    await act(el, 'rename', '[data-meta="rename"]');
    expect(s.lines()).toEqual([]);
    expect(text(el, '[data-err="meta"]')).toBe('Nothing changed.');
    await type(field(el, 'rename', 'title'), 'Night crew');
    await act(el, 'rename', '[data-meta="rename"]');
    expect(s.calls.map((c) => c.body)).toEqual([{ title: 'Night crew' }]);
  });

  it('a taken slug on rename is shown on its slug field', async () => {
    const { el, s } = await mount();
    await pick(el, s, 2);
    await fill(el, 'rename', null, 'home');
    await act(el, 'rename', '[data-meta="rename"]');
    expect(s.lines()).toEqual([`PUT ${B}/2/meta`]);
    expect(field(el, 'rename', 'slug').error).toBe(TAKEN);
    expect(text(el, '[data-node="2"] li-button[data-act="open"]')).toBe('About Nocturne');
  });
});
