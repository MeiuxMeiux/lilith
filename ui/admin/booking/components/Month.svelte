<script>
  // Calendar: the month (li-calendar; days with anything on them announced busy) and the
  // agenda for the next 90 days: accepted bookings, holds, gigs from the events plugin and
  // blocked days. Tap a day: what is on it, and Block this day / Unblock (a blackout in
  // the intake settings, saved at once).
  import { saveSettings } from '../src/api.js';
  import { addDays, apply, block, blocked, days, entries, local, model, unblock } from '../src/cal.js';
  import { day } from '../src/mail.js';
  import { KIND, why } from '../src/words.js';

  let { api = null, all = [], gigs = [], saved = {}, onsaved } = $props();
  const today = local(Date.now(), Intl.DateTimeFormat().resolvedOptions().timeZone);
  let pick = $state('');
  let busy = $state(false);
  let err = $state('');
  let done = $state('');
  const m = $derived(model(saved));
  const list = $derived(entries(all, gigs, m.blackouts, addDays(today, -62), addDays(today, 400)));
  const agenda = $derived(list.filter((e) => e.day >= today && e.day <= addDays(today, 90)));
  const onDay = $derived(list.filter((e) => e.day === pick));
  const isBlocked = $derived(pick && blocked(m.blackouts, pick));
  const label = (d) => day(Date.parse(`${d}T12:00:00Z`), 'UTC');

  async function toggle() {
    busy = true;
    err = '';
    try {
      const rs = isBlocked ? unblock(m.blackouts, pick) : block(m.blackouts, pick);
      const next = apply(saved, { ...m, blackouts: rs });
      await saveSettings(api, next);
      done = `${label(pick)} is ${isBlocked ? 'open again' : 'blocked'}.`;
      onsaved?.(next);
    } catch (e) {
      err = why(e, true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="stack" data-calendar>
  <div class="month">
    <li-calendar label="Month" data-month value={pick} min={addDays(today, -62)} busy={days(list)} onchange={(e) => ((pick = e.detail.value), (done = ''))}></li-calendar>
  </div>
  <p class="note" role="status" data-done>{done}</p>
  <p class="err" role="alert" data-err>{err}</p>
  {#if pick}
    <div class="card stack tight" data-day={pick}>
      <span class="name">{label(pick)}</span>
      {#each onDay as e (e.id)}
        <span class="note" data-on={e.kind}>{KIND[e.kind]}{e.kind === 'blocked' ? '' : `: ${e.label}`}</span>
      {:else}
        <span class="note">Nothing on this day.</span>
      {/each}
      <div class="row">
        <li-button variant="secondary" data-act="block" disabled={busy} onclick={toggle}>{isBlocked ? 'Unblock this day' : 'Block this day'}</li-button>
      </div>
    </div>
  {/if}
  <h3>Next 90 days</h3>
  <ul class="rows" data-agenda>
    {#each agenda as e (e.id + e.day)}
      <li class="card item" data-entry={e.kind}>
        <span class="grow">{label(e.day)}</span>
        <span class="chip" data-chip={e.kind}>{KIND[e.kind]}</span>
        {#if e.kind !== 'blocked'}<span class="name">{e.label}</span>{/if}
      </li>
    {/each}
  </ul>
  {#if !agenda.length}<p class="note" data-empty>Nothing booked, held or blocked in the next 90 days.</p>{/if}
</div>
