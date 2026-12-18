<svelte:options customElement={{ tag: 'li-budget-panel', shadow: 'open', extend: kit(css) }} />

<script>
  // li-budget-panel: month cap and month-to-date spend per provider scope (K1-08 ledger).
  // Caps default to $0. Saving a lower cap goes straight through; a higher cap is
  // owner-only, so the server answers StepUp and the shell's admin client (`api`) shows
  // the passkey prompt, then retries once. A cancelled prompt leaves the cap unchanged.
  import { kit } from '../../../kit/src/host.js';
  import { budgets, direction, dollars, parseDollars, setCap } from '../src/budget.js';
  import css from './keys.css?inline';

  let { api = null } = $props();
  let month = $state('');
  let rows = $state([]);
  let drafts = $state({});
  let errors = $state({});
  let busy = $state('');
  let msg = $state({ text: '', bad: false });
  const say = (text, bad = false) => (msg = { text, bad });

  async function load() {
    if (!api?.get) return say('The admin API is not connected.', true);
    try {
      const d = await budgets(api);
      month = d.month;
      rows = d.rows;
      drafts = Object.fromEntries(d.rows.map((r) => [r.scope, dollars(r.cap).slice(1)]));
    } catch (e) {
      say(e?.message || 'Budgets could not be loaded.', true);
    }
  }
  $effect(() => {
    load();
  });

  const edit = (scope) => (e) => {
    drafts = { ...drafts, [scope]: e.detail.value };
    errors = { ...errors, [scope]: '' };
  };

  async function save(r) {
    const cap = parseDollars(drafts[r.scope]);
    if (cap === null) return (errors = { ...errors, [r.scope]: 'Enter an amount in dollars, like 5 or 12.50.' });
    const dir = direction(r.cap, cap);
    if (dir === 'same') return say(`${r.provider}: the cap is already ${dollars(cap)}.`);
    busy = r.scope;
    say(dir === 'raise' ? `Raising the ${r.provider} cap needs your passkey.` : '');
    try {
      const next = (await setCap(api, r.scope, cap)) ?? { ...r, cap };
      rows = rows.map((x) => (x.scope === r.scope ? { ...x, cap: next.cap, spent: next.spent } : x));
      drafts = { ...drafts, [r.scope]: dollars(next.cap).slice(1) };
      say(`${r.provider}: month cap is now ${dollars(next.cap)}.`);
    } catch (e) {
      drafts = { ...drafts, [r.scope]: dollars(r.cap).slice(1) };
      say(e?.message || 'The cap was not changed.', true);
    } finally {
      busy = '';
    }
  }
</script>

<section class="stack" aria-labelledby="bh">
  <h2 id="bh">Budgets</h2>
  <p class="note">Spend this month{month ? ` (${month}, UTC)` : ''} against each provider's monthly cap. A $0 cap refuses every paid call. Raising a cap asks for your passkey; lowering does not.</p>
  {#each rows as r (r.scope)}
    <section class="card" aria-labelledby={`b-${r.scope}`} data-scope={r.scope}>
      <h3 id={`b-${r.scope}`}>{r.provider}</h3>
      <p class="summary" data-spend>Spent {dollars(r.spent)} of {dollars(r.cap)} this month.</p>
      <li-input label="Monthly cap (USD)" value={drafts[r.scope] ?? ''} error={errors[r.scope] ?? ''} onchange={edit(r.scope)}></li-input>
      <div class="row"><li-button disabled={busy === r.scope} onclick={() => save(r)}>Save cap</li-button></div>
    </section>
  {:else}
    <p class="note">No paid providers are configured.</p>
  {/each}
  <p class={msg.bad ? 'warn' : 'note'} role="status" aria-live="polite">{msg.text}</p>
</section>
