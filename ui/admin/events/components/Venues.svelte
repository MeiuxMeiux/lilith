<script>
  // Venues: every shared venue with how many events use it, a search, and Edit (name, city,
  // address, link; events.manage). An edit changes every event at that venue, and the form
  // says so before Save. There is no delete: nothing in events deletes.
  import { editVenue, venue } from '../src/api.js';
  import { find } from '../src/bulk.js';
  import { why } from '../src/words.js';

  let { api = null, places = [], all = [], onsaved } = $props();
  let query = $state('');
  let open = $state(null); // the venue being edited (a copy)
  let busy = $state(false);
  let err = $state('');
  let done = $state('');
  const uses = (id) => all.filter((e) => e.venue_id === id).length;
  const rows = $derived(find(places.map((p) => ({ ...p, title: p.name })), query, (p) => p.address));
  const FIELDS = [['name', 'Name'], ['city', 'City'], ['address', 'Address'], ['url', 'Link']];

  async function save() {
    busy = true;
    err = '';
    try {
      if (!open.name.trim()) throw { local: 'Give the venue a name.' };
      const v = venue({ ...open, name: open.name.trim() });
      await editVenue(api, v);
      onsaved?.(v);
      done = `Saved ${v.name}.`;
      open = null;
    } catch (x) {
      err = x?.local ?? why(x, 'venue-edit');
    } finally {
      busy = false;
    }
  }
</script>

<div class="stack" data-venues>
  <li-input label="Search venues" type="search" data-field="venue-search" value={query} placeholder="Name, city or address" oninput={(e) => (query = e.currentTarget.value ?? '')}></li-input>
  <p class="note" role="status" data-venue-done>{done}</p>
  <ul class="rows">
    {#each rows as p (p.id)}
      <li class="card stack tight" data-venue-row={p.id}>
        {#if open?.id === p.id}
          {#each FIELDS as [k, label] (k)}
            <li-input {label} data-field={`venue-${k}`} type={k === 'url' ? 'url' : 'text'} value={open[k]} oninput={(e) => (open[k] = e.currentTarget.value ?? '')}></li-input>
          {/each}
          <p class="note" data-venue-warn>This changes every event at this venue ({uses(p.id)} {uses(p.id) === 1 ? 'event' : 'events'}).</p>
          <p class="err" role="alert" data-venue-edit-err>{err}</p>
          <div class="row">
            <li-button data-act="venue-save" disabled={busy} onclick={save}>Save venue</li-button>
            <li-button variant="secondary" data-act="venue-back" disabled={busy} onclick={() => ((open = null), (err = ''))}>Back</li-button>
          </div>
        {:else}
          <div class="row">
            <span class="name grow">{p.name}</span>
            <span class="chip" data-uses>{uses(p.id)} {uses(p.id) === 1 ? 'event' : 'events'}</span>
            <li-button variant="secondary" data-act="venue-edit" onclick={() => ((open = venue(p)), (done = ''), (err = ''))}>Edit</li-button>
          </div>
          <span class="note">{[p.address, p.city].filter(Boolean).join(', ')}</span>
          {#if p.url}<span class="note">{p.url}</span>{/if}
        {/if}
      </li>
    {/each}
  </ul>
  {#if !rows.length}<p class="note" data-venues-empty>{query.trim() ? 'No venues match that search.' : 'No venues yet. Add one from an event.'}</p>{/if}
</div>
