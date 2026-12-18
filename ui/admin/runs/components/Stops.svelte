<script>
  // Pickup stops (A1-03). Without `run`: the default stop every future trip uses unless it has
  // its own. With `run` (a trip row): that trip's own stop, or "Use the default again". Saving
  // always asks first, because each save queues one notice per affected family; the server has
  // no preview, so the confirm names who gets told, never a guessed count. After saving, the
  // count the server queued is shown. History lists every change, newest first, and who made it.
  import { untrack } from 'svelte';
  import { why } from '../src/api.js';
  import { changed, checkStop, current, loadStops, names, saveDefault, saveRunStop } from '../src/stops_api.js';

  let { api, run = null, ondone = () => {} } = $props();
  const id = untrack(() => run?.id || '');
  let own = $state([]);
  let base = $state([]);
  let who = $state(new Map());
  let mode = $state('loading');
  let f = $state({ name: '', address: '', at: '30' });
  let bad = $state({});
  let ask = $state(null);
  let busy = $state(false);
  let error = $state('');
  let note = $state('');
  let again = $state(0);

  const live = $derived(current(id ? own : base));
  const fallback = $derived(current(base));
  const fill = (s) => (f = s ? { name: s.name, address: s.address, at: String(s.at) } : { name: '', address: '', at: '30' });
  $effect(() => {
    void again;
    Promise.all([id ? loadStops(api, id) : Promise.resolve([]), loadStops(api), names(api)]).then(([o, b, n]) => {
      own = o; base = b; who = n; mode = 'ready';
      untrack(() => fill(current(id ? o : b) || (id ? current(b) : null)));
    }, (e) => { error = why(e); mode = 'failed'; });
  });
  const set = (k) => (e) => { f[k] = e.detail?.value ?? ''; ask = null; };
  const dirty = $derived(changed(f, live || (id ? fallback : null)));
  const when = (ms) => new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(ms);
  const by = (u) => who.get(u) || 'an admin';
  const line = (s) => (s.cleared ? 'back to the default stop' : `${s.name}${s.address ? `, ${s.address}` : ''}, ${s.at} min before the start`);

  function review() {
    error = ''; note = '';
    const c = checkStop(f);
    bad = c.err || {};
    if (!c.err) ask = { body: c.body };
  }
  async function confirm() {
    busy = true; error = '';
    try {
      const t = id ? await saveRunStop(api, id, ask.body) : await saveDefault(api, ask.body);
      const fam = `${t.families} ${t.families === 1 ? 'family' : 'families'}`;
      note = ask.body ? `Saved. ${fam} queued a notice${id ? '' : ` across ${t.runs} ${t.runs === 1 ? 'trip' : 'trips'}`}.` : `This trip uses the default stop again. ${fam} queued a notice.`;
      ask = null; again++; ondone(note);
    } catch (e) { error = why(e); } finally { busy = false; }
  }
</script>

<div class="sub editor" data-stops={id || 'default'}>
  {#if mode === 'loading'}
    <p class="muted">Loading the pickup stop…</p>
  {:else if mode === 'ready'}
    <p class="muted" data-current>
      {#if id}{live ? 'This trip has its own stop.' : fallback ? `This trip uses the default: ${line(fallback)}.` : 'No default stop is set yet.'}
      {:else}{live ? 'Every future trip without its own stop uses this one.' : 'No default stop yet. Families see no pickup stop until you set one.'}{/if}
    </p>
    <div class="row">
      <li-input label="Stop name" data-field="name" value={f.name} error={bad.name || ''} onchange={set('name')}></li-input>
      <li-input label="Address" data-field="address" value={f.address} error={bad.address || ''} onchange={set('address')}></li-input>
      <li-input label="Be there, minutes before the start" data-field="at" value={f.at} error={bad.at || ''} onchange={set('at')}></li-input>
    </div>
    <div class="row">
      <li-button variant="primary" data-act="save-stop" disabled={busy || !dirty || !!ask} onclick={review}>Save</li-button>
      {#if id && live}<li-button variant="ghost" data-act="use-default" disabled={busy || !!ask} onclick={() => { note = ''; ask = { body: null }; }}>Use the default again</li-button>{/if}
    </div>
    {#if ask}
      <div class="preview" data-confirm role="alertdialog" aria-label="Confirm the stop change">
        <p>{id ? 'Every family booked on this trip' : 'Every family booked on a future trip that uses the default'} gets a notice about the {ask.body ? 'new stop' : 'default stop'}.</p>
        <div class="row">
          <li-button variant="primary" data-act="confirm" disabled={busy} onclick={confirm}>Save and tell families</li-button>
          <li-button variant="ghost" data-act="cancel" disabled={busy} onclick={() => (ask = null)}>Back</li-button>
        </div>
      </div>
    {/if}
    {#if (id ? own : base).length}
      <ul class="chips history scroll" aria-label="Stop changes" data-history>
        {#each id ? own : base as s (s.id)}<li>{when(s.when)}, {by(s.by)}: {line(s)}</li>{/each}
      </ul>
    {:else}
      <p class="muted" data-history-empty>No changes yet.</p>
    {/if}
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if note}<p class="ok" role="status">{note}</p>{/if}
</div>
