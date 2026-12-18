<svelte:options customElement={{ tag: 'li-commerce-fulfilment', shadow: 'open', extend: kit(css) }} />

<script>
  // li-commerce-fulfilment: the pick, pack and ship queue. Paid orders wait to be picked
  // (Start), fulfilling ones take a tracking number and then Complete. Each step runs the
  // driver chosen at checkout on the server (commerce.fulfil, checked live) after a confirm.
  import { kit } from '../../../kit/src/host.js';
  import { fulfil, list, why } from '../src/api.js';
  import { queue, steps } from '../src/model.js';
  import Confirm from './Confirm.svelte';
  import OrderCard from './OrderCard.svelte';
  import css from './commerce.css?inline';

  let { api = null } = $props();
  let rows = $state([]);
  let mode = $state('loading');
  let ask = $state(null); // { id, step }
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  const VERB = { start: 'Start picking', tracking: 'Add tracking', complete: 'Mark shipped' };
  const SAY = {
    start: 'Start fulfilling this order? It leaves the pick list.',
    tracking: 'Record the carrier tracking number for this order.',
    complete: 'Mark this order shipped and fulfilled? The buyer is told.',
  };
  const DONE = { start: 'Picking started.', tracking: 'Tracking saved.', complete: 'Order fulfilled.' };

  const load = () =>
    list(api).then(
      (r) => ((rows = queue(r)), (mode = 'ready')),
      (e) => (e?.status === 403 ? (mode = 'denied') : ((mode = 'failed'), (status = { text: why(e), bad: true }))),
    );
  $effect(() => void (api && load()));

  async function go(id, step, text) {
    busy = true;
    try {
      await fulfil(api, id, step, text);
      status = { text: DONE[step], bad: false };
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

<section class="stack" aria-labelledby="fulfil-h">
  <h2 id="fulfil-h">Fulfilment queue</h2>
  {#if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot fulfil orders.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading the queue.</p>
  {:else if mode === 'ready' && !rows.length}
    <p class="note" data-state="empty">Nothing to pick or ship. Paid orders queue here, oldest first.</p>
  {:else if mode === 'ready'}
    <ul class="rows" aria-label="Orders to pick, pack and ship, oldest first">
      {#each rows as o (o.id)}
        <OrderCard {o}>
          {#if ask?.id === o.id}
            <Confirm verb={VERB[ask.step]} say={SAY[ask.step]} {busy}
              field={ask.step === 'tracking' ? 'Tracking number' : ''}
              onsubmit={(t) => go(o.id, ask.step, t)} oncancel={() => (ask = null)} />
          {:else}
            <div class="row">
              {#each steps(o) as st (st)}
                <li-button data-act={st} variant={st === 'tracking' ? 'secondary' : 'primary'} onclick={() => (ask = { id: o.id, step: st })}>{VERB[st]}</li-button>
              {/each}
            </div>
          {/if}
        </OrderCard>
      {/each}
    </ul>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
