<script>
  // One action on one request, in a li-modal: the mail it will send (subject and text,
  // editable, "Send this mail" on by default; it starts from the saved Mail words), hold
  // days for Hold, the note for Add note. Accept on a booked day answers 409: the override
  // switch ("Two bookings this day, I know") appears and the next confirm sends override.
  // Reply only sends the mail.
  import { untrack } from 'svelte';
  import { act, clash } from '../src/api.js';
  import { send, template } from '../src/mail.js';
  import { ACTION, CLASH, DONE, why } from '../src/words.js';

  let { api = null, r, action, hold = 5, words = {}, onclose, ondone, onstale } = $props();
  // One modal per (request, action): Requests keys it, so the opening values are the seed.
  const first = untrack(() => ({ mails: action !== 'note', days: hold, ...template(action, r, { hold_days: hold, words }) }));
  const mails = first.mails;
  let days = $state(first.days);
  let subject = $state(first.subject);
  let text = $state(first.text);
  let edited = $state(false);
  let mail = $state(true);
  let note = $state('');
  let force = $state(false);
  let clashed = $state(false);
  let busy = $state(false);
  let err = $state('');

  function setDays(v) {
    const n = Number.parseInt(v, 10);
    days = Number.isSafeInteger(n) ? Math.min(60, Math.max(1, n)) : first.days;
    if (!edited) ({ subject, text } = template(action, r, { hold_days: days, words }));
  }

  async function go() {
    err = '';
    if (action === 'note' && !note.trim()) return (err = 'Write the note first.');
    busy = true;
    try {
      let to = r.status;
      if (action !== 'reply') to = (await act(api, r.id, action, { note, override: force, hold_days: days })) || r.status;
      const sent = mails && (mail || action === 'reply') ? ` ${await send(api, r, { subject, text })}` : '';
      ondone?.({ ...r, status: to, override_ok: r.override_ok || force }, `${DONE[action]} ${r.name || r.email}.${sent}`);
    } catch (e) {
      if (clash(e)) clashed = true;
      err = clash(e) ? CLASH : why(e, true);
      if (e?.body?.error === 'intake.illegal') onstale?.();
    } finally {
      busy = false;
    }
  }
</script>

<li-modal open label={`${ACTION[action]}: ${r.name || r.email}`} onclose={() => onclose?.()}>
  <div class="stack sheet" data-action={action}>
    <h3>{ACTION[action]}</h3>
    {#if action === 'hold'}
      <li-input type="number" label="Hold the date for (days)" data-field="hold-days" value={String(days)}
        oninput={(e) => setDays(e.currentTarget.value)}></li-input>
    {/if}
    {#if action === 'note'}
      <li-input label="Note (only you see it)" data-field="note" value={note} oninput={(e) => (note = e.currentTarget.value ?? '')}></li-input>
    {:else}
      {#if action !== 'reply'}
        <li-switch label="Send this mail" data-field="send" checked={mail} onchange={(e) => (mail = e.detail.checked)}></li-switch>
      {/if}
      {#if mail || action === 'reply'}
        <div class="stack tight preview" data-preview>
          <span class="note">To {r.email}</span>
          <li-input label="Subject" data-field="subject" value={subject} oninput={(e) => ((subject = e.currentTarget.value ?? ''), (edited = true))}></li-input>
          <label class="note" for="mail-text">Message</label>
          <textarea id="mail-text" class="paste" rows="7" data-field="text" bind:value={text} oninput={() => (edited = true)}></textarea>
        </div>
      {/if}
    {/if}
    {#if clashed}
      <li-switch label="Two bookings this day, I know" data-field="override" checked={force} onchange={(e) => (force = e.detail.checked)}></li-switch>
    {/if}
    <p class="err" role="alert" data-action-err>{err}</p>
    <div class="row">
      <li-button data-act="confirm" disabled={busy || (clashed && !force)} onclick={go}>{action === 'reply' ? 'Send reply' : ACTION[action]}</li-button>
      <li-button variant="secondary" data-act="close" onclick={() => onclose?.()}>Back</li-button>
    </div>
  </div>
</li-modal>
