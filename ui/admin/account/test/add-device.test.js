// W3-03b add-device panel (QR drawn natively from the server SVG, copy, 10-minute
// countdown, gone at 0), established_by in the devices list, and the recovery kit.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { buttons, click, mount, screen } from './helpers.js';
import { QR_SVG } from './mock.js';
import { clock, established, kitText, qrParts, secondsLeft } from '../src/link.js';

afterEach(() => (cleanup(), vi.restoreAllMocks(), vi.unstubAllGlobals()));
const panel = (root) => root.querySelector('li-account-add-device')?.shadowRoot;

async function open() {
  const writeText = vi.fn(async () => {});
  vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
  const m = await mount((s) => s.devices.push({ id: 'd2', label: 'Spare key', created_at: '2026-11-02T00:00:00Z', established_by: 'recovery:01JRSET' }));
  const root = screen(m.el, 'devices');
  await click(buttons(root, /Link for another device/)[0]);
  await vi.waitFor(() => expect(panel(root)).toBeTruthy());
  return { ...m, root, writeText };
}

describe('li-account-add-device', () => {
  it('draws the QR natively from viewBox + path only, never the server markup', async () => {
    const { root } = await open();
    const svg = panel(root).querySelector('.qr svg');
    expect(svg.getAttribute('viewBox')).toBe('0 0 29 29');
    expect(svg.getAttribute('aria-label')).toMatch(/QR code/);
    expect(svg.querySelector('path').getAttribute('d')).toBe('M4 4h7v1h-7zM4 5h1v1h-1z');
    expect(svg.querySelector('path').getAttribute('fill')).toBe('currentColor');
    expect(panel(root).querySelector('script')).toBeNull();
    expect(panel(root).innerHTML).not.toMatch(/alert|xmlns/);
  });

  it('copy link, then a countdown from 10:00 that drops the link at 0', async () => {
    const { root, writeText } = await open();
    expect(panel(root).querySelector('.clock').textContent).toMatch(/^(10:00|9:5\d)$/);
    await click(buttons(panel(root), /Copy link/)[0]);
    expect(writeText).toHaveBeenCalledWith(expect.stringMatching(/\/admin\/add-device#link-token-abc$/));
    expect(panel(root).querySelector('[role=status]').textContent).toBe('Link copied.');
    const later = Date.now() + 600_000;
    vi.spyOn(Date, 'now').mockReturnValue(later); // the panel's 1 s tick reads the clock
    await vi.waitFor(() => expect(panel(root)).toBeUndefined(), { timeout: 2500 });
    expect(root.querySelector('[role=status]').textContent).toMatch(/expired/);
    expect(root.innerHTML).not.toMatch(/link-token-abc/);
  });

  it('the devices list says how each passkey was added', async () => {
    const { root } = await open();
    const lines = [...root.querySelectorAll('[data-field=established]')].map((n) => n.textContent);
    expect(lines).toEqual(['Origin not recorded', 'Added with a recovery code']);
  });

  it('the recovery kit: steps, codes, Copy kit copies steps + codes', async () => {
    const writeText = vi.fn(async () => {});
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
    const { el } = await mount();
    const root = screen(el, 'recovery');
    await click(buttons(root, /Make new recovery codes/)[0]);
    await vi.waitFor(() => expect(root.querySelector('.kit')).toBeTruthy());
    expect(root.querySelector('ol.steps').textContent).toMatch(/\/admin\/recover/);
    await click(buttons(root, /Copy kit/)[0]);
    const text = writeText.mock.calls[0][0];
    expect(text).toMatch(/\/admin\/recover/);
    expect(text).toContain('code-0-xyzw');
    expect(text).toContain('code-9-xyzw');
  });
});

describe('link helpers', () => {
  it('qrParts accepts only the expected shape', () => {
    expect(qrParts(QR_SVG)).toEqual({ side: 29, d: 'M4 4h7v1h-7zM4 5h1v1h-1z' });
    expect(qrParts('<svg viewBox="0 0 29 30"><path d="M1 1h1z"/></svg>')).toBeNull();
    expect(qrParts('<svg viewBox="0 0 29 29"><path d="M1 1h1z\\" onload=\\"x"/></svg>')).toBeNull();
    expect(qrParts(null)).toBeNull();
  });

  it('countdown and words', () => {
    expect(secondsLeft(10_500, 0)).toBe(11);
    expect(secondsLeft(0, 5)).toBe(0);
    expect([600, 59, 0].map(clock)).toEqual(['10:00', '0:59', '0:00']);
    expect(established('01JABCDEFGHJKMNPQRSTVWXYZ0')).toBe('Added through ref VWXYZ0');
    expect(kitText(['a', 'b'], 'Nocturne', '')).toMatch(/^Recovery kit for Nocturne\n[\s\S]*\na\nb\n$/);
  });
});
