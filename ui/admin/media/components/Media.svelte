<svelte:options customElement={{ tag: 'li-admin-media', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-media: the media library. A drop zone (li-file-drop: drop, paste or browse;
  // files upload one by one, raw body + metadata query), a search box, and a grid of items
  // with to-do badges (missing alt text or licence). Opening an item shows Detail: focal
  // point, crop previews at phone and desktop ratios, alt/credit/licence/source/consent,
  // where it is used. 403 on load = No access. Thumbnails are this session's local previews
  // (the public route serves only items a published page uses), else the item's colour.
  // Filters (type, to-do, person) and sorts narrow the grid; ticked items get BulkMeta.
  import { kit } from '../../../kit/src/host.js';
  import { detail, items, setMeta, upload } from '../src/api.js';
  import { TODO, preview, remember, shown, size, todo, why } from '../src/library.js';
  import { NEEDS, SORTS, TYPES, narrow, next, total } from '../src/filters.js';
  import BulkMeta from './BulkMeta.svelte';
  import Detail from './Detail.svelte';
  import Thumb from './Thumb.svelte';
  import css from './media.css?inline';

  let { api = null } = $props();
  let all = $state([]);
  let q = $state('');
  let loaded = $state(false);
  let denied = $state(false);
  let busy = $state(false);
  let err = $state('');
  let done = $state('');
  let open = $state(null); // {item, variants, uses}
  let f = $state({ type: '', needs: '', sort: 'new' });
  let ticked = $state([]);

  const list = $derived(narrow(shown(all, q), f));
  const picked = $derived(list.filter((i) => ticked.includes(i.id)));
  const tick = (id, on) => (ticked = on ? [...new Set([...ticked, id])] : ticked.filter((x) => x !== id));
  const after = $derived(open ? next(list, open.item.id) : null);
  const left = $derived(all.filter((i) => todo(i).length).length);

  async function run(fn) {
    busy = true;
    err = '';
    try {
      await fn();
    } catch (e) {
      if (e?.status === 403) denied = true;
      err = why(e);
    } finally {
      busy = false;
    }
  }
  const load = () => run(async () => ((all = await items(api)), (loaded = true)));
  $effect(() => {
    if (api && !loaded && !denied) load();
  });

  async function pick(id) {
    await run(async () => (open = await detail(api, id)));
  }
  async function onfiles(e) {
    const files = e.detail?.files ?? [];
    const rejected = e.detail?.rejected ?? [];
    done = '';
    let last = '';
    await run(async () => {
      for (const f of files) {
        last = await upload(api, f, { alt: '' });
        remember(last, f);
      }
      all = await items(api);
    });
    if (!err) done = `Uploaded ${files.length} file${files.length === 1 ? '' : 's'}.${rejected.length ? ` Skipped ${rejected.length}.` : ''}`;
    if (last && !err) await pick(last);
  }
  async function onsave(m) {
    const id = open.item.id;
    await run(async () => {
      await setMeta(api, id, m);
      all = await items(api);
      open = await detail(api, id);
      done = 'Saved.';
    });
  }
</script>

<section class="stack" aria-labelledby="media-h">
  <div class="row">
    <h2 id="media-h">Media</h2>
    {#if left}<li-button variant="secondary" data-left data-act="todo" onclick={() => (f = { ...f, needs: 'todo' })}>{left} to do</li-button>{/if}
  </div>
  {#if denied}
    <p class="note" data-denied>No access: your role cannot open the media library.</p>
  {:else}
    <li-file-drop multiple accept="image/jpeg,image/png,image/gif,image/webp,image/svg+xml,audio/*,application/pdf"
      label="Drop images, audio or PDFs here, paste them, or press Enter to browse" data-drop onfiles={onfiles}></li-file-drop>
    <p class="err" role="alert">{err}</p>
    <p class="note" role="status" data-done>{done}</p>
    <div class="split">
      <div class="stack">
        <li-input label="Search the library" data-field="q" value={q} oninput={(e) => (q = e.currentTarget.value ?? '')}></li-input>
        <div class="row">
          {#each [['type', 'Type', TYPES], ['needs', 'Show', NEEDS], ['sort', 'Sort by', SORTS]] as [k, label, opts] (k)}
            <li-select {label} data-field={k} value={f[k]} onchange={(e) => (f = { ...f, [k]: e.detail?.value ?? '' })}>
              {#each opts as o (o.value)}<li-option value={o.value}>{o.label}</li-option>{/each}
            </li-select>
          {/each}
        </div>
        {#if loaded}<p class="note" data-total>{list.length === all.length ? `${all.length} items` : `${list.length} of ${all.length} items`} · {size(total(all))} in the library</p>{/if}
        <BulkMeta {api} {picked} onend={() => ((ticked = []), load())} ondenied={() => (denied = true)} />
        {#if loaded && !all.length}<p class="note" data-empty>Nothing here yet. Drop a file above to start.</p>{/if}
        <ul class="grid" data-grid aria-busy={busy}>
          {#each list as i (i.id)}
            <li class="card tile" data-item={i.id} data-open={open?.item.id === i.id || undefined}>
              <li-check label="Select" data-pick checked={ticked.includes(i.id)} onchange={(e) => tick(i.id, e.detail.checked)}></li-check>
              <Thumb {i} src={preview(i.id)} />
              <span class="note">{i.width && i.height ? `${i.width}×${i.height} · ` : ''}{size(i.bytes)}</span>
              {#each todo(i) as t}<span class="chip todo" data-todo={t}>{TODO[t]}</span>{/each}
              <li-button variant="secondary" data-act="open" onclick={() => pick(i.id)}>
                Edit<span class="sr"> {i.meta.alt || i.mime}</span>
              </li-button>
            </li>
          {/each}
        </ul>
      </div>
      {#if open}
        {#key open.item.id}<Detail d={open} src={preview(open.item.id)} {busy} {onsave} onclose={() => (open = null)} onnext={after ? () => pick(after.id) : null} />{/key}
      {/if}
    </div>
  {/if}
</section>
