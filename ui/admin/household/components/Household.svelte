<svelte:options customElement={{ tag: 'li-admin-household', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-household (DD-03): staff view of guardians and their kids. Flags only in the
  // list (allergy, dietary, notes on file, missing contact or pickup person); "View medical"
  // opens a reason dialog (Medical.svelte) and the server logs every read. "Profile" opens
  // li-admin-profile (DD-37: notes, tags, files, timeline, viewers; the server logs the view);
  // Back returns to the list with the search kept.
  import { kit } from '../../../kit/src/host.js';
  import { load, why } from '../src/api.js';
  import { canManage, csvHref, options, SORTS, view } from '../src/filters.js';
  import Medical from './Medical.svelte';
  import Season from './Season.svelte';
  import css from './household.css?inline';

  let { api = null } = $props();
  let mode = $state('loading'); // loading | ready | denied | failed
  let rows = $state([]);
  let q = $state('');
  let error = $state('');
  let reading = $state(null);
  let open = $state(null); // { kind, id } while a profile is shown
  let picks = $state([]);
  let sort = $state('name');
  let manage = $state(false);
  const shown = $derived(view(rows, picks, sort));

  $effect(() => { if (api) canManage(api).then((v) => (manage = v)); });

  $effect(() => {
    const t = q;
    if (!api) return;
    load(api, t).then(
      (v) => { rows = v; mode = 'ready'; },
      (e) => { error = why(e); mode = e?.status === 401 || e?.status === 403 ? 'denied' : 'failed'; },
    );
  });
</script>

<section class="panel" aria-labelledby="hh-h">
  <h2 id="hh-h">Households</h2>
  {#if mode === 'loading'}
    <p class="muted" data-state="loading">Loading households…</p>
  {:else if mode !== 'ready'}
    <p class="err" role="alert" data-state={mode}>{error}</p>
  {:else if open}
    <div class="bar">
      <li-button data-act="back" variant="secondary" onclick={() => (open = null)}>Back to households{q ? ` (“${q}”)` : ''}</li-button>
    </div>
    <li-admin-profile {api} kind={open.kind} pid={open.id} data-profile={`${open.kind}:${open.id}`}></li-admin-profile>
  {:else}
    <div class="bar">
      <li-input label="Search" data-field="q" placeholder="Guardian or kid" value={q} onchange={(e) => (q = e.detail?.value ?? '')}></li-input>
      <li-segmented label="Sort" data-field="sort" value={sort} options={SORTS} onchange={(e) => (sort = e.detail?.value ?? 'name')}></li-segmented>
    </div>
    <li-chip-picker label="Show only" data-field="filters" options={options(rows)} value={picks} onchange={(e) => (picks = e.detail?.value ?? [])}></li-chip-picker>
    {#if shown.length}<a class="link" data-act="csv" href={csvHref(shown)} download="households-not-ready.csv">CSV of {shown.length} shown (names and missing items only)</a>{/if}
    {#if !shown.length}
      <p class="muted" data-empty>{q || picks.length ? 'No household matches.' : 'No households yet. Guardians add their kids from their account page.'}</p>
    {:else}
      <ul class="rows scroll" aria-label="Households">
        {#each shown as r (r.id)}
          <li class="house" data-house={r.id}>
            <div class="head">
              <span class="k">{r.guardian}</span>
              <span class="muted">{r.contacts} {r.contacts === 1 ? 'contact' : 'contacts'}, {r.pickups} pickup</span>
              {#each r.warn as w}<span class="chip warn" data-warn>{w}</span>{/each}
              <li-button class="acts" data-act="profile" variant="secondary" onclick={() => (open = { kind: 'guardian', id: r.id })}>Profile<span class="sr">{` of ${r.guardian}`}</span></li-button>
            </div>
            <ul class="kids" aria-label={`Kids of ${r.guardian}`}>
              {#each r.kids as k (k.id)}
                <li data-kid={k.id}>
                  <span class="k">{k.name}</span>
                  {#if k.year}<span class="muted">born {k.year}</span>{/if}
                  {#each k.flags as f}<span class="chip" class:alert={f === 'allergy'} data-flag={f}>{f === 'notes' ? 'notes on file' : f}</span>{/each}
                  <li-button class="acts" data-act="profile" variant="secondary" onclick={() => (open = { kind: 'kid', id: k.id })}>Profile<span class="sr">{` of ${k.name}`}</span></li-button>
                  {#if k.notes}
                    <li-button data-act="medical" variant="secondary" onclick={() => (reading = k)}>View medical</li-button>
                  {/if}
                </li>
              {/each}
            </ul>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  {#if manage && !open && mode === 'ready'}<Season {api} />{/if}
  {#if reading}
    <Medical {api} kid={reading} onclose={() => (reading = null)} />
  {/if}
</section>
