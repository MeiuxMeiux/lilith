<svelte:options
  customElement={{
    tag: 'li-media-picker',
    shadow: 'open',
    props: { open: { type: 'Boolean', reflect: true }, multiple: { type: 'Boolean' } },
    extend: kit(css),
  }}
/>

<script>
  // li-media-picker: the one picker the image, gallery and hero editors share. An li-modal
  // over the library (images only) with search, a drop zone to upload on the spot, and
  // either Choose (single) or check + Add selected (multiple, in the order checked).
  // `pick` event: {items: [{id, src, alt}]} (src = the public variant a block stores);
  // `close` when dismissed. Set `.api` to the shell client.
  import { emit, kit } from '../../../kit/src/host.js';
  import { best, detail, items, src as srcOf, upload } from '../src/api.js';
  import { TODO, preview, remember, shown, todo, why } from '../src/library.js';
  import Thumb from './Thumb.svelte';
  import css from './media.css?inline';

  let { api = null, open = false, multiple = false } = $props();
  const me = $host();
  let all = $state([]);
  let q = $state('');
  let chosen = $state([]); // ids, in the order checked
  let err = $state('');
  let busy = $state(false);

  const list = $derived(shown(all.filter((i) => i.kind === 'image'), q));
  async function run(fn) {
    busy = true;
    err = '';
    try {
      await fn();
    } catch (e) {
      err = why(e);
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    if (open && api) {
      chosen = [];
      run(async () => (all = await items(api)));
    }
  });
  const close = () => ((open = false), emit(me, 'close'));
  const toggle = (id, on) => (chosen = on ? [...chosen.filter((c) => c !== id), id] : chosen.filter((c) => c !== id));

  async function finish(ids) {
    await run(async () => {
      const out = [];
      for (const id of ids) {
        const d = await detail(api, id);
        out.push({ id, src: srcOf(id, best(d.variants)), alt: d.item.meta.alt });
      }
      open = false;
      emit(me, 'pick', { items: out });
    });
  }
  async function onfiles(e) {
    await run(async () => {
      for (const f of e.detail?.files ?? []) {
        const id = await upload(api, f, {});
        remember(id, f);
        if (multiple) chosen = [...chosen, id];
      }
      all = await items(api);
    });
  }
</script>

<li-modal open={open} label={multiple ? 'Choose images' : 'Choose an image'} onclose={close}>
  <div class="stack picker">
    <li-file-drop multiple={multiple} accept="image/jpeg,image/png,image/gif,image/webp" data-drop
      label="Drop new images here, or press Enter to browse" onfiles={onfiles}></li-file-drop>
    <li-input label="Search images" data-field="q" value={q} oninput={(e) => (q = e.currentTarget.value ?? '')}></li-input>
    <p class="err" role="alert">{err}</p>
    {#if !busy && !list.length}<p class="note" data-empty>No images yet: drop one above.</p>{/if}
    <ul class="grid" data-grid aria-busy={busy}>
      {#each list as i (i.id)}
        <li class="card tile" data-item={i.id}>
          <Thumb {i} src={preview(i.id)} />
          {#each todo(i) as t}<span class="chip todo" data-todo={t}>{TODO[t]}</span>{/each}
          {#if multiple}
            <li-check label={i.meta.alt || 'Untitled image'} data-pick={i.id} checked={chosen.includes(i.id)}
              onchange={(e) => toggle(i.id, e.detail.checked)}></li-check>
          {:else}
            <li-button data-act="choose" disabled={busy} onclick={() => finish([i.id])}>
              Choose<span class="sr"> {i.meta.alt || 'untitled image'}</span>
            </li-button>
          {/if}
        </li>
      {/each}
    </ul>
    {#if multiple}
      <li-button data-act="add" disabled={busy || !chosen.length} onclick={() => finish(chosen)}>Add {chosen.length || ''} selected</li-button>
    {/if}
  </div>
</li-modal>
