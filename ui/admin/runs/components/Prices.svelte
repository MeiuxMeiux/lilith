<script>
  // Prices (A1-08): promos, coupons and add-ons, each switched on or off here (off = new holds stop
  // getting it; booked seats keep the price frozen at hold), plus a form for a new one. Coupon codes are
  // stored hashed, so a code shows once, right after it is made, and never in the list.
  import { money, why } from '../src/api.js';
  import { loadPrices, setActive, worth } from '../src/prices_api.js';
  import PricesAdd from './PricesAdd.svelte';

  let { api } = $props();
  let p = $state(null);
  let error = $state('');
  let note = $state('');
  let busy = $state('');
  let again = $state(0);
  $effect(() => { void again; loadPrices(api).then((v) => (p = v), (e) => (error = why(e))); });

  const day = (ms) => new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', year: 'numeric' }).format(ms);
  const when = (x) => (x.starts || x.ends ? `${x.starts ? day(x.starts) : 'now'} to ${x.ends ? day(x.ends) : 'no end'}` : 'always');
  async function flip(kind, x, label) {
    busy = x.id; error = ''; note = '';
    try { await setActive(api, kind, x.id, !x.active); note = `${label} is ${x.active ? 'off' : 'on'}.`; again++; } catch (e) { error = why(e); } finally { busy = ''; }
  }
  const added = (msg) => { note = msg; error = ''; again++; };
</script>

<div class="sub editor scroll" data-prices>
  {#if !p && !error}<p class="muted">Loading prices…</p>{/if}
  {#if p}
    <p class="muted">Switching a rule off stops it for new bookings. Seats already held keep their price.</p>
    <h3>Promos</h3>
    {#if !p.promos.length}<p class="muted">No promos yet.</p>{/if}
    <ul class="next" data-list="promos">
      {#each p.promos as x (x.id)}
        <li data-id={x.id}><strong>{x.name}</strong> {worth(x.kind, x.value)}, {x.run ? 'one trip' : 'every trip'}, {when(x)}
          <li-switch label="On" data-act="toggle" checked={x.active} disabled={busy === x.id} onchange={() => flip('promos', x, x.name)}></li-switch></li>
      {/each}
    </ul>
    <h3>Coupons</h3>
    {#if !p.coupons.length}<p class="muted">No coupons yet.</p>{/if}
    <ul class="next" data-list="coupons">
      {#each p.coupons as x, i (x.id)}
        <li data-id={x.id}><strong>Coupon {i + 1}</strong> {worth(x.kind, x.value)}, {x.max === null ? 'no use limit' : `up to ${x.max} uses`}{x.stacks ? ', adds to the sibling discount' : ''}
          <li-switch label="On" data-act="toggle" checked={x.active} disabled={busy === x.id} onchange={() => flip('coupons', x, `Coupon ${i + 1}`)}></li-switch></li>
      {/each}
    </ul>
    <h3>Add-ons</h3>
    {#if !p.addons.length}<p class="muted">No add-ons yet.</p>{/if}
    <ul class="next" data-list="addons">
      {#each p.addons as x (x.id)}
        <li data-id={x.id}><strong>{x.name}</strong> {x.mode === 'zone' ? x.zones.map(([z, c]) => `${z} ${money(c)}`).join(', ') : money(x.cents)}{x.cap === null ? '' : `, up to ${x.cap} a trip`}
          <li-switch label="On" data-act="toggle" checked={x.active} disabled={busy === x.id} onchange={() => flip('addons', x, x.name)}></li-switch></li>
      {/each}
    </ul>
    <PricesAdd {api} onadded={added} />
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if note}<p class="ok" role="status" data-note>{note}</p>{/if}
</div>
