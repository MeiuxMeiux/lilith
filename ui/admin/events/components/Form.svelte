<script>
  // Edit one event: title, kind, date + start (+ optional end, next day when earlier), zone,
  // venue, city, tickets, flyer, status, public and private notes. Save replaces the row;
  // Duplicate as new saves a draft copy a week on and opens it; Repeat makes a run of them.
  // The zone is an li-select of zones already used, with Other for any IANA name.
  import { untrack } from 'svelte';
  import { copy, create, save, KINDS, STATUSES } from '../src/api.js';
  import { KIND, STATUS, why } from '../src/words.js';
  import { epoch, known, shift, wall } from '../src/zone.js';
  import { zones } from '../src/repeat.js';
  import Flyer from './Flyer.svelte';
  import Repeat from './Repeat.svelte';
  import Poster from './Poster.svelte';
  import Venue from './Venue.svelte';

  let { api = null, e, places = [], all = [], onsaved, onclose, onvenue, onmade } = $props();
  const kinds = KINDS.map((k) => ({ value: k, label: KIND[k] }));
  const states = STATUSES.map((s) => ({ value: s, label: STATUS[s] }));
  // A snapshot: the parent re-keys the form per event, so the props only seed it.
  const seed = untrack(() => $state.snapshot(e));
  let d = $state(seed);
  const w = wall(seed.starts_at, seed.tz);
  let date = $state(w.date);
  let time = $state(w.time);
  let hasEnd = $state(seed.ends_at !== null);
  let end = $state(seed.ends_at === null ? '' : wall(seed.ends_at, seed.tz).time);
  let err = $state('');
  let busy = $state(false);
  const OTHER = '(other)';
  const used = untrack(() => zones(all, seed.tz));
  let other = $state(false);
  const zoneOpts = [...used.map((z) => ({ value: z, label: z.replaceAll('_', ' ') })), { value: OTHER, label: 'Other' }];

  /** The event as saved, or a plain-words refusal before any call. */
  function body() {
    if (!d.title.trim()) throw { local: 'Give it a title.' };
    if (!known(d.tz)) throw { local: 'That time zone is not known (e.g. Europe/London).' };
    const s = epoch(date, time, d.tz);
    if (s === null) throw { local: 'Pick a date and a start time.' };
    let en = hasEnd && end ? epoch(date, end, d.tz) : null;
    if (en !== null && en <= s) en = shift(en, d.tz, 1);
    return { ...$state.snapshot(d), title: d.title.trim(), starts_at: s, ends_at: en };
  }
  async function run(fn) {
    busy = true;
    err = '';
    try {
      await fn();
    } catch (x) {
      err = x?.local ?? why(x);
    } finally {
      busy = false;
    }
  }
  const submit = () => run(async () => {
    const x = body();
    const fresh = !x.id;
    if (fresh) x.id = await create(api, x);
    else await save(api, x);
    onsaved?.(x, fresh ? 'Added.' : 'Saved.');
  });
  const dup = () => run(async () => {
    const c = copy(body());
    c.id = await create(api, c);
    onsaved?.(c, 'Copied as a draft a week on.', true);
  });
  const field = (k) => (ev) => (d[k] = ev.currentTarget.value ?? '');
  function venue(v) {
    d.venue_id = v?.id || null;
    if (v?.city && !d.city.trim()) d.city = v.city;
  }
</script>

<div class="card stack" data-form={d.id || 'new'}>
  <div class="row">
    <h3 class="grow">{d.id ? `Edit ${seed.title}` : 'New event'}</h3>
    <li-button variant="secondary" data-act="close" onclick={() => onclose?.()}>Close</li-button>
  </div>
  <li-input label="Title" data-field="title" required value={d.title} oninput={field('title')}></li-input>
  <li-segmented label="Kind" data-field="kind" value={d.kind} options={kinds} onchange={(ev) => (d.kind = ev.detail.value)}></li-segmented>
  <div class="row">
    <li-date label="Date" data-field="date" value={date} onchange={(ev) => (date = ev.detail?.value ?? date)}></li-date>
    <li-time label="Start" data-field="time" value={time} tz={d.tz} onchange={(ev) => (time = ev.detail?.value ?? time)}></li-time>
    <li-switch label="End time" data-field="has-end" checked={hasEnd}
      onchange={(ev) => ((hasEnd = ev.detail.checked), hasEnd && !end && (end = time))}></li-switch>
    {#if hasEnd}<li-time label="End" data-field="end" value={end} tz={d.tz} onchange={(ev) => (end = ev.detail?.value ?? end)}></li-time>{/if}
  </div>
  <li-select label="Time zone" data-field="zone" value={other ? OTHER : d.tz}
    onchange={(ev) => ((other = ev.detail?.value === OTHER), other || (d.tz = ev.detail?.value ?? d.tz))}>
    {#each zoneOpts as z (z.value)}<li-option value={z.value}>{z.label}</li-option>{/each}
  </li-select>
  {#if other}<li-input label="Other time zone" data-field="tz" value={d.tz} hint="An IANA name, e.g. America/New_York." oninput={field('tz')}></li-input>{/if}
  <Venue {api} {places} value={d.venue_id} onpick={venue} {onvenue} />
  <li-input label="City" data-field="city" value={d.city} oninput={field('city')}></li-input>
  <li-input label="Ticket link" type="url" data-field="ticket_url" value={d.ticket_url} placeholder="https://" oninput={field('ticket_url')}></li-input>
  <Flyer {api} value={d.flyer_media_id} onpick={(id) => (d.flyer_media_id = id)} />
  {#if seed.id}<Poster e={seed} />{/if}
  <li-segmented label="Status" data-field="status" value={d.status} options={states} onchange={(ev) => (d.status = ev.detail.value)}></li-segmented>
  <li-switch label="Public" data-field="public" checked={d.public} onchange={(ev) => (d.public = ev.detail.checked)}></li-switch>
  <li-input label="Private notes" data-field="notes_private" value={d.notes_private} hint="Only staff ever see these." oninput={field('notes_private')}></li-input>
  <p class="err" role="alert" data-form-err>{err}</p>
  <div class="row">
    <li-button data-act="save" disabled={busy} onclick={submit}>Save</li-button>
    {#if d.id}<li-button variant="secondary" data-act="dup" disabled={busy} onclick={dup}>Duplicate as new</li-button>{/if}
  </div>
  {#if seed.id}<Repeat {api} e={seed} {all} {onmade} />{/if}
</div>
