<script>
  // Venue: an li-select over the shared venues ("No venue" first), and New venue (name,
  // city, address, link; events.manage) which adds one and picks it. Picking a venue fills an empty city.
  import { addVenue } from '../src/api.js';
  import { why } from '../src/words.js';

  let { api = null, places = [], value = null, onpick, onvenue } = $props();
  let adding = $state(false);
  let name = $state('');
  let city = $state('');
  let address = $state('');
  let url = $state('');
  let err = $state('');
  let busy = $state(false);

  const pick = (id) => onpick?.(places.find((p) => p.id === id) ?? null);
  async function add() {
    err = '';
    if (!name.trim()) return (err = 'Give the venue a name.');
    busy = true;
    try {
      const v = { id: '', name: name.trim(), city: city.trim(), address: address.trim(), url: url.trim() };
      v.id = await addVenue(api, v);
      onvenue?.(v);
      onpick?.(v);
      adding = false;
      name = city = address = url = '';
    } catch (x) {
      err = why(x, 'venue');
    } finally {
      busy = false;
    }
  }
</script>

<div class="stack" data-venue>
  <div class="row">
    <li-select class="grow" label="Venue" data-field="venue" value={value ?? ''} onchange={(e) => pick(e.detail?.value ?? '')}>
      <li-option value="">No venue</li-option>
      {#each places as p (p.id)}<li-option value={p.id}>{p.city ? `${p.name}, ${p.city}` : p.name}</li-option>{/each}
    </li-select>
    {#if !adding}<li-button variant="secondary" data-act="venue-new" onclick={() => (adding = true)}>New venue</li-button>{/if}
  </div>
  {#if adding}
    <div class="row card" data-venue-new>
      <li-input class="grow" label="Venue name" data-field="venue-name" value={name} oninput={(e) => (name = e.currentTarget.value ?? '')}></li-input>
      <li-input class="grow" label="Venue city" data-field="venue-city" value={city} oninput={(e) => (city = e.currentTarget.value ?? '')}></li-input>
      <li-input class="grow" label="Venue address" data-field="venue-address" value={address} oninput={(e) => (address = e.currentTarget.value ?? '')}></li-input>
      <li-input class="grow" label="Venue link" type="url" data-field="venue-url" value={url} placeholder="https://" oninput={(e) => (url = e.currentTarget.value ?? '')}></li-input>
      <li-button data-act="venue-add" disabled={busy} onclick={add}>Add venue</li-button>
      <li-button variant="secondary" data-act="venue-cancel" onclick={() => ((adding = false), (err = ''))}>Cancel</li-button>
    </div>
  {/if}
  <p class="err" role="alert" data-venue-err>{err}</p>
</div>
