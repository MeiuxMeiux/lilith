<script>
  // Trip defaults (A1-04): seats, list price, hold minutes, waitlist offer hours, trip length,
  // sibling discount (on + percent) and the refund percent when we cancel. Saving writes only the
  // changed keys; unsaved edits are named and can be discarded. New trips take these values;
  // seats already booked keep the price their family accepted. Taking bookings is the Readiness
  // switch, and the cancel policy has its own screen, so neither is here.
  import { why } from '../src/api.js';
  import { checkSettings, loadSettings, saveSettings, toForm, unsaved } from '../src/settings_api.js';

  let { api } = $props();
  let was = $state(null);
  let f = $state({});
  let bad = $state({});
  let busy = $state(false);
  let error = $state('');
  let note = $state('');
  let again = $state(0);

  $effect(() => {
    void again;
    loadSettings(api).then((c) => { was = toForm(c); f = { ...was }; }, (e) => (error = why(e)));
  });
  const set = (k) => (e) => { f[k] = e.detail?.value ?? ''; note = ''; };
  const dirty = $derived(was ? unsaved(f, was) : []);
  const LABEL = { seats: 'seats', price: 'list price', hold: 'hold', offer: 'waitlist offer', hours: 'length', sibling: 'sibling discount', sibling_pct: 'sibling percent', refund: 'refund percent' };

  async function save() {
    error = ''; note = '';
    const c = checkSettings(f);
    bad = c.err || {};
    if (c.err) return;
    busy = true;
    try {
      const n = await saveSettings(api, c.body, was);
      note = `Saved ${n} ${n === 1 ? 'setting' : 'settings'}. New trips use them; booked seats keep their price.`;
      again++;
    } catch (e) { error = why(e); again++; } finally { busy = false; }
  }
</script>

<div class="sub editor" data-settings>
  {#if !was && !error}<p class="muted">Loading trip settings…</p>{/if}
  {#if was}
    <p class="muted">New trips start with these. Changing the price never changes a seat already booked.</p>
    <div class="row">
      <li-input label="Seats per trip" data-field="seats" value={f.seats} error={bad.seats || ''} onchange={set('seats')}></li-input>
      <li-input label="List price, $" data-field="price" value={f.price} error={bad.price || ''} onchange={set('price')}></li-input>
      <li-input label="Trip length, hours" data-field="hours" value={f.hours} error={bad.hours || ''} onchange={set('hours')}></li-input>
    </div>
    <div class="row">
      <li-input label="Hold a seat at checkout, minutes" data-field="hold" value={f.hold} error={bad.hold || ''} onchange={set('hold')}></li-input>
      <li-input label="Waitlist offer lasts, hours" data-field="offer" value={f.offer} error={bad.offer || ''} onchange={set('offer')}></li-input>
      <li-input label="Refund when we cancel, %" data-field="refund" value={f.refund} error={bad.refund || ''} onchange={set('refund')}></li-input>
    </div>
    <div class="row">
      <li-switch label="Sibling discount" data-field="sibling" checked={f.sibling} onchange={(e) => { f.sibling = !!e.detail?.checked; note = ''; }}></li-switch>
      <li-input label="Sibling discount, %" data-field="sibling_pct" value={f.sibling_pct} error={bad.sibling_pct || ''} onchange={set('sibling_pct')}></li-input>
    </div>
    <p class="muted">Taking bookings is switched on in <a href="#/p/readiness" data-act="readiness">Readiness</a>, once every check there is green.</p>
    {#if dirty.length}<p class="err" data-unsaved>Unsaved: {dirty.map((k) => LABEL[k]).join(', ')}.</p>{/if}
    <div class="row">
      <li-button variant="primary" data-act="save-settings" disabled={busy || !dirty.length} onclick={save}>Save</li-button>
      <li-button variant="ghost" data-act="discard" disabled={busy || !dirty.length} onclick={() => { f = { ...was }; bad = {}; }}>Discard changes</li-button>
    </div>
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if note}<p class="ok" role="status">{note}</p>{/if}
</div>
