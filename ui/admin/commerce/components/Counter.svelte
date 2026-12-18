<svelte:options customElement={{ tag: 'li-commerce-counter', shadow: 'open', extend: kit(css) }} />

<script>
  // li-commerce-counter: today's orders and takings, every order newest first, an order's
  // event trail on demand, and the counter actions (take payment, cancel) behind an
  // inline confirm. The server checks commerce.fulfil live; a 403 shows No access.
  import { kit } from '../../../kit/src/host.js';
  import { act, list, one, why } from '../src/api.js';
  import { money, sum } from '../src/money.js';
  import { actions, today } from '../src/model.js';
  import Confirm from './Confirm.svelte';
  import OrderCard from './OrderCard.svelte';
  import css from './commerce.css?inline';

  let { api = null, now = () => Date.now() } = $props();
  let rows = $state([]);
  let mode = $state('loading'); // loading | ready | denied | failed
  let ask = $state(null); // { id, action }
  let open = $state(null); // shaped order with events
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  const VERB = { pay: 'Take payment', cancel: 'Cancel order' };
  const SAY = {
    pay: 'Mark this order paid? The payment must already be captured.',
    cancel: 'Cancel this order? A paid order moves to refund pending for finance.',
  };
  let day = $derived(today(rows, now()).filter((o) => o.state !== 'cancelled'));

  const load = () =>
    list(api).then(
      (r) => ((rows = r), (mode = 'ready')),
      (e) => (e?.status === 403 ? (mode = 'denied') : ((mode = 'failed'), (status = { text: why(e), bad: true }))),
    );
  $effect(() => void (api && load()));

  async function details(id) {
    if (open?.id === id) return void (open = null);
    try {
      open = await one(api, id);
    } catch (e) {
      status = { text: why(e), bad: true };
    }
  }

  async function go(id, action) {
    busy = true;
    try {
      await act(api, id, action);
      status = { text: action === 'pay' ? 'Payment recorded.' : 'Order cancelled.', bad: false };
      ask = null;
      await load();
      return '';
    } catch (e) {
      return why(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="stack" aria-labelledby="counter-h">
  <h2 id="counter-h">Orders</h2>
  {#if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot work the counter.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading orders.</p>
  {:else if mode === 'ready'}
    <p class="tile" data-today><strong>{day.length}</strong> {day.length === 1 ? 'order' : 'orders'} today, <strong>{money(sum(day.map((o) => o.total_cents)))}</strong></p>
    {#if !rows.length}
      <p class="note" data-state="empty">No orders yet. Placed orders show here, newest first.</p>
    {:else}
      <ul class="rows" aria-label="Orders, newest first">
        {#each rows as o (o.id)}
          <OrderCard {o}>
            {#if open?.id === o.id}
              <ol class="events note" aria-label="Order history">
                {#each open.events as e, i (i)}
                  <li>{e.field}: {e.from || 'none'} → {e.to}</li>
                {:else}
                  <li>No changes recorded yet.</li>
                {/each}
              </ol>
            {/if}
            {#if ask?.id === o.id}
              <Confirm verb={VERB[ask.action]} say={SAY[ask.action]} danger={ask.action === 'cancel'} {busy}
                onsubmit={() => go(o.id, ask.action)} oncancel={() => (ask = null)} />
            {:else}
              <div class="row">
                <li-button data-act="details" variant="secondary" onclick={() => details(o.id)}>{open?.id === o.id ? 'Hide history' : 'History'}</li-button>
                {#each actions(o) as a (a)}
                  <li-button data-act={a} variant={a === 'cancel' ? 'secondary' : 'primary'} onclick={() => (ask = { id: o.id, action: a })}>{VERB[a]}</li-button>
                {/each}
              </div>
            {/if}
          </OrderCard>
        {/each}
      </ul>
    {/if}
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
