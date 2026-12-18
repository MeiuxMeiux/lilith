// NIGHT-LILITH-08: Export leads asks for a passkey on 401 step_up_required, retries once,
// and saves the CSV; a cancelled passkey saves nothing and says why.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, said, view } from './helpers.js';

afterEach(() => (cleanup(), vi.restoreAllMocks()));
const exports = (s) => s.calls.filter((c) => c.url.endsWith('/p/funnels/admin/wait/leads/export'));

describe('li-funnel-view export', () => {
  it('prompts for a passkey, retries once and saves wait-leads.csv', async () => {
    const made = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:nocturne');
    vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
    const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {});
    const { el, s } = await mount();
    await act(el, 'open', '[data-funnel="wait"]');
    await act(view(el), 'export');
    expect(s.prompts).toBe(1);
    expect(exports(s).map((c) => c.method)).toEqual(['GET', 'GET']);
    expect(await made.mock.calls[0][0].text()).toMatch(/^address,status,consent,day/);
    expect(click.mock.instances[0].download).toBe('wait-leads.csv');
    expect(said(view(el))).toMatch(/Exported the leads as wait-leads.csv/);
  });

  it('a cancelled passkey saves nothing and says so', async () => {
    const made = vi.spyOn(URL, 'createObjectURL');
    const { el, s } = await mount({ passkey: false });
    await act(el, 'open', '[data-funnel="wait"]');
    await act(view(el), 'export');
    expect([s.prompts, exports(s).length]).toEqual([1, 1]);
    expect(made).not.toHaveBeenCalled();
    expect(said(view(el))).toMatch(/cancelled/);
  });

  it('a role that cannot see leads gets no Export button', async () => {
    const { el } = await mount({ leads: false });
    await act(el, 'open', '[data-funnel="wait"]');
    expect(view(el).shadowRoot.querySelector('[data-act="export"]')).toBeNull();
  });
});
