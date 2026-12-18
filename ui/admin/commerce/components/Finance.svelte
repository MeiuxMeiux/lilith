<svelte:options customElement={{ tag: 'li-commerce-finance', shadow: 'open', extend: kit(css) }} />

<script>
  // li-commerce-finance: takings per UTC day (paid, refunded, net; integer cents), orders
  // waiting for a refund, and recent payments. Refund asks a reason, then the server
  // demands a fresh passkey step-up (5 minutes): a 403 step_up opens the shell's
  // li-step-up prompt (`stepUp`) and retries once. commerce.finance is checked live.
  import { kit } from '../../../kit/src/host.js';
  import { finance, refund, why } from '../src/api.js';
  import { money } from '../src/money.js';
  import { byDay, refundable } from '../src/model.js';
  import Confirm from './Confirm.svelte';
  import OrderCard from './OrderCard.svelte';
  import css from './commerce.css?inline';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, stepUp = askStepUp } = $props();
  let data = $state({ payments: [], refunds: [] });
  let mode = $state('loading');
  let ask = $state('');
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  let days = $derived(byDay(data.payments, data.refunds));
  let pending = $derived(data.payments.filter(refundable));

  const load = () =>
    finance(api).then(
      (r) => ((data = r), (mode = 'ready')),
      (e) => (e?.status === 403 ? (mode = 'denied') : ((mode = 'failed'), (status = { text: why(e), bad: true }))),
    );
  $effect(() => void (api && load()));

  async function go(id, reason) {
    busy = true;
    try {
      await refund(api, id, reason, stepUp);
      status = { text: 'Refunded.', bad: false };
      ask = '';
      await load();
      return '';
    } catch (e) {
      return why(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="stack" aria-labelledby="finance-h">
  <h2 id="finance-h">Payments and refunds</h2>
  {#if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot see payments.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading payments.</p>
  {:else if mode === 'ready'}
    {#if days.length}
      <div class="scroll">
        <table class="days" aria-label="Takings by day (UTC)">
          <thead><tr><th scope="col">Day</th><th scope="col">Orders</th><th scope="col">Paid</th><th scope="col">Refunded</th><th scope="col">Net</th></tr></thead>
          <tbody>
            {#each days as d (d.day)}
              <tr data-day={d.day}><th scope="row">{d.day}</th><td>{d.count}</td><td>{money(d.paid_cents)}</td><td>{money(d.refunded_cents)}</td><td>{money(d.net_cents)}</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="note" data-state="empty">No payments yet.</p>
    {/if}
    <h3>Waiting for a refund</h3>
    {#if pending.length}
      <ul class="rows" aria-label="Orders waiting for a refund">
        {#each pending as o (o.id)}
          <OrderCard {o}>
            {#if ask === o.id}
              <Confirm verb="Refund" say={`Refund ${money(o.total_cents)} to the buyer? You will confirm with your passkey.`} field="Reason"
                hint="Up to 200 characters, kept in the audit log." danger {busy} onsubmit={(t) => go(o.id, t)} oncancel={() => (ask = '')} />
            {:else}
              <div class="row"><li-button data-act="refund" variant="danger" onclick={() => (ask = o.id)}>Refund</li-button></div>
            {/if}
          </OrderCard>
        {/each}
      </ul>
    {:else}
      <p class="note">No order is waiting for a refund.</p>
    {/if}
    <h3>Recent payments</h3>
    <ul class="rows" aria-label="Recent payments, newest first">
      {#each data.payments.filter((o) => !refundable(o)) as o (o.id)}
        <OrderCard {o} />
      {/each}
    </ul>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
