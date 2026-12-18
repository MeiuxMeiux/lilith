<svelte:options customElement={{ tag: 'li-admin-profile', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-profile (DD-37): staff-only profile of a guardian or a kid. Header (guardian
  // link, photo consent), tags, then one view at a time: notes (pin), files (drop zone,
  // private, each open logged), timeline (filter by event type) and who viewed/changed what.
  // The server logs this view itself. `show(url)` opens a file link (default: a new tab).
  import { kit } from '../../../kit/src/host.js';
  import { load, saveTags, tag, why } from '../src/profile_api.js';
  import Notes from './ProfileNotes.svelte';
  import Files from './ProfileFiles.svelte';
  import Log from './ProfileLog.svelte';
  import css from './profile.css?inline';

  let { api = null, kind = 'kid', pid = '', show = (u) => globalThis.open?.(u, '_blank', 'noopener') } = $props();
  let mode = $state('loading'); // loading | ready | denied | failed
  let p = $state(null);
  let error = $state('');
  let tagErr = $state('');
  let fresh = $state('');
  let tab = $state('notes');
  let at = $state({ kind: '', id: '' });

  $effect(() => { at = { kind, id: pid }; });
  $effect(() => {
    const { kind: k, id } = at;
    if (!api || !id) return;
    mode = 'loading';
    load(api, k, id).then(
      (v) => { p = v; tab = 'notes'; mode = 'ready'; },
      (e) => { error = why(e); mode = e?.status === 401 || e?.status === 403 ? 'denied' : 'failed'; },
    );
  });

  async function setTags(list) {
    try {
      p.tags = await saveTags(api, p.kind, p.id, list);
      p.tagOptions = [...new Set([...p.tagOptions, ...p.tags])];
      tagErr = '';
    } catch (e) { tagErr = why(e); }
  }
  async function addTag() {
    const t = tag(fresh);
    if (!t) return;
    await setTags([...p.tags, t]);
    if (!tagErr) fresh = '';
  }
  const views = $derived(p ? [
    { value: 'notes', label: `Notes ${p.notes.length}` }, { value: 'files', label: `Files ${p.files.length}` },
    { value: 'timeline', label: 'Timeline' }, { value: 'audit', label: 'Audit' },
  ] : []);
</script>

<section class="panel" aria-labelledby="pf-h">
  {#if mode === 'loading'}
    <p class="muted" data-state="loading">Loading profile…</p>
  {:else if mode !== 'ready'}
    <p class="err" role="alert" data-state={mode}>{error}</p>
  {:else}
    <header class="head">
      <h2 id="pf-h">{p.name}</h2>
      <span class="chip" data-kind={p.kind}>{p.kind === 'kid' ? 'Kid' : 'Guardian'}</span>
      {#if p.kind === 'kid'}
        <span class="chip" class:warn={!p.consent} data-consent>{p.consent ? 'Photo consent on file' : 'No photo consent'}</span>
      {/if}
      {#if p.guardian}
        <li-button data-act="guardian" variant="secondary" onclick={() => (at = { kind: 'guardian', id: p.guardian.id })}>Guardian: {p.guardian.name}</li-button>
      {/if}
      <span class="muted">Staff only. Parents never see this page; every view is logged.</span>
    </header>
    <div class="stack" aria-label="Tags" role="group">
      <li-chip-picker label="Tags" data-field="tags" options={p.tagOptions} value={p.tags} onchange={(e) => setTags(e.detail?.value ?? [])}></li-chip-picker>
      <div class="row">
        <li-input label="New tag" data-field="tag-new" placeholder="e.g. sibling" value={fresh} onchange={(e) => (fresh = e.detail?.value ?? '')}></li-input>
        <li-button data-act="tag-add" variant="secondary" disabled={!tag(fresh)} onclick={addTag}>Add tag</li-button>
      </div>
      {#if tagErr}<p class="err" role="alert" data-tags-err>{tagErr}</p>{/if}
    </div>
    <li-segmented label="Show" data-field="view" options={views} value={tab} onchange={(e) => (tab = e.detail?.value ?? 'notes')}></li-segmented>
    {#if tab === 'notes'}
      <Notes {api} {p} onchange={(list) => (p.notes = list)} />
    {:else if tab === 'files'}
      <Files {api} {p} {show} onadd={(f) => (p.files = [f, ...p.files])} />
    {:else}
      <Log mode={tab} rows={tab === 'audit' ? p.viewers : p.timeline} />
    {/if}
  {/if}
</section>
