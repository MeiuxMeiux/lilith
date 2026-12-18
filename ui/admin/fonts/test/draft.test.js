import { describe, expect, it } from 'vitest';
import { initial } from '../../skins/src/model.js';
import { exportPack, importPack } from '../../skins/src/pack.js';
import { unzip } from '../../skins/src/zip.js';
import { memoryStore } from '../../skins/src/store.js';
import { pack, text, unpack } from '../../skins/src/tar.js';
import { fontFace, fontsOf, openDraft, pickFont, setFont, stack } from '../src/draft.js';

const draft = () => exportPack(initial());
const files = (b) => openDraft(b).files;
const lines = (b, f) => text(files(b)[f]).split('\n');

describe('font roles on a draft', () => {
  it('choosing a face changes only that role token (and its manifest key)', () => {
    const before = draft();
    const after = setFont(before, 'display', 'Playfair Display');
    const css0 = lines(before, 'tokens.css');
    const css1 = lines(after, 'tokens.css');
    const diff = css1.map((l, i) => [css0[i], l]).filter(([a, b]) => a !== b);
    expect(css1.length).toBe(css0.length);
    expect(diff).toEqual([[expect.stringMatching(/--li-font-display:/), `  --li-font-display: ${stack('Playfair Display')};`]]);
    const t0 = lines(before, 'skin.toml');
    const t1 = lines(after, 'skin.toml');
    expect(t1.filter((l, i) => l !== t0[i])).toEqual(['display = "Playfair Display"']);
    expect(fontsOf(after).display).toBe('Playfair Display');
    expect(Object.keys(files(after))).toEqual(Object.keys(files(before)));
  });

  it('rejects unknown roles and faces outside fonts.toml', () => {
    expect(() => setFont(draft(), 'title', 'Inter')).toThrow(/role/);
    expect(() => setFont(draft(), 'body', 'Comic Web')).toThrow(/self-hosted/);
  });

  it('a zip draft stays a zip with its pack.toml; an old ustar draft stays ustar', () => {
    const after = setFont(draft(), 'body', 'Inter');
    expect(text(unzip(after)['pack.toml'])).toMatch(/kind = "skin"/);
    expect(() => importPack(after)).not.toThrow();
    expect(fontsOf(after).body).toBe('Inter');
    const old = pack(files(draft()));
    const next = setFont(old, 'body', 'Inter');
    expect(Object.keys(unpack(next))).toEqual(Object.keys(unpack(old)));
    expect(fontsOf(next).body).toBe('Inter');
  });

  it('pickFont saves a new revision through the SkinStore and never overwrites', async () => {
    const store = memoryStore();
    await store.saveDraft('nocturne', draft());
    const r = await pickFont(store, 'nocturne', 'mono', fontsOf(draft()).mono);
    expect(r.rev).toBe(2);
    expect((await store.list())[0].revs).toBe(2);
    await expect(pickFont(store, 'missing', 'body', 'Inter')).rejects.toThrow(/no draft/);
  });

  it('generated @font-face uses swap and same-origin woff2 only', () => {
    const f = fontFace({ family: 'Inter', file: '/fonts/files/inter-normal.woff2', weight: '100 900' });
    expect(f).toMatch(/font-display:swap/);
    for (const file of ['https://cdn.example/x.woff2', '//cdn.example/x.woff2', '/f/../x.woff2', '/f/x.ttf'])
      expect(() => fontFace({ family: 'Inter', file })).toThrow();
  });
});
