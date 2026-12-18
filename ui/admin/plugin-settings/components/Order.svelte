<script>
  // Order field: the options as a sortable list. Reorder by drag (a row is draggable), by
  // Up / Down, or by Alt+Arrow on a row's handle (focus follows the row). Every
  // move sends the full key order through `onmove(keys)`; options naming an unset sibling
  // (an empty link) are not listed and keep their place after the shown ones.
  import { tick } from 'svelte';
  import { moved, reorder, shown } from '../src/order.js';

  let { f, value, siblings, onmove } = $props();
  const keys = $derived(shown(f, value, siblings));
  let dragged = $state(-1);
  let live = $state('');
  let root;

  async function mv(from, to, focus = false) {
    const next = reorder(keys, from, to);
    if (next === keys) return;
    onmove(moved(f, value, next));
    live = `${f.labels?.[next[to]] ?? next[to]} moved to position ${to + 1} of ${next.length}.`;
    await tick();
    if (focus) root?.querySelector(`[data-order-key="${next[to]}"] [data-order-handle]`)?.focus();
  }
  function onkey(e, i) {
    if (!e.altKey || !['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.key)) return;
    e.preventDefault();
    mv(i, i + (e.key === 'ArrowUp' || e.key === 'ArrowLeft' ? -1 : 1), true);
  }
  const start = (e, i) => ((dragged = i), e.dataTransfer?.setData('text/plain', String(i)));
  function dropAt(e, i) {
    e.preventDefault();
    const from = dragged >= 0 ? dragged : Number(e.dataTransfer?.getData('text/plain'));
    dragged = -1;
    if (Number.isInteger(from)) mv(from, i);
  }
</script>

<div class="group" role="group" aria-labelledby="o" bind:this={root}>
  <p id="o" class="legend">{f.label}</p>
  <ol class="order">
    {#each keys as k, i (k)}
      <li class="orow" data-order-key={k} draggable="true" ondragstart={(e) => start(e, i)}
        ondragover={(e) => e.preventDefault()} ondrop={(e) => dropAt(e, i)} ondragend={() => (dragged = -1)}>
        <span class="handle" role="button" tabindex="0" data-order-handle aria-roledescription="sortable item"
          aria-label={`${f.labels?.[k] ?? k}, ${i + 1} of ${keys.length}. Alt plus arrow keys to move.`}
          onkeydown={(e) => onkey(e, i)}>⠿</span>
        <span class="oname">{f.labels?.[k] ?? k}</span>
        <li-button variant="secondary" data-act="order-up" disabled={i === 0} onclick={() => mv(i, i - 1)}>Up</li-button>
        <li-button variant="secondary" data-act="order-down" disabled={i === keys.length - 1} onclick={() => mv(i, i + 1)}>Down</li-button>
      </li>
    {/each}
  </ol>
  <p class="sr" role="status">{live}</p>
</div>
