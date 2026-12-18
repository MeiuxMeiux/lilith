// Pure helpers behind the mailboxes UI: list windowing, local-part rules, attachment
// sizes, remote-image detection and the sandboxed frame's own CSP.
import { describe, expect, it } from 'vitest';
import { localError } from '../src/boxes.js';
import { hasRemote, size, srcdoc } from '../src/frame.js';
import { slice } from '../src/window.js';

describe('pure helpers', () => {
  it('windows a long list and leaves short or unmeasured ones whole', () => {
    expect(slice(1000, 72, 7200, 720)).toEqual({ start: 94, end: 116, top: 94 * 72, bottom: (1000 - 116) * 72 });
    expect(slice(30, 0, 0, 0)).toEqual({ start: 0, end: 30, top: 0, bottom: 0 });
    expect(slice(0, 72, 0, 720)).toEqual({ start: 0, end: 0, top: 0, bottom: 0 });
  });
  it('checks local parts, sizes and remote images', () => {
    expect(localError('booking')).toBe('');
    expect(localError('Bad Name')).toMatch(/lower-case/);
    expect(localError('a..b')).toMatch(/lower-case/);
    expect(size(20480)).toBe('20 KB');
    expect(hasRemote('<img src="https://t.example/p.gif">')).toBe(true);
    expect(hasRemote('<p style="background:url(//t.example/x)">')).toBe(true);
    expect(hasRemote('<img src="data:image/png;base64,AA">')).toBe(false);
    expect(srcdoc('<p>x</p>')).toMatch(/img-src data:;/);
    expect(srcdoc('<p>x</p>', true)).toMatch(/img-src data: https:;/);
  });
});
