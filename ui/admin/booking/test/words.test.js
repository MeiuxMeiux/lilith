import { afterEach, describe, expect, it } from 'vitest';
import { act, change, mount, q, qa, text, type } from './helpers.js';
import { S } from './mock.js';

afterEach(() => document.body.replaceChildren());
const view = (el, v) => change(q(el, 'li-segmented[data-view]'), { value: v });

describe('li-booking mail words (DS-111)', () => {
  it('shows the four actions with the plain words and the fill-ins', async () => {
    const { el } = await mount();
    await view(el, 'words');
    expect(qa(el, '[data-word]').map((n) => n.dataset.word)).toEqual(['accept', 'hold', 'decline', 'cancel']);
    expect(q(el, '[data-word="accept"] li-input[data-field="subject"]').value).toBe('Confirmed: {date}');
    expect(text(el, '[data-fillins]')).toContain('{hold_days}');
  });

  it('Save writes mail_words next to the rest, and the action sheet starts from them', async () => {
    const { el, s } = await mount();
    await view(el, 'words');
    const f = q(el, '[data-word="accept"] li-input[data-field="subject"]');
    f.value = 'Locked in, {first}';
    f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await act(el, 'save-words');
    const put = s.last(S).settings;
    expect(put.requests.days).toBe('fri,sat');
    expect(put.mail_words.accept_subject).toBe('Locked in, {first}');
    expect(put.mail_words.hold_subject).toBe('');
    expect(text(el, '[data-done]')).toMatch(/^Mail words saved/);
    await view(el, 'requests');
    await act(el, 'accept', '[data-request="r1"]');
    expect(q(el, 'li-input[data-field="subject"]').value).toBe('Locked in, Ada');
  });

  it('Use the plain words resets one card; Availability save keeps mail_words', async () => {
    const { el, s } = await mount();
    await view(el, 'words');
    const f = q(el, '[data-word="cancel"] li-input[data-field="subject"]');
    f.value = 'Gone';
    f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await act(el, 'reset', '[data-word="cancel"]');
    expect(q(el, '[data-word="cancel"] li-input[data-field="subject"]').value).toBe('Cancelled: {date}');
    q(el, '[data-word="decline"] textarea').value = 'No can do, {first}.';
    q(el, '[data-word="decline"] textarea').dispatchEvent(new Event('input', { bubbles: true }));
    await act(el, 'save-words');
    expect(s.last(S).settings.mail_words.decline_text).toBe('No can do, {first}.');
    await view(el, 'availability');
    await act(el, 'save');
    expect(s.last(S).settings.mail_words.decline_text).toBe('No can do, {first}.');
  });

  it('a read-only role sees why the save did not go', async () => {
    const { el } = await mount();
    await view(el, 'words');
    const orig = el.api.put;
    el.api.put = async () => Promise.reject(Object.assign(new Error('no'), { status: 403, kind: 'http' }));
    await act(el, 'save-words');
    el.api.put = orig;
    expect(text(el, '[data-words] [data-err]')).toContain('needs intake.manage');
  });
});
