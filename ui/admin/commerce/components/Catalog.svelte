<svelte:options customElement={{ tag: 'li-commerce-catalog', shadow: 'open', extend: kit(css) }} />

<script>
  // li-commerce-catalog: sellable products with their variants and prices, and Receive
  // stock per variant (a whole quantity and a reason, audited on the server under
  // commerce.catalog). Quantities are whole numbers; prices come as integer cents.
  import { kit } from '../../../kit/src/host.js';
  import { catalog, receive, why } from '../src/api.js';
  import { money } from '../src/money.js';
  import Confirm from './Confirm.svelte';
  import css from './commerce.css?inline';

  let { api = null } = $props();
  let items = $state([]);
  let mode = $state('loading');
  let ask = $state(''); // variant id
  let qty = $state('');
  let busy = $state(false);
  let status = $state({ text: '', bad: false });

  $effect(() => {
    if (!api) return;
    catalog(api).then(
      (r) => ((items = r), (mode = 'ready')),
      (e) => ((mode = 'failed'), (status = { text: why(e), bad: true })),
    );
  });

  async function go(id, reason) {
    const n = Number(qty);
    if (!/^\d{1,6}$/.test(qty.trim()) || n < 1) return 'Quantity is a whole number from 1 to 999999.';
    busy = true;
    try {
      await receive(api, id, n, reason);
      status = { text: `Received ${n}.`, bad: false };
      ask = '';
      return '';
    } catch (e) {
      return why(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="stack" aria-labelledby="catalog-h">
  <h2 id="catalog-h">Catalog and stock</h2>
  {#if mode === 'loading'}
    <p class="note">Loading the catalog.</p>
  {:else if mode === 'ready' && !items.length}
    <p class="note" data-state="empty">No sellable products yet.</p>
  {:else if mode === 'ready'}
    <ul class="rows" aria-label="Products">
      {#each items as p (p.id)}
        <li class="card stack" data-product={p.id}>
          <p class="head"><strong>{p.title}</strong><span class="note">{' '}{p.category}</span></p>
          <ul class="rows">
            {#each p.variants as v (v.id)}
              <li class="stack" data-variant={v.id}>
                <p class="lines"><span class="mono">{v.sku}</span><span class="mono">{money(v.price_cents)}</span></p>
                {#if ask === v.id}
                  <li-input label="Quantity received" data-field="qty" type="number" value={qty} oninput={(e) => (qty = e.currentTarget.value ?? '')}></li-input>
                  <Confirm verb="Receive" say="Add received stock to this variant." field="Reason" hint="Recorded in the audit log." {busy}
                    onsubmit={(t) => go(v.id, t)} oncancel={() => (ask = '')} />
                {:else}
                  <div class="row"><li-button data-act="receive" variant="secondary" onclick={() => ((ask = v.id), (qty = ''))}>Receive stock</li-button></div>
                {/if}
              </li>
            {/each}
          </ul>
        </li>
      {/each}
    </ul>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
