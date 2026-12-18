<svelte:options customElement={{ tag: 'li-admin-pages', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-pages: the site's pages. Left: the page tree (root on open, children lazily
  // on Expand, status chips). Right, for the selected page: the block editor, status
  // actions (only when the live nav perms carry content.publish), history + restore, and
  // the draft preview: a sandboxed iframe (no script permission) of /admin/api/pages/{id}/preview,
  // re-created after each save or restore. 403 on open = No access. Under the tree: New page
  // (Meta create; the new draft is selected); above the editor: rename title/slug (Meta rename).
  import { kit } from '../../../kit/src/host.js';
  import { canPublish, children, history, open, previewUrl, restore, setStatus } from '../src/api.js';
  import { NO_ACCESS, why } from '../src/words.js';
  import Editor from './Editor.svelte';
  import History from './History.svelte';
  import Meta from './Meta.svelte';
  import Status from './Status.svelte';
  import Tree from './Tree.svelte';
  import css from './pages.css?inline';
  import { insert, patch } from '../src/tree.js';

  let { api = null } = $props();
  const me = $host();
  let publish = $state(false);
  let roots = $state([]);
  let kids = $state({});
  let opened = $state({});
  let loaded = $state(false);
  let denied = $state(false);
  let busy = $state(false);
  let err = $state('');
  let done = $state('');
  let page = $state(null);
  let hist = $state([]);
  let shown = $state(0); // preview generation: bumping it re-creates the iframe

  async function run(fn) {
    busy = true;
    err = '';
    try {
      await fn();
    } catch (e) {
      const w = why(e);
      err = w.text;
      return w;
    } finally {
      busy = false;
    }
  }

  async function init() {
    publish = await canPublish(api);
    try {
      roots = await children(api, '');
      loaded = true;
    } catch (e) {
      if (e?.status === 403) denied = true;
      else err = why(e).text;
    }
  }

  const expand = (id) =>
    run(async () => {
      if (!opened[id] && !kids[id]) kids[id] = await children(api, id);
      opened[id] = !opened[id];
    });

  async function load(id) {
    page = await open(api, id);
    hist = await history(api, id);
    shown++;
  }
  const select = (id) => ((done = ''), run(() => load(id)));

  const t = () => ({ roots, kids, opened });
  const oncreated = (n, parent) =>
    run(async () => {
      await insert(api, t(), n, parent);
      await load(n.id);
      done = `Created draft ${page?.kind === 'post' ? 'post' : 'page'} /${n.slug}.`;
    });
  function onrenamed(n) {
    patch(t(), n.id, { title: n.title, slug: n.slug });
    page = { ...page, title: n.title, slug: n.slug };
    done = 'Title and slug saved.';
  }
  const onstatus = (to, at_ms) =>
    run(async () => {
      await setStatus(api, page.id, to, at_ms);
      page.status = to;
      page.publish_at = to === 'scheduled' ? at_ms : 0;
      patch(t(), page.id, { status: to });
      done = to === 'scheduled' ? 'Scheduled.' : `Status: ${to}.`;
    });

  const onrestore = (rev) =>
    run(async () => {
      await restore(api, page.id, rev);
      await load(page.id);
      done = `Restored revision ${rev} as revision ${page.rev}.`;
    });

  async function onsaved(rev, blocks) {
    page = { ...page, rev, blocks };
    shown++;
    await run(async () => (hist = await history(api, page.id)));
  }

  $effect(() => {
    if (api) init();
  });
</script>

<section class="stack" aria-labelledby="pages-h" data-pages>
  <h2 id="pages-h">Pages</h2>
  {#if denied}
    <p class="note" data-state="denied"><strong>No access.</strong> {NO_ACCESS}</p>
  {:else if loaded}
    <div class="split">
      <nav class="stack" aria-label="Page tree" data-tree>
        {#if roots.length}
          <Tree nodes={roots} {kids} {opened} selected={page?.id ?? ''} {busy} onexpand={expand} onselect={select} />
        {:else}
          <p class="note" data-empty>No pages yet.</p>
        {/if}
        <Meta {api} under={page} {busy} ondone={oncreated} />
      </nav>
      {#if page}
        <div class="stack" data-page={page.id}>
          <h3 class="name">{page.title || page.slug} <span class="code">/{page.slug}</span></h3>
          {#key page.id}
            <Meta {api} mode="rename" {page} {busy} ondone={onrenamed} />
            <Editor {api} {page} {onsaved} onreload={() => select(page.id)} root={me.shadowRoot} />
          {/key}
          {#if publish}<Status status={page.status} at_ms={page.publish_at} {busy} {onstatus} />{/if}
          <History entries={hist} current={page.rev} {busy} {onrestore} />
          <section class="stack" aria-labelledby="pv-h">
            <h3 id="pv-h">Draft preview</h3>
            {#key shown}
              <iframe class="preview" title={`Draft preview of ${page.title || page.slug}`} sandbox="" src={previewUrl(page.id)} data-preview></iframe>
            {/key}
          </section>
        </div>
      {:else}
        <p class="note" data-pick>Pick a page to edit it.</p>
      {/if}
    </div>
  {/if}
  {#if err}<p class="err" role="alert" data-err="general">{err}</p>{/if}
  <p class="note" role="status" aria-live="polite" data-result>{done}</p>
</section>
