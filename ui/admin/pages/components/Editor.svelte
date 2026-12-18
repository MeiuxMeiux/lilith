<script module>
  // Post details are their own chunk (keeps pages-* under the 16 kB lazy gate), fetched once on load.
  const postPanel = import('./Post.svelte');
</script>

<script>
  // The block editor: an ordered list of blocks with add (kind picker), reorder (Move
  // up/down buttons, or Alt+ArrowUp/Down from anywhere inside a block; focus follows the
  // block), remove, and one form per kind. Save PUTs {base_rev, blocks}; a 409 says the
  // page changed elsewhere and offers Reload (never an auto-merge); a 422 marks the block
  // at {index} with the server's reason. Image alt text is required before any request.
  import { tick } from 'svelte';
  import { save } from '../src/api.js';
  import { KINDS, blank, block, move, problems, rows } from '../src/blocks.js';
  import { why } from '../src/words.js';
  import Block from './Block.svelte';

  let { api, page, onsaved, onreload, root } = $props();
  let list = $state([]);
  let bad = $state([]); // [{index, reason}]
  let err = $state(null);
  let busy = $state(false);
  let done = $state('');
  let kind = $state('rich_text');

  $effect(() => {
    list = rows(page.blocks);
    bad = [];
    err = null;
  });

  const badAt = (i) => bad.find((b) => b.index === i);
  const touch = () => ((done = ''), (bad = []));
  /** The editor's one mutation point for block fields (children call it). */
  const set = (o, k, v) => ((o[k] = v), touch());

  async function mv(i, d, focus = false) {
    const next = move(list, i, d);
    if (next === list) return;
    list = next;
    touch();
    await tick();
    if (focus) root?.querySelector(`[data-block="${i + d}"] [data-handle]`)?.focus();
  }
  function keys(e, i) {
    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
    e.preventDefault();
    mv(i, e.key === 'ArrowUp' ? -1 : 1, true);
  }
  const drop = (i) => ((list = list.filter((_, j) => j !== i)), touch());
  async function add() {
    list = [...list, blank(kind)];
    touch();
    await tick();
    root?.querySelector(`[data-block="${list.length - 1}"] [data-handle]`)?.focus();
  }

  async function onsave() {
    err = null;
    done = '';
    bad = problems(list);
    if (bad.length) return;
    busy = true;
    const blocks = list.map((r) => block($state.snapshot(r)));
    try {
      const rev = await save(api, page.id, page.rev, blocks);
      done = `Saved revision ${rev}.`;
      onsaved?.(rev, blocks);
    } catch (e) {
      err = why(e);
      if (err.at === 'block') bad = [{ index: err.index, reason: err.text }];
    }
    busy = false;
  }
</script>

{#if page.kind === 'post'}{#await postPanel then m}<m.default {api} id={page.id} />{/await}{/if}
<section class="stack" aria-labelledby="ed-h" data-editor>
  <h3 id="ed-h">Blocks <span class="note">revision {page.rev}</span></h3>
  {#if list.length}
    <ol class="rows" data-blocks>
      {#each list as r, i (r.key)}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <li class="card stack" data-block={i} data-kind={r.kind} data-bad={badAt(i) ? '' : undefined} onkeydown={(e) => keys(e, i)}>
          <div class="row">
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <span class="name" tabindex="0" data-handle aria-label={`Block ${i + 1} of ${list.length}: ${KINDS[r.kind] ?? r.kind}. Alt+Up or Alt+Down moves it.`}>{i + 1}. {KINDS[r.kind] ?? r.kind}</span>
            <span class="row end">
              <li-button variant="secondary" data-act="up" disabled={busy || i === 0} onclick={() => mv(i, -1)}>Move up</li-button>
              <li-button variant="secondary" data-act="down" disabled={busy || i === list.length - 1} onclick={() => mv(i, 1)}>Move down</li-button>
              <li-button variant="secondary" data-act="remove" disabled={busy} onclick={() => drop(i)}>Remove</li-button>
            </span>
          </div>
          <Block {r} {set} {api} bad={!!badAt(i)} />
          {#if badAt(i)}<p class="err" data-err="block">{badAt(i).reason}</p>{/if}
        </li>
      {/each}
    </ol>
  {:else}
    <p class="note" data-empty>No blocks yet.</p>
  {/if}
  <div class="row">
    <li-select label="Block kind" data-field="kind" value={kind} onchange={(e) => (kind = e.detail.value)}>
      {#each Object.entries(KINDS) as [k, label]}<li-option value={k}>{label}</li-option>{/each}
    </li-select>
    <li-button variant="secondary" data-act="add" disabled={busy} onclick={add}>Add block</li-button>
    <li-button variant="primary" data-act="save" disabled={busy} onclick={onsave}>Save</li-button>
  </div>
  {#if err?.at === 'stale'}
    <div class="card row" role="alert" data-err="stale">
      <p class="err">{err.text}</p>
      <li-button variant="primary" data-act="reload" onclick={() => onreload?.()}>Reload</li-button>
    </div>
  {:else if err && err.at !== 'block'}
    <p class="err" role="alert" data-err="general">{err.text}</p>
  {/if}
  {#if bad.length && err?.at !== 'block'}<p class="err" role="alert" data-err="check">Fix the marked blocks before saving.</p>{/if}
  <p class="note" role="status" aria-live="polite" data-saved>{done}</p>
</section>
