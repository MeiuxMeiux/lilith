<script>
  // "Rain-check this trip" sheet: loads a preview first (seats, parents, credit total, the next
  // trips parents will be offered; nothing written), then one confirm cancels the trip, issues
  // credits (refund on request later) and notifies every parent. Step-up on 403 step_up.
  import { money, why } from '../src/api.js';
  import { rainCheck, rainPreview } from '../src/board_api.js';

  let { api, stepUp, run, onclose, ondone } = $props();
  let p = $state(null);
  let err = $state('');
  let busy = $state(false);
  const when = (ms, tz) => new Intl.DateTimeFormat('en-US', { timeZone: tz, weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(ms);

  $effect(() => {
    rainPreview(api, run.id).then((v) => (p = v), (e) => (err = why(e)));
  });
  const n = (c, one, many) => `${c} ${c === 1 ? one : many}`;
  async function go() {
    if (busy) return;
    busy = true; err = '';
    try {
      const v = await rainCheck(api, run.id, stepUp);
      ondone(`Rain-checked: ${n(v.seats, 'seat', 'seats')}, ${money(v.credit)} in credit, ${n(v.notified, 'parent', 'parents')} notified.`);
    } catch (e) { err = why(e); }
    busy = false;
  }
</script>

<li-modal open label="Rain-check {run.title}" data-rain onclose={onclose}>
  <div class="sheet">
    <h3>Rain-check {run.title}?</h3>
    {#if !p && !err}<p class="muted">Counting who is affected…</p>{/if}
    {#if p}
      {#if p.seats}
        <p data-preview>This cancels the trip for <span class="k">{n(p.seats, 'child', 'children')}</span> from {n(p.guardians, 'family', 'families')},
          issues {money(p.credit)} in credit (a parent can still ask for a refund) and sends each parent one notice.</p>
      {:else}<p data-preview>Nobody is booked on this trip. This only cancels it: no credit, no notices.</p>{/if}
      {#if !p.seats}{:else if p.next.length}
        <p class="muted">Parents will be offered:</p>
        <ul class="next" data-next>{#each p.next as t (t.id)}<li>{t.title}, {when(t.starts, t.tz)}</li>{/each}</ul>
      {:else}<p class="muted" data-next-none>No upcoming trips to offer yet; the notice will say credit is waiting.</p>{/if}
      <div class="bar">
        <li-button variant="danger" data-act="rain-go" disabled={busy} onclick={go}>{p.seats ? 'Yes, rain-check and notify' : 'Yes, cancel the trip'}</li-button>
        <li-button variant="ghost" data-act="rain-cancel" onclick={onclose}>Keep the trip</li-button>
      </div>
    {/if}
    {#if err}<p class="err" role="alert">{err}</p>
      {#if !p}<div class="bar"><li-button variant="ghost" data-act="rain-cancel" onclick={onclose}>Close</li-button></div>{/if}
    {/if}
  </div>
</li-modal>
