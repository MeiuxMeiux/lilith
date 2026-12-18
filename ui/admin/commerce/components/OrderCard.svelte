<script>
  // One order as a card: short id, state, payment, total and lines (money from integer
  // cents). Titles and SKUs are shop data: rendered as text. `children` holds the actions.
  import { money } from '../src/money.js';

  let { o, children } = $props();
  const WORDS = { placed: 'Placed', paid: 'Paid', fulfilling: 'Fulfilling', fulfilled: 'Fulfilled', cancelled: 'Cancelled', refund_pending: 'Refund pending', refunded: 'Refunded' };
</script>

<li class="card stack" data-order={o.id}>
  <p class="head">
    <strong class="total">{money(o.total_cents)}</strong>
    <span class="state" data-state={o.state}>{WORDS[o.state] ?? o.state}</span>
    {#if o.pay}<span class="note">{' '}payment {o.pay.replace('_', ' ')}</span>{/if}
  </p>
  <p class="note mono">{o.id} · {new Date(o.created_ms).toISOString().slice(0, 16).replace('T', ' ')} UTC</p>
  {#if o.lines.length}
    <ul class="lines">
      {#each o.lines as l, i (i)}
        <li><span>{l.qty} × {l.title || l.sku}</span><span class="mono">{money(l.unit_cents * l.qty)}</span></li>
      {/each}
    </ul>
  {/if}
  {@render children?.()}
</li>
