<script>
  // Trips: the runs of the month around `day` (li-date), soonest first. Each row: local day +
  // time + length, seats taken (held counts), price line; Open/Close, Edit (seats, list price,
  // move via Move.svelte), Stop (its pickup stop, lazy Stops.svelte), Bookings (li-runs-board: kids, paid, checks). Seats and price overrides apply to this run only.
  // TripsBar (A1-07): From/To range, search, status, sort, select + bulk Open/Close (failures listed), CSV.
  import { cents, hm, length, load, money, patch, why, ymd } from '../src/api.js';
  import { changes, csv, find, month, setOpen } from '../src/trips_find.js';
  import Move from './Move.svelte';
  import TripsBar from './TripsBar.svelte';

  let { api, stepUp, now, onmake = () => {}, saveFile = download } = $props();
  let day = $state(now);
  let from = $state(month(now)[0]);
  let to = $state(month(now)[1]);
  let q = $state('');
  let st = $state('all');
  let by = $state('soonest');
  let picked = $state([]);
  let failed = $state([]);
  let busy = $state(false);
  let list = $state([]);
  let mode = $state('loading');
  let error = $state('');
  let open = $state('');
  let tab = $state('');
  let seats = $state('');
  let price = $state('');
  let note = $state('');
  let again = $state(0);
  // The board is its own lazy chunk (the runs chunk stays under the 16 kB lazy budget).
  let board = $state(false);
  let Stops = $state(null);
  const loadStops = () => Stops || import('./Stops.svelte').then((m) => (Stops = m.default));
  const loadBoard = () => import('../components/Board.svelte').then(() => (board = true));

  $effect(() => {
    void again;
    const [a, b] = from <= to ? [from, to] : [to, from];
    load(api, a, b).then((v) => { list = v; mode = 'ready'; picked = picked.filter((id) => v.some((r) => r.id === id)); }, (e) => { error = why(e); mode = 'failed'; });
  });
  const shown = $derived(find(list, q, st, by));
  const name = (id) => { const r = list.find((x) => x.id === id); return r ? `${ymd(r.starts, r.tz)} ${hm(r.starts, r.tz)} ${r.title}` : id; };
  const pick = (id, on) => (picked = on ? [...new Set([...picked, id])] : picked.filter((x) => x !== id));
  async function bulk(open) {
    const ids = changes(list, picked, open);
    error = ''; note = ''; failed = [];
    if (!ids.length) return (note = `Every picked trip is already ${open ? 'open' : 'closed'}.`);
    busy = true;
    const r = await setOpen(api, ids, open);
    busy = false; failed = r.failed; picked = r.failed.map((f) => f.id); again++;
    note = `${open ? 'Opened' : 'Closed'} ${r.done.length} of ${ids.length} ${ids.length === 1 ? 'trip' : 'trips'}.`;
  }
  function download(file, text) {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([text], { type: 'text/csv' }));
    a.download = file; a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }
  const exportCsv = () => saveFile(`trips-${from}-${to}.csv`, csv(picked.length ? shown.filter((r) => picked.includes(r.id)) : shown));
  const edit = (r, t) => { if (t === 'bookings') loadBoard(); if (t === 'stop') loadStops(); open = open === r.id && tab === t ? '' : r.id; tab = t; seats = String(r.seats); price = (r.list / 100).toString(); note = ''; error = ''; };
  async function save(r, body, ok) {
    error = ''; note = '';
    try { await patch(api, r.id, body); note = ok; again++; } catch (e) { error = why(e); }
  }
  function saveEdit(r) {
    const s = Number(seats);
    const c = cents(price);
    if (!Number.isInteger(s) || s < 1 || s > 200) return (error = 'Seats is a whole number from 1 to 200.');
    if (Number.isNaN(c)) return (error = 'Type the list price, like 120 or 120.50.');
    if (s < r.held + r.booked) return (error = `${r.held + r.booked} seats are already taken: seats cannot go below that.`);
    save(r, { seats: s, list: c }, 'Saved for this trip.');
  }
</script>

<div class="trips" data-view="trips">
  <TripsBar bind:day bind:from bind:to bind:q bind:st bind:by bind:picked {shown} {busy} onbulk={bulk} onexport={exportCsv} />
  {#if mode === 'loading'}
    <p class="muted">Loading trips…</p>
  {:else if mode === 'failed'}
    <p class="err" role="alert">{error}</p>
  {:else if !list.length}
    <div class="sub" data-empty><p class="muted">No trips in these dates. A template makes them.</p><li-button data-act="make" onclick={onmake}>Make a template</li-button></div>
  {:else}
    {#if !shown.length}<p class="muted" data-none>No trip matches. Clear the search or pick All.</p>{/if}
    <ul class="rows scroll" aria-label="Trips">
      {#each shown as r (r.id)}
        <li data-run={r.id} class:off={!r.open} class:cancelled={r.cancelled}>
          <li-check label="Pick" data-field="pick" checked={picked.includes(r.id)} disabled={r.cancelled} onchange={(e) => pick(r.id, !!e.detail?.checked)}></li-check>
          <span class="k">{ymd(r.starts, r.tz)} {hm(r.starts, r.tz)}</span>
          <span>{r.title}, {length(Math.round((r.ends - r.starts) / 60000))}</span>
          <span class="muted" data-seats>{r.held + r.booked} of {r.seats} taken{r.held ? ` (${r.held} held)` : ''}</span>
          <span class="muted" data-price>{r.promo ? `Reg. ${money(r.list)}, ${r.promo.name} ${money(r.promo.price)}` : money(r.list)}</span>
          <span class="acts">
            <li-button variant={r.open ? 'ghost' : 'primary'} data-act="toggle" disabled={r.cancelled} onclick={() => save(r, { open: !r.open }, r.open ? 'Trip closed to new bookings.' : 'Trip open for booking.')}>{r.open ? 'Close' : 'Open'}</li-button>
            <li-button variant="ghost" data-act="edit" pressed={open === r.id && tab === 'edit'} onclick={() => edit(r, 'edit')}>Edit</li-button>
            <li-button variant="ghost" data-act="move" pressed={open === r.id && tab === 'move'} onclick={() => edit(r, 'move')}>Move</li-button>
            <li-button variant="ghost" data-act="stop" pressed={open === r.id && tab === 'stop'} onclick={() => edit(r, 'stop')}>Stop</li-button>
            <li-button variant="ghost" data-act="bookings" pressed={open === r.id && tab === 'bookings'} onclick={() => edit(r, 'bookings')}>Bookings</li-button>
          </span>
          {#if open === r.id && tab === 'edit'}
            <div class="sub" data-edit={r.id}>
              <li-input label="Seats on this trip" data-field="seats" value={seats} onchange={(e) => (seats = e.detail?.value ?? '')}></li-input>
              <li-input label="List price, $ (blank = template)" data-field="price" value={price} onchange={(e) => (price = e.detail?.value ?? '')}></li-input>
              <li-button data-act="save" onclick={() => saveEdit(r)}>Save</li-button>
            </div>
          {:else if open === r.id && tab === 'move'}
            <Move {api} run={r} ondone={(t) => { note = t; again++; }} />
          {:else if open === r.id && tab === 'stop' && Stops}
            <Stops {api} run={r} />
          {:else if open === r.id && tab === 'bookings' && board}
            <li-runs-board class="sub" {api} {stepUp} run={r.id}></li-runs-board>
          {/if}
        </li>
      {/each}
    </ul>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  {/if}
  {#if failed.length}
    <div class="sub" role="alert" data-failed><p class="err">These trips did not change (still picked, try again):</p>
      <ul>{#each failed as f (f.id)}<li data-fail={f.id}>{name(f.id)}: {f.why}</li>{/each}</ul></div>
  {/if}
  {#if note}<p class="ok" role="status">{note}</p>{/if}
</div>
