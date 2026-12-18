<script>
  // One kid on the board: select box, name/guardian/status, paid cell (mark paid: method +
  // amount + note), one li-toggle per check (one tap; who/when shown), and when required checks
  // are red an override with a logged reason. Each write goes to the server; the reply row wins.
  import { cents, METHODS, money, why } from '../src/api.js';
  import { markSeatPaid, override, PAID, row, setCheck, STATE } from '../src/board_api.js';

  let { api, r, checks, need, picked, onpick, onrow, onerror, onchange } = $props();
  let open = $state('');
  let method = $state('cash');
  let amount = $state('');
  let text = $state('');
  let err = $state('');
  let busy = $state('');
  const ids = $derived(checks.map((c) => c.id));
  const when = (ms) => (ms ? new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(ms) : '');
  const owe = $derived(Math.max(0, r.paid.total - r.paid.cents));

  async function flip(c, ok) {
    busy = c.id;
    try {
      const v = await setCheck(api, r.seat, c.id, ok);
      if (v?.seat === r.seat) onrow(row(v, ids)); else onchange();
    } catch (e) { onerror(why(e)); onchange(); }
    busy = '';
  }
  const start = (k) => { open = open === k ? '' : k; err = ''; text = ''; amount = k === 'pay' ? String(owe / 100 || '') : ''; };
  async function send() {
    try {
      if (open === 'pay') {
        const c = cents(amount);
        if (!c || Number.isNaN(c)) return (err = 'Type an amount, like 100 or 99.50.');
        await markSeatPaid(api, r.seat, { method, amount: c, note: text.trim() });
      } else {
        if (text.trim().length < 8) return (err = 'Say why, in a few words (logged).');
        await override(api, r.seat, text.trim());
      }
      open = ''; onchange();
    } catch (e) { err = why(e); }
  }
</script>

<li data-seat={r.seat} class:need={need.length > 0}>
  <div class="who">
    <li-check class="k" label={r.kid} data-field="pick" checked={picked} onchange={(e) => onpick(e.detail?.checked === true)}></li-check>
    <span class="muted">{r.guardian}</span>
    <span class="tag" data-state={r.state}>{STATE[r.state]}</span>
  </div>
  <div class="paid" data-paid={r.paid.state}>
    <span class="tag">{PAID[r.paid.state]}{r.paid.method ? `, ${r.paid.method}` : ''}</span>
    <span class="muted">{money(r.paid.cents)} of {money(r.paid.total)}</span>
    {#if owe > 0}<li-button variant="ghost" data-act="pay" onclick={() => start('pay')}>Mark paid</li-button>{/if}
  </div>
  <div class="checks">
    {#each checks as c (c.id)}
      {@const m = r.checks[c.id]}
      <li-toggle label={c.label} data-check={c.id} data-required={c.required} pressed={m.ok} disabled={busy === c.id} onchange={(e) => flip(c, e.detail?.pressed === true)}></li-toggle>
      {#if m.ok && m.by}<span class="muted by" data-by={c.id}>{m.by} {when(m.at)}</span>{/if}
    {/each}
  </div>
  {#if r.override}<p class="muted" data-override>Override by {r.override.by}: {r.override.reason}</p>{/if}
  {#if need.length && r.state === 'pending_checks'}
    <p class="muted" data-need>Still needs: {need.map((c) => c.label).join(', ')}.
      <li-button variant="ghost" data-act="override" onclick={() => start('override')}>Confirm anyway</li-button></p>
  {/if}
  {#if open}
    <div class="sub" data-form={open}>
      {#if open === 'pay'}
        <li-segmented label="Method" data-field="method" value={method} options={METHODS} onchange={(e) => (method = e.detail?.value ?? 'cash')}></li-segmented>
        <li-input label="Amount, $" data-field="amount" value={amount} onchange={(e) => (amount = e.detail?.value ?? '')}></li-input>
      {/if}
      <li-input label={open === 'pay' ? 'Note (optional)' : 'Reason (logged)'} data-field="note" value={text} onchange={(e) => (text = e.detail?.value ?? '')}></li-input>
      <li-button variant="primary" data-act="send" onclick={send}>{open === 'pay' ? 'Save payment' : 'Confirm seat'}</li-button>
      {#if err}<p class="err" role="alert">{err}</p>{/if}
    </div>
  {/if}
</li>
