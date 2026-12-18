<svelte:options customElement={{ tag: 'li-cost-chart', shadow: 'open', props: { rows: { type: 'Array' }, mark: { type: 'Number' } }, extend: kit(css) }} />

<script>
  // li-cost-chart: horizontal bars drawn as inline SVG (no chart library, no outside
  // origin). Colors come from token classes in costs.css, never attributes, so a skin
  // restyles it. `rows` = [{ id, label, pct, ahead, state, text, forecast }]: pct and ahead
  // (forecast) are whole percents of the limit; `mark` is the share of the month gone.
  // The drawing is aria-hidden; screen readers get the same numbers as a real table.
  import { kit } from '../../../kit/src/host.js';
  import css from './costs.css?inline';

  let { rows = [], caption = '', mark = -1 } = $props();
  const clamp = (v) => Math.max(0, Math.min(100, Number.isFinite(v) ? v : 0));
</script>

<figure class="chart">
  <figcaption class="cap">{caption}</figcaption>
  <div class="bars" aria-hidden="true">
    {#each rows as r (r.id)}
      <div class="bar-row">
        <span class="bar-label">{r.label}</span>
        <svg class="bar" viewBox="0 0 100 10" preserveAspectRatio="none" focusable="false">
          <rect class="track" x="0" y="2" width="100" height="6" rx="1"></rect>
          <rect class="fill {r.state}" x="0" y="2" width={clamp(r.pct)} height="6" rx="1"></rect>
          {#if r.ahead > r.pct}<line class="ahead" x1={clamp(r.ahead)} x2={clamp(r.ahead)} y1="0" y2="10" vector-effect="non-scaling-stroke"></line>{/if}
          {#if mark >= 0}<line class="today" x1={clamp(mark)} x2={clamp(mark)} y1="0" y2="10" vector-effect="non-scaling-stroke"></line>{/if}
        </svg>
        <span class="bar-text">{r.text}</span>
      </div>
    {/each}
  </div>
  <div class="sr"><table>
    <caption>{caption}</caption>
    <thead><tr><th scope="col">Item</th><th scope="col">Used</th><th scope="col">Share of limit</th><th scope="col">Month-end forecast</th></tr></thead>
    <tbody>
      {#each rows as r (r.id)}
        <tr><th scope="row">{r.label}</th><td>{r.text}</td><td>{r.pct}%</td><td>{r.forecast ?? ''}</td></tr>
      {/each}
    </tbody>
  </table></div>
</figure>
