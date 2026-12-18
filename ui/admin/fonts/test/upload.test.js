import { describe, expect, it } from 'vitest';
import { MAX_FONT, checkFont, sniff } from '../src/sniff.js';
import { ENDPOINT, metaErrors, upload } from '../src/upload.js';

const bytes = (...h) => new Uint8Array([...h, ...new Array(60).fill(0)]);
export const WOFF2 = () => new File([bytes(0x77, 0x4f, 0x46, 0x32)], 'face.woff2');
const META = { family: 'Nocturne Sans', licence: 'OFL-1.1', licenceText: 'SIL OFL 1.1, bundled.' };

function mockApi() {
  const calls = [];
  return { calls, request: async (url, init) => (calls.push({ url, init }), new Response('{"id":"f1"}', { status: 202 })) };
}

describe('font upload', () => {
  it('sniffs magic bytes, not names', async () => {
    expect(sniff(bytes(0x4f, 0x54, 0x54, 0x4f))).toBe('otf');
    expect(sniff(bytes(0, 1, 0, 0))).toBe('ttf');
    expect((await checkFont(WOFF2())).kind).toBe('woff2');
    const renamed = new File([bytes(0x89, 0x50, 0x4e, 0x47)], 'logo.woff2', { type: 'font/woff2' });
    expect((await checkFont(renamed)).error).toMatch(/not a woff2, TTF or OTF/);
    const realButOddName = new File([bytes(0x4f, 0x54, 0x54, 0x4f)], 'face.bin');
    expect((await checkFont(realButOddName)).kind).toBe('otf');
  });

  it('rejects an over-cap file and an empty one', async () => {
    const big = new File([new Uint8Array(MAX_FONT + 1)], 'big.ttf');
    expect((await checkFont(big)).error).toMatch(/limit/);
    expect((await checkFont(new File([], 'e.ttf'))).error).toMatch(/empty/);
  });

  it('licence is required; nothing is posted while a field is wrong', async () => {
    expect(metaErrors({ ...META, licenceText: '  ' }).licenceText).toMatch(/required/);
    expect(metaErrors({ ...META, licence: '' }).licence).toBeTruthy();
    const api = mockApi();
    const r = await upload(api, WOFF2(), { ...META, licenceText: '' });
    expect(r.errors.licenceText).toBeTruthy();
    expect(api.calls).toEqual([]);
  });

  it('posts multipart to the mocked endpoint with the sniffed kind', async () => {
    const api = mockApi();
    const r = await upload(api, WOFF2(), META);
    expect(r).toEqual({ ok: true, result: { id: 'f1' } });
    const { url, init } = api.calls[0];
    expect([url, init.method]).toEqual([ENDPOINT, 'POST']);
    expect(init.body.get('kind')).toBe('woff2');
    expect(init.body.get('licence')).toBe('OFL-1.1');
    expect(init.body.get('file').name).toBe('face.woff2');
  });
});
