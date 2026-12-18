<svelte:options customElement={{ tag: 'li-events', shadow: 'open', extend: kit(css) }} />

<script>
  // li-events: the Events panel (catalog panel_tag(plugin "events", panel "events")). Quick
  // add on top, then the list by status (li-segmented: upcoming first), each row with its
  // Public switch (on announces a draft) and Edit (Form: venue, flyer, duplicate). 403 = No
  // access; the server's words win on every refusal. Search + sort narrow the list; ticked
  // rows go to Bulk (announce, hide, cancel, mark past) and Export CSV takes the rows shown.
  // The Events | Venues switch on top opens Venues (search + edit the shared venues).
  import { kit } from '../../../kit/src/host.js';
  import { events, flip, live, save, shown, venues } from '../src/api.js';
  import { FILTERS, KIND, NO_ACCESS, STATUS, VIEWS, empty, why } from '../src/words.js';
  import { when } from '../src/zone.js';
  import { SORTS, find, order } from '../src/bulk.js';
  import Bulk from './Bulk.svelte';
  import Form from './Form.svelte';
  import Quick from './Quick.svelte';
  import Venues from './Venues.svelte';
  import css from './events.css?inline';

  let { api = null } = $props();
  let all = $state([]);
  let places = $state([]);
  let filter = $state('upcoming');
  let view = $state('events'); // events | venues
  let mode = $state('loading'); // loading | ready | denied
  let busy = $state(false);
  let err = $state('');
  let done = $state('');
  let editing = $state(null);
  let query = $state('');
  let sort = $state('date');
  let ticked = $state([]); // ids
  const place = (e) => places.find((p) => p.id === e.venue_id)?.name ?? '';
  const rows = $derived(order(find(shown(all, filter), query, place), sort));
  const picked = $derived(rows.filter((e) => ticked.includes(e.id)));
  const tick = (id, on) => (ticked = on ? [...new Set([...ticked, id])] : ticked.filter((x) => x !== id));
  const tickAll = (on) => (ticked = on ? rows.map((e) => e.id) : []);

  async function run(fn) {
    busy = true;
    err = '';
    try {
      await fn();
    } catch (e) {
      if (e?.status === 403 && mode !== 'ready') mode = 'denied';
      err = why(e);
    } finally {
      busy = false;
    }
  }
  const load = () => run(async () => {
    [all, places] = await Promise.all([events(api), venues(api)]);
    mode = 'ready';
  });
  /** Put `e` in the list (new or replaced), soonest first. */
  const keep = (e) => (all = [...all.filter((x) => x.id !== e.id), e].sort((a, b) => a.starts_at - b.starts_at));
  const toggle = (e, on) => run(async () => {
    done = '';
    const next = flip(e, on);
    await save(api, next);
    keep(next);
    done = live(next) ? `${next.title} is public.` : `${next.title} is hidden.`;
  });
  function saved(e, words, reopen = false) {
    keep(e);
    done = words;
    editing = reopen ? e : null;
  }
  $effect(() => {
    if (api) load();
  });
</script>

<section class="stack" data-events aria-busy={busy ? 'true' : 'false'}>
  <h2>Events</h2>
  {#if mode === 'denied'}
    <p class="err" data-denied>{NO_ACCESS}</p>
  {:else}
    <li-segmented label="View" data-view value={view} options={VIEWS} onchange={(e) => (view = e.detail.value)}></li-segmented>
  {/if}
  {#if mode !== 'denied' && view === 'venues'}
    <Venues {api} {places} {all} onsaved={(v) => (places = places.map((p) => (p.id === v.id ? v : p)))} />
  {:else if mode !== 'denied'}
    <Quick {api} onadd={(e) => ((done = `Added ${e.title} as a draft.`), keep(e))} />
    <p class="note" role="status" data-done>{done}</p>
    <p class="err" role="alert" data-err>{err}</p>
    {#if editing}
      {#key editing.id}
        <Form {api} e={editing} {places} {all} onmade={keep} onsaved={saved} onclose={() => (editing = null)} onvenue={(v) => (places = [...places, v])} />
      {/key}
    {/if}
    <li-segmented label="Show" data-filter value={filter} options={FILTERS} onchange={(e) => (filter = e.detail.value)}></li-segmented>
    <div class="row">
      <li-input class="grow" label="Search" type="search" data-field="search" value={query} placeholder="Title, venue or city" oninput={(e) => (query = e.currentTarget.value ?? '')}></li-input>
      <li-select label="Sort by" data-field="sort" value={sort} onchange={(e) => (sort = e.detail?.value || 'date')}>
        {#each SORTS as o (o.value)}<li-option value={o.value}>{o.label}</li-option>{/each}
      </li-select>
    </div>
    {#if mode === 'ready'}
      <p class="note" data-count>{rows.length === all.length ? `${all.length} events` : `${rows.length} of ${all.length} events`}</p>
      <Bulk {api} {picked} shown={rows} {place} onrow={keep} onend={() => (ticked = [])} ondenied={() => (mode = 'denied')} />
      {#if rows.length}<li-check label="Select all shown" data-all checked={rows.length > 0 && picked.length === rows.length} indeterminate={picked.length > 0 && picked.length < rows.length} onchange={(e) => tickAll(e.detail.checked)}></li-check>{/if}
    {/if}
    <ul class="rows" data-list>
      {#each rows as e (e.id)}
        <li class="card item" data-event={e.id}>
          <li-check label={`Select ${e.title}`} data-pick checked={ticked.includes(e.id)} onchange={(ev) => tick(e.id, ev.detail.checked)}></li-check>
          <div class="grow stack tight">
            <span class="name">{e.title}</span>
            <span class="note">{[when(e.starts_at, e.tz), place(e) || e.city].filter(Boolean).join(' · ')}</span>
          </div>
          <span class="chip" data-chip={e.status}>{STATUS[e.status]}</span>
          <span class="chip">{KIND[e.kind]}</span>
          <li-switch label="Public" data-public checked={e.public} disabled={busy} onchange={(ev) => toggle(e, ev.detail.checked)}></li-switch>
          <li-button variant="secondary" data-act="edit" onclick={() => (editing = e)}>Edit</li-button>
        </li>
      {/each}
    </ul>
    {#if mode === 'ready' && !rows.length}
      <p class="note" data-empty>{query.trim() ? 'No events match that search.' : empty(filter)}</p>
      {#if query.trim()}<li-button variant="secondary" data-act="clear-search" onclick={() => (query = '')}>Clear search</li-button>{/if}
    {/if}
  {/if}
</section>
