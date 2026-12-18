<svelte:options customElement={{ tag: 'li-mail-box-compose', shadow: 'open', props: { from: { type: 'Number' } }, extend: kit(css + bcss) }} />

<script>
  // li-mail-box-compose: a new plain-text message from one of the addresses (li-select:
  // the rail's filter when one is picked). Sent once per draft (idempotency key); a held
  // answer says so (test mode). Fires `sent` on success and `close` on Close.
  import { emit, kit } from '../../../kit/src/host.js';
  import { composeFrom, sentNote } from '../src/boxes.js';
  import { idem } from '../src/money.js';
  import css from './mail.css?inline';
  import bcss from './boxes.css?inline';

  let { api = null, data = null, from = 0 } = $props();
  const me = $host();
  let pick = $state('');
  let to = $state('');
  let subject = $state('');
  let text = $state('');
  let key = idem();
  let status = $state({ text: '', bad: false });
  const val = (e) => e.currentTarget.value ?? '';
  const list = $derived(data?.items ?? []);
  const chosen = $derived(Number(pick) || from || list.find((a) => !a.catchAll)?.id || 0);

  async function send() {
    if (!chosen) return (status = { text: 'Create an address to send from first.', bad: true });
    if (!to.includes('@')) return (status = { text: 'Enter a recipient address first.', bad: true });
    try {
      const r = await composeFrom(api, { idem_key: key, address_id: chosen, to: to.trim(), subject, text });
      status = { text: sentNote(r), bad: r.status === 'held' };
      key = idem();
      if (r.status !== 'held') ((to = ''), (subject = ''), (text = ''));
      emit(me, 'sent', { id: r.id, status: r.status });
    } catch (e) {
      status = { text: e.message, bad: true };
    }
  }
</script>

<section class="card stack" aria-labelledby="bc-h" data-box-compose>
  <div class="row">
    <h4 id="bc-h" class="h4">New message</h4>
    <li-button variant="secondary" data-act="close-compose" onclick={() => emit(me, 'close', {})}>Close</li-button>
  </div>
  <li-select label="From" value={String(chosen || '')} data-field="from" onchange={(e) => (pick = e.detail?.value ?? '')}>
    {#each list as a (a.id)}<li-option value={String(a.id)}>{a.local}@{data?.domain || ''}</li-option>{/each}
  </li-select>
  <li-input label="To" type="email" data-field="to" value={to} oninput={(e) => (to = val(e))}></li-input>
  <li-input label="Subject" data-field="subject" value={subject} oninput={(e) => (subject = val(e))}></li-input>
  <label class="label" for="bc-text">Message (plain text; the address signature is added)</label>
  <textarea id="bc-text" class="paste" rows="8" data-field="text" bind:value={text}></textarea>
  <div class="row"><li-button data-act="send-new" onclick={send}>Send</li-button></div>
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite" data-compose-status>{status.text}</p>
</section>
