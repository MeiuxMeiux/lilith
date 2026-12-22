<script>
  // Change details for one request, in a li-modal: date, start and end on the venue's own
  // clock (the zone is named), venue, city and a note. A booked night answers 409: the
  // override switch appears and the next save sends it (too short has its own). Nothing is mailed; the panel says so.
  import { untrack } from 'svelte';
  import { clash } from '../src/api.js';
  import { body, correct, form } from '../src/fix.js';
  import { asks, clashText, OVERRIDES, why } from '../src/words.js';

  let { api = null, r, onclose, onsaved } = $props();
  const f = $state(untrack(() => form(r)));
  const asked = $state({ taken: false, short: false });
  const said = $state({ taken: false, short: false });
  const open = $derived(OVERRIDES.some((o) => asked[o.kind] && !said[o.kind]));
  let busy = $state(false);
  let err = $state('');
  const set = (k) => (e) => (f[k] = e.detail?.value ?? e.currentTarget?.value ?? f[k]);
  // New times are a new question: a yes given for the old ones does not carry over.
  const when = (k) => (e) => {
    const was = f[k];
    set(k)(e);
    if (f[k] !== was) for (const o of OVERRIDES) asked[o.kind] = said[o.kind] = false;
  };

  async function save() {
    err = '';
    busy = true;
    try {
      const id = await correct(api, r.id, body(r, f, said));
      onsaved?.(id);
    } catch (e) {
      if (clash(e)) asked[asks(e)] = true;
      err = clash(e) ? clashText(e) : e?.status ? why(e, true) : e.message;
    } finally {
      busy = false;
    }
  }
</script>

<li-modal open label={`Change details: ${r.name || r.email}`} onclose={() => onclose?.()}>
  <div class="stack sheet" data-fix>
    <h3>Change details</h3>
    <p class="note">Times are in {r.tz}. No mail goes out; use Reply to tell {r.name || 'them'}.</p>
    <li-date label="Date" data-field="date" value={f.date} onchange={when('date')}></li-date>
    <div class="nums">
      <li-time label="Start" data-field="start" value={f.start} tz={r.tz} onchange={when('start')}></li-time>
      <li-time label="End" data-field="end" value={f.end} tz={r.tz} onchange={when('end')}></li-time>
    </div>
    <li-input label="Venue" data-field="venue" value={f.venue} oninput={set('venue')}></li-input>
    <li-input label="City" data-field="city" value={f.city} oninput={set('city')}></li-input>
    <li-input label="Note (only you see it)" data-field="note" value={f.note} oninput={set('note')}></li-input>
    {#each OVERRIDES.filter((o) => asked[o.kind]) as o (o.kind)}
      <li-switch label={o.label} data-field={o.field} checked={said[o.kind]} onchange={(e) => (said[o.kind] = e.detail.checked)}></li-switch>
    {/each}
    <p class="err" role="alert" data-fix-err>{err}</p>
    <div class="row">
      <li-button data-act="save-fix" disabled={busy || open} onclick={save}>Save changes</li-button>
      <li-button variant="secondary" data-act="close" onclick={() => onclose?.()}>Back</li-button>
    </div>
  </div>
</li-modal>
