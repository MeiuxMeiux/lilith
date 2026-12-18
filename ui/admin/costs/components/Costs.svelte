<svelte:options customElement={{ tag: 'li-admin-costs', shadow: 'open', props: { now: { type: 'Number' } }, extend: kit(css) }} />

<script>
  // li-admin-costs: one read-only screen of what the product spends this month: AI and
  // mail spend against their ledger caps, mail volume and storage ops (class A/B) against
  // the free tier, and CI minutes from a pasted report. Each meter has a 70/90/100% badge
  // and a straight-line month-end forecast. Budget numbers link to Keys & budgets (caps
  // are edited there only). The shell hands it `.api`; `now` pins the clock for tests.
  import { kit } from '../../../kit/src/host.js';
  import { parseCiReport } from '../src/ci.js';
  import { elapsed } from '../src/forecast.js';
  import { badge, cents, dollars, num, percent } from '../src/money.js';
  import { KEYS_HREF, load, meters } from '../src/model.js';
  import css from './costs.css?inline';
  import './Chart.svelte';

  let { api = null, now = undefined } = $props();
  let doc = $state(null);
  let ci = $state(null);
  let paste = $state('');
  let ciError = $state('');
  let status = $state({ text: 'Loading costs.', bad: false });

  $effect(() => {
    if (!api) return;
    load(api, now).then(
      (d) => ((doc = d), (status = { text: '', bad: false })),
      (e) => (status = { text: e.message, bad: true }),
    );
  });

  const fmt = (m, v) => (m.unit === 'usd' ? dollars(cents(v)) : num(v));
  const list = $derived(doc ? meters(doc, ci) : []);
  const usage = $derived(
    list.map((m) => ({ id: m.id, label: m.label, pct: percent(m.used, m.limit), ahead: percent(m.forecast, m.limit), state: m.badge.state, text: `${fmt(m, m.used)} of ${fmt(m, m.limit)}`, forecast: fmt(m, m.forecast) })),
  );
  const scopes = $derived(
    (doc?.totals.scopes ?? []).filter((s) => s.kind !== 'other' || s.micros > 0).map((s) => ({ id: s.scope, label: s.scope, pct: percent(s.micros, s.cap), ahead: 0, state: badge(s.micros, s.cap).state, text: `${dollars(s.cents)} of ${dollars(cents(s.cap))}` })),
  );

  function useReport() {
    try {
      ci = parseCiReport(paste);
      ciError = '';
    } catch (e) {
      ciError = e.message;
    }
  }
  const clearReport = () => ((ci = null), (paste = ''), (ciError = ''));
</script>

<section class="stack" aria-labelledby="h" aria-busy={!doc && !status.bad}>
  <h2 id="h">Costs{#if doc}: {doc.month}{/if}</h2>
  {#if doc}
    <p class="lede">Spent so far this month: <strong data-total>{dollars(doc.totals.cents)}</strong>. Caps are set in <a class="link" href={KEYS_HREF}>Keys &amp; budgets</a>.</p>
    <ul class="meters" aria-label="Usage this month">
      {#each list as m (m.id)}
        <li class="meter" data-meter={m.id}>
          <h3 class="meter-h">{m.label}</h3>
          <p class="big">{fmt(m, m.used)}</p>
          <p class="note">
            {#if m.budget}of <a class="link" href={KEYS_HREF} aria-label="{m.label} cap {fmt(m, m.limit)}, change it in Keys and budgets">{fmt(m, m.limit)} cap</a>
            {:else}of {fmt(m, m.limit)} {m.noun} {m.of}{/if}
          </p>
          <span class="badge {m.badge.state}" data-level={m.badge.level}>{m.badge.label}</span>
          <p class="note" data-forecast>Month-end forecast: {fmt(m, m.forecast)}{#if m.ahead.level > m.badge.level}{' '}(on pace for {m.ahead.label.toLowerCase()}){/if}</p>
        </li>
      {/each}
    </ul>
    <li-cost-chart caption="Share of each limit used (bar), month-end forecast (thin mark) and share of the month gone (dashed line)" rows={usage} mark={elapsed(doc.now, doc.month)}></li-cost-chart>
    {#if scopes.length}
      <li-cost-chart caption="Spend by budget scope against its cap" rows={scopes}></li-cost-chart>
    {/if}
  {/if}
  <div class="stack ci">
    <h3 class="meter-h" id="ci-h">CI minutes</h3>
    <label class="label" for="ci">Paste a CI minutes report (JSON)</label>
    <p class="note" id="ci-help">An object with "period" (like 2026-11), "minutes_used" and "minutes_included", plus "runs" if you have them.</p>
    <textarea id="ci" class="paste" rows="5" spellcheck="false" bind:value={paste} aria-describedby="ci-help ci-err" aria-invalid={ciError ? 'true' : 'false'}></textarea>
    <div class="row">
      <li-button data-act="ci" onclick={useReport}>Use report</li-button>
      {#if ci || paste}<li-button data-act="ci-clear" variant="secondary" onclick={clearReport}>Clear</li-button>{/if}
    </div>
    <p id="ci-err" class="err" role="alert">{ciError}</p>
  </div>
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
