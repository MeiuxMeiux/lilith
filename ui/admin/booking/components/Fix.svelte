<script>
  // Change details for one request, in a li-modal: date, start and end on the venue's own
  // clock (the zone is named), venue, city and a note. A booked night answers 409: the
  // override switch appears and the next save sends it. Nothing is mailed; the panel says so.
  import { untrack } from 'svelte';
  import { clash } from '../src/api.js';
  import { body, correct, form } from '../src/fix.js';
  import { CLASH, why } from '../src/words.js';

  let { api = null, r, onclose, onsaved } = $props();
  const f = $state(untrack(() => form(r)));
  let force = $state(false);
  let clashed = $state(false);
  let busy = $state(false);
  let err = $state('');
  const set = (k) => (e) => (f[k] = e.detail?.value ?? e.currentTarget?.value ?? f[k]);

  async function save() {
    err = '';
    busy = true;
    try {
      const id = await correct(api, r.id, body(r, f, force));
      onsaved?.(id);
    } catch (e) {
      if (clash(e)) clashed = true;
      err = clash(e) ? CLASH : e?.status ? why(e, true) : e.message;
    } finally {
      busy = false;
    }
  }
</script>

<li-modal open label={`Change details: ${r.name || r.email}`} onclose={() => onclose?.()}>
  <div class="stack sheet" data-fix>
    <h3>Change details</h3>
    <p class="note">Times are in {r.tz}. No mail goes out; use Reply to tell {r.name || 'them'}.</p>
    <li-date label="Date" data-field="date" value={f.date} onchange={set('date')}></li-date>
    <div class="nums">
      <li-time label="Start" data-field="start" value={f.start} tz={r.tz} onchange={set('start')}></li-time>
      <li-time label="End" data-field="end" value={f.end} tz={r.tz} onchange={set('end')}></li-time>
    </div>
    <li-input label="Venue" data-field="venue" value={f.venue} oninput={set('venue')}></li-input>
    <li-input label="City" data-field="city" value={f.city} oninput={set('city')}></li-input>
    <li-input label="Note (only you see it)" data-field="note" value={f.note} oninput={set('note')}></li-input>
    {#if clashed}
      <li-switch label="Two bookings this day, I know" data-field="override" checked={force} onchange={(e) => (force = e.detail.checked)}></li-switch>
    {/if}
    <p class="err" role="alert" data-fix-err>{err}</p>
    <div class="row">
      <li-button data-act="save-fix" disabled={busy || (clashed && !force)} onclick={save}>Save changes</li-button>
      <li-button variant="secondary" data-act="close" onclick={() => onclose?.()}>Back</li-button>
    </div>
  </div>
</li-modal>
