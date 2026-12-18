<script>
  // The page tree: one level per list, children fetched lazily on first Expand (kept after
  // that). Each row: an Expand/Collapse button when it has children, the page title as a
  // select button, and its status chip. Recursive for open branches.
  import Tree from './Tree.svelte';
  import { LABEL } from '../src/words.js';

  let { nodes, kids, opened, selected, busy = false, onexpand, onselect, depth = 0 } = $props();
</script>

<ul class="tree" data-depth={depth}>
  {#each nodes as n (n.id)}
    <li data-node={n.id}>
      <div class="row">
        {#if n.children > 0}
          <li-button variant="secondary" data-act="expand" disabled={busy} pressed={!!opened[n.id]} onclick={() => onexpand(n.id)}
            >{opened[n.id] ? 'Collapse' : 'Expand'}<span class="sr"> {n.title}</span></li-button>
        {:else}
          <span class="leaf" aria-hidden="true"></span>
        {/if}
        <li-button variant={selected === n.id ? 'primary' : 'secondary'} data-act="open" pressed={selected === n.id} disabled={busy} onclick={() => onselect(n.id)}>{n.title || n.slug}</li-button>
        <span class="chip" data-chip={n.status}>{LABEL[n.status]}</span>
      </div>
      {#if opened[n.id] && kids[n.id]}
        <Tree nodes={kids[n.id]} {kids} {opened} {selected} {busy} {onexpand} {onselect} depth={depth + 1} />
      {/if}
    </li>
  {/each}
</ul>
