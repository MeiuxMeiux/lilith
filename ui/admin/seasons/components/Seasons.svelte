<svelte:options customElement={{ tag: 'li-admin-seasons', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-seasons: the site's seasons (date-windowed accent overrides + banner). Lists
  // each season with its window, a wraps-the-year mark and the server's active-now chip (no
  // client clock). Add/Edit opens the form; Save and Remove PUT the whole list. The server
  // checks overlap, cap and AA against the skin; its 422 words show next to the field they
  // name. The panel never guesses contrast itself. 403 = No access.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { load, save, MAX } from '../src/api.js';
  import { sheet } from '../src/preview.js';
  import { span, why, wraps } from '../src/words.js';
  import Form from './Form.svelte';
  import Swatches from './Swatches.svelte';
  import css from './seasons.css?inline';

  let { api = null } = $props();
  const me = $host();
  let seasons = $state([]);
  let active = $state(null);
  let loaded = $state(false);
  let denied = $state(false);
  let busy = $state(false);
  let draft = $state(null); // { index: -1 (new) | i, season }
  let err = $state(null);
  let done = $state('');
  let msg = $state(null);
  const paint = sheet(me.shadowRoot);
  const full = $derived(seasons.length >= MAX);

  $effect(() => paint([...seasons, ...(draft ? [{ ...draft.season, id: '-draft' }] : [])]));

  function fail(e) {
    err = why(e);
    if (err.at === 'denied') denied = true;
  }

  async function refresh() {
    try {
      ({ seasons, active } = await load(api));
      loaded = true;
    } catch (e) {
      fail(e);
    }
  }

  async function put(next, ok) {
    busy = true;
    err = null;
    done = '';
    try {
      ({ seasons, active } = await save(api, next));
      draft = null;
      done = ok;
      await tick();
      msg?.focus();
    } catch (e) {
      fail(e);
    }
    busy = false;
  }

  const blank = () => ({ id: '', name: '', start: { month: 1, day: 1 }, end: { month: 1, day: 1 }, dark: {}, light: {}, banner: null });
  const open = (index) => ((err = null), (done = ''), (draft = { index, season: structuredClone($state.snapshot(index < 0 ? blank() : seasons[index])) }));
  function onsave(s) {
    const next = seasons.map((x) => $state.snapshot(x));
    if (draft.index < 0) next.push(s);
    else next[draft.index] = s;
    put(next, `Saved "${s.name}".`);
  }
  const remove = (i) => put(seasons.filter((_, j) => j !== i).map((x) => $state.snapshot(x)), `Removed "${seasons[i].name}".`);
  const rowErr = (id) => (err?.at === 'contrast' && err.season === id && (!draft || draft.season.id !== id) ? err : null);

  $effect(() => {
    if (api) refresh();
  });
</script>

<section class="stack" aria-labelledby="seasons-h" data-seasons>
  <h2 id="seasons-h">Seasons</h2>
  <p class="note">A season swaps a few accent colours and can show a banner between two dates each year. The server checks overlap and contrast on save.</p>
  {#if denied}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot edit seasons.</p>
  {:else if loaded}
    {#if seasons.length}
      <ul class="rows" data-list>
        {#each seasons as s, i (s.id)}
          <li class="card item" data-season={s.id}>
            <span class="name">{s.name}</span>
            <span class="code" data-window>{span(s)}</span>
            {#if wraps(s)}<span class="chip" data-wraps>wraps the year</span>{/if}
            {#if active === s.id}<span class="chip on" data-active>active now</span>{/if}
            <Swatches id={s.id} variant="dark" />
            <Swatches id={s.id} variant="light" />
            {#if s.banner}<span class="banner" data-banner>{s.banner}</span>{/if}
            <span class="row end">
              <li-button variant="secondary" data-act="edit" disabled={busy || !!draft} onclick={() => open(i)}>Edit</li-button>
              <li-button variant="secondary" data-act="remove" disabled={busy || !!draft} onclick={() => remove(i)}>Remove</li-button>
            </span>
            {#if rowErr(s.id)}<p class="err full" data-err="contrast">{err.text}</p>{/if}
          </li>
        {/each}
      </ul>
    {:else}
      <p class="note" data-empty>No seasons yet.</p>
    {/if}
    {#if draft}
      <Form season={draft.season} taken={seasons.filter((_, j) => j !== draft.index).map((x) => x.id)} {err} {busy} {onsave} oncancel={() => ((draft = null), (err = null))} />
    {:else}
      <div class="row">
        <li-button variant="primary" data-act="add" disabled={busy || full} onclick={() => open(-1)}>Add season</li-button>
        {#if full}<span class="note" data-full>At most {MAX} seasons. Remove one to add another.</span>{/if}
      </div>
      {#if err?.at === 'cap'}<p class="err" data-err="cap">{err.text}</p>{/if}
    {/if}
  {/if}
  {#if err && (err.at === 'general' || (!draft && ['overlap', 'invalid'].includes(err.at)))}<p class="err" role="alert" data-err="general">{err.text}</p>{/if}
  <p class="note" tabindex="-1" role="status" aria-live="polite" bind:this={msg} data-result>{done}</p>
</section>
