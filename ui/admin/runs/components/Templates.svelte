<script>
  // Schedule templates: name, days of the week (li-check), start (li-time), any block length,
  // first/last day (li-date), skip days, seats, list price, on/off. Shows how many trips it
  // makes before saving. A saved template offers "Change future trips" (bulk via Move.svelte).
  import { checkTemplate, DAYS, dates, length, loadTemplates, money, saveTemplate, why } from '../src/api.js';
  import Move from './Move.svelte';

  let { api, now } = $props();
  let list = $state([]);
  let mode = $state('loading');
  let error = $state('');
  let note = $state('');
  let f = $state(null);
  let bulkFor = $state('');
  let skip = $state('');
  let err = $state({});
  let again = $state(0);
  const blank = () => ({ id: '', title: '', days: [0], start: '11:00', hours: '4', from: now, to: now, skips: [], seats: '10', price: '120', on: false });

  $effect(() => {
    void again;
    loadTemplates(api).then((v) => { list = v; mode = 'ready'; }, (e) => { error = why(e); mode = 'failed'; });
  });
  const edit = (t) => { err = {}; note = ''; f = t ? { ...t, days: [...t.days], skips: [...t.skips], hours: String(t.minutes / 60), seats: String(t.seats), price: String(t.list / 100) } : blank(); };
  const day = (d, on) => (f.days = on ? [...new Set([...f.days, d])] : f.days.filter((x) => x !== d));
  const made = $derived(f ? dates({ ...f, skips: f.skips }).length : 0);
  async function save() {
    const r = checkTemplate({ ...f, minutes: Math.round(Number(f.hours) * 60) });
    err = r.err || {};
    if (r.err) return;
    try { const v = await saveTemplate(api, f.id, r.body); note = `Saved. ${v?.runs ?? made} trips on the calendar.`; f = null; again++; } catch (e) { error = why(e); }
  }
</script>

<div class="templates" data-view="templates">
  {#if mode === 'loading'}<p class="muted">Loading templates…</p>{:else if mode === 'failed'}<p class="err" role="alert">{error}</p>{/if}
  <ul class="rows scroll" aria-label="Templates">
    {#each list as t (t.id)}
      <li data-template={t.id}>
        <span class="k">{t.title}</span>
        <span class="muted">{t.days.map((d) => DAYS[d]).join(', ')} {t.start}, {length(t.minutes)}, {t.from} to {t.to}{t.skips.length ? `, ${t.skips.length} skipped` : ''}, {t.seats} seats, {money(t.list)}, {t.on ? 'on' : 'off'}</span>
        <span class="acts">
          <li-button variant="ghost" data-act="edit" onclick={() => edit(t)}>Edit</li-button>
          <li-button variant="ghost" data-act="bulk" pressed={bulkFor === t.id} onclick={() => (bulkFor = bulkFor === t.id ? '' : t.id)}>Change future trips</li-button>
        </span>
        {#if bulkFor === t.id}<Move {api} template={t} {now} ondone={(m) => { note = m; bulkFor = ''; }} />{/if}
      </li>
    {/each}
  </ul>
  {#if !f}<li-button data-act="new" onclick={() => edit(null)}>New template</li-button>{/if}
  {#if f}
    <div class="editor" data-editor>
      <li-input label="Name" data-field="title" value={f.title} error={err.title || ''} onchange={(e) => (f.title = e.detail?.value ?? '')}></li-input>
      <div class="days" role="group" aria-label="Days of the week">
        {#each DAYS as d, i (d)}<li-check label={d} data-day={i} checked={f.days.includes(i)} onchange={(e) => day(i, !!e.detail?.checked)}></li-check>{/each}
      </div>
      {#if err.days}<p class="err" data-err="days">{err.days}</p>{/if}
      <li-time label="Start" data-field="start" value={f.start} step={15} onchange={(e) => (f.start = e.detail?.value || f.start)}></li-time>
      <li-input label="Length, hours (like 3, 4 or 5.5)" data-field="hours" value={f.hours} error={err.minutes || ''} onchange={(e) => (f.hours = e.detail?.value ?? '')}></li-input>
      <li-date label="First day" data-field="from" value={f.from} onchange={(e) => (f.from = e.detail?.value || f.from)}></li-date>
      <li-date label="Last day" data-field="to" value={f.to} min={f.from} onchange={(e) => (f.to = e.detail?.value || f.to)}></li-date>
      {#if err.to}<p class="err" data-err="to">{err.to}</p>{/if}
      <div class="bar">
        <li-date label="Skip a day" data-field="skip" value={skip} min={f.from} max={f.to} onchange={(e) => (skip = e.detail?.value || '')}></li-date>
        <li-button variant="ghost" data-act="skip" disabled={!skip} onclick={() => { f.skips = [...new Set([...f.skips, skip])].sort(); skip = ''; }}>Add skip</li-button>
      </div>
      {#if f.skips.length}
        <ul class="chips" aria-label="Skipped days">{#each f.skips as s (s)}<li data-skip={s}>{s} <li-button variant="ghost" data-act="unskip" aria-label={`Stop skipping ${s}`} onclick={() => (f.skips = f.skips.filter((x) => x !== s))}>Remove</li-button></li>{/each}</ul>
      {/if}
      <li-input label="Seats" data-field="seats" value={f.seats} error={err.seats || ''} onchange={(e) => (f.seats = e.detail?.value ?? '')}></li-input>
      <li-input label="List price, $" data-field="price" value={f.price} error={err.price || ''} onchange={(e) => (f.price = e.detail?.value ?? '')}></li-input>
      <li-switch label="On (makes bookable trips)" data-field="on" checked={f.on} onchange={(e) => (f.on = !!e.detail?.checked)}></li-switch>
      <p class="muted" data-made>Makes {made} {made === 1 ? 'trip' : 'trips'}.</p>
      <div class="row">
        <li-button variant="primary" data-act="save" onclick={save}>Save template</li-button>
        <li-button variant="ghost" data-act="cancel" onclick={() => (f = null)}>Cancel</li-button>
      </div>
    </div>
  {/if}
  {#if error && mode === 'ready'}<p class="err" role="alert">{error}</p>{/if}
  {#if note}<p class="ok" role="status">{note}</p>{/if}
</div>
