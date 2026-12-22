<script>
  // Availability: take requests on/off, the weekly pattern (a switch per day plus the hours
  // gigs run, li-time), blackout dates and ranges (li-date from/to), tour stops (Tour), buffer, lead time,
  // horizon, bookings per day and hold days. One Save writes the intake settings.
  import { untrack } from 'svelte';
  import { saveSettings } from '../src/api.js';
  import { DAY_LABEL, apply, model, ranges, rangeText } from '../src/cal.js';
  import { why } from '../src/words.js';
  import Tour from './Tour.svelte';

  let { api = null, saved = {}, onsaved } = $props();
  let m = $state(untrack(() => model(saved)));
  let from = $state('');
  let to = $state('');
  let busy = $state(false);
  let err = $state('');
  let done = $state('');
  const NUMS = [
    ['buffer_minutes', 'Buffer before and after (minutes)', 0, 720],
    ['min_hours', 'Shortest booking (hours, 0 = no minimum)', 0, 24],
    ['lead_hours', 'Lead time (hours)', 0, 8760],
    ['horizon_months', 'Horizon (months ahead)', 1, 36],
    ['per_day', 'Bookings per day', 1, 10],
    ['hold_days', 'Hold keeps the date for (days)', 1, 60],
  ];
  const setNum = (k, lo, hi, v) => {
    const n = Number.parseInt(v, 10);
    if (Number.isSafeInteger(n)) m[k] = Math.min(hi, Math.max(lo, n));
  };
  function addRange() {
    err = '';
    if (!from) return (err = 'Pick the first blocked day.');
    m.blackouts = ranges(rangeText([...m.blackouts, { from, to: to && to >= from ? to : from }]));
    [from, to] = ['', ''];
  }
  async function save() {
    busy = true;
    [err, done] = ['', ''];
    try {
      const next = apply(saved, m);
      await saveSettings(api, next);
      done = 'Availability saved.';
      onsaved?.(next);
    } catch (e) {
      err = why(e, true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="stack" data-availability>
  <li-switch label="Take booking requests" data-field="enabled" checked={m.enabled} onchange={(e) => (m.enabled = e.detail.checked)}></li-switch>
  <h3>Weekly pattern</h3>
  <ul class="rows week" data-week>
    {#each m.week as w, i (w.day)}
      <li class="card wk" data-weekday={w.day}>
        <li-switch label={DAY_LABEL[w.day]} data-field="day-{w.day}" checked={w.on} onchange={(e) => (m.week[i].on = e.detail.checked)}></li-switch>
        {#if w.on}
          <li-time label="From" data-field="{w.day}-open" value={w.open} onchange={(e) => (m.week[i].open = e.detail?.value ?? w.open)}></li-time>
          <li-time label="Until" data-field="{w.day}-close" value={w.close} onchange={(e) => (m.week[i].close = e.detail?.value ?? w.close)}></li-time>
        {/if}
      </li>
    {/each}
  </ul>
  <h3>Blocked dates</h3>
  <ul class="rows" data-blackouts>
    {#each m.blackouts as b (b.from)}
      <li class="card item" data-blackout={b.from}>
        <span class="grow">{b.from === b.to ? b.from : `${b.from} to ${b.to}`}</span>
        <li-button variant="secondary" data-act="unblock" onclick={() => (m.blackouts = m.blackouts.filter((x) => x !== b))}>Remove</li-button>
      </li>
    {:else}
      <li class="note">No blocked dates.</li>
    {/each}
  </ul>
  <div class="row">
    <li-date label="From" data-field="black-from" value={from} onchange={(e) => (from = e.detail?.value ?? '')}></li-date>
    <li-date label="Until (optional)" data-field="black-to" value={to} min={from} onchange={(e) => (to = e.detail?.value ?? '')}></li-date>
    <li-button variant="secondary" data-act="add-range" onclick={addRange}>Block dates</li-button>
  </div>
  <h3>Tour stops</h3>
  <Tour bind:tour={m.tour} zones={m.zones} />
  <h3>Rules</h3>
  <div class="nums">
    {#each NUMS as [k, label, lo, hi] (k)}
      <li-input type="number" {label} data-field={k} value={String(m[k])} oninput={(e) => setNum(k, lo, hi, e.currentTarget.value)}></li-input>
    {/each}
  </div>
  <p class="err" role="alert" data-err>{err}</p>
  <p class="note" role="status" data-done>{done}</p>
  <div class="row"><li-button data-act="save" disabled={busy} onclick={save}>Save availability</li-button></div>
</div>
