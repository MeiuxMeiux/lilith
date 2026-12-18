<svelte:options customElement={{ tag: 'li-admin-waivers', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-waivers (DD-05): versioned waiver documents. Pick a doc, then Versions (list,
  // diff against the one before, new draft with expiry, publish with a passkey step-up) or
  // Signed (kid names, search, revoke, CSV, chain line: Signed.svelte). Insert-only on the
  // server. No documents yet: create an empty one by title (never any legal text).
  import { kit } from '../../../kit/src/host.js';
  import { today } from '../../../kit/src/dates.js';
  import { load, why } from '../src/api.js';
  import { create, whyManage } from '../src/manage.js';
  import Versions from './Versions.svelte';
  import Signed from './Signed.svelte';
  import css from './waivers.css?inline';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, stepUp = askStepUp, now = today() } = $props();
  let mode = $state('loading'); // loading | ready | denied | failed
  let list = $state([]);
  let pick = $state('');
  let view = $state('versions');
  let error = $state('');
  let again = $state(0);
  const doc = $derived(list.find((d) => String(d.id) === pick) || list[0] || null);
  let title = $state('');
  let made = $state('');
  async function make() {
    try { await create(api, title); made = ''; title = ''; again++; } catch (e) { made = whyManage(e); }
  }
  const VIEWS = [{ value: 'versions', label: 'Versions' }, { value: 'signed', label: 'Signed' }];

  $effect(() => {
    void again;
    if (!api) return;
    load(api).then(
      (v) => { list = v; mode = 'ready'; },
      (e) => { error = why(e); mode = e?.status === 401 || e?.status === 403 ? 'denied' : 'failed'; },
    );
  });
</script>

<section class="panel scroll" aria-labelledby="wv-h">
  <h2 id="wv-h">Waivers</h2>
  {#if mode === 'loading'}
    <p class="muted" data-state="loading">Loading waivers…</p>
  {:else if mode !== 'ready'}
    <p class="err" role="alert" data-state={mode}>{error}</p>
  {:else if !list.length}
    <div class="editor" data-empty>
      <p class="muted">No waiver documents yet. Create one here: it starts empty, then write your own text as its first version and publish it.</p>
      <div class="bar">
        <li-input label="Waiver title" data-field="title" placeholder="e.g. Trip release" value={title} onchange={(e) => (title = e.detail?.value ?? '')}></li-input>
        <li-button data-act="create" disabled={!title.trim()} onclick={make}>Create a waiver document</li-button>
      </div>
      {#if made}<p class="err" role="alert" data-create-err>{made}</p>{/if}
    </div>
  {:else}
    <div class="bar">
      {#if list.length > 1}
        <li-segmented label="Document" data-field="doc" value={String(doc.id)} options={list.map((d) => ({ value: String(d.id), label: d.title }))} onchange={(e) => (pick = String(e.detail?.value ?? ''))}></li-segmented>
      {:else}
        <p class="title" data-doc>{doc.title}</p>
      {/if}
      <li-segmented label="View" data-field="view" value={view} options={VIEWS} onchange={(e) => (view = e.detail?.value ?? 'versions')}></li-segmented>
    </div>
    {#key doc.id}
      {#if view === 'signed'}
        <Signed {api} {doc} />
      {:else}
        <Versions {api} {stepUp} {doc} {now} ondone={() => again++} />
      {/if}
    {/key}
  {/if}
</section>
