<svelte:options
  customElement={{
    tag: 'li-tree',
    shadow: 'open',
    props: {
      items: { type: 'Array' },
      selected: { type: 'String', reflect: true },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-tree: single-select tree (ARIA APG) from `items` [{id,label,expanded,children}]
  // rendered flat in shadow with aria-level/setsize/posinset. One treeitem holds
  // tabindex 0 (roving). Up/Down move over visible items, Home/End jump, Right opens a
  // closed parent or enters an open one, Left closes an open parent or goes to the
  // parent, Enter/Space select (`select` event). Click focuses, toggles and selects.
  import { tick } from 'svelte';
  import { emit, kit } from '../src/host.js';
  import css from './tree.css?inline';

  let { items = [], label = '', selected = '' } = $props();
  const me = $host();
  let open = $state(new Set());
  let cur = $state('');

  $effect(() => {
    const s = new Set();
    const walk = (list) => list?.forEach((it) => (it.expanded && s.add(String(it.id)), walk(it.children)));
    walk(items);
    open = s;
  });

  const flat = $derived.by(() => {
    const out = [];
    const walk = (list, level, parent) =>
      list.forEach((it, i) => {
        const id = String(it.id);
        const kids = it.children?.length > 0;
        out.push({ id, text: it.label ?? id, level, parent, kids, pos: i + 1, size: list.length });
        if (kids && open.has(id)) walk(it.children, level + 1, id);
      });
    walk(items ?? [], 1, null);
    return out;
  });
  const has = (id) => flat.some((n) => n.id === id);
  const focusId = $derived(has(cur) ? cur : has(selected) ? selected : flat[0]?.id);

  function setOpen(id, on) {
    const s = new Set(open);
    on ? s.add(id) : s.delete(id);
    open = s;
  }

  async function go(id) {
    cur = id;
    await tick();
    const i = flat.findIndex((n) => n.id === id);
    me.shadowRoot.querySelectorAll('[role=treeitem]')[i]?.focus();
  }

  function pick(id) {
    if (id === selected) return;
    selected = id;
    me.selected = id;
    emit(me, 'select', { id });
  }

  function onkeydown(e) {
    const i = flat.findIndex((n) => n.id === focusId);
    const n = flat[i];
    if (!n) return;
    const k = e.key;
    const isOpen = n.kids && open.has(n.id);
    let to;
    if (k === 'ArrowDown') to = flat[i + 1];
    else if (k === 'ArrowUp') to = flat[i - 1];
    else if (k === 'Home') to = flat[0];
    else if (k === 'End') to = flat.at(-1);
    else if (k === 'ArrowRight') {
      if (n.kids && !isOpen) setOpen(n.id, true);
      else if (isOpen) to = flat[i + 1];
    } else if (k === 'ArrowLeft') {
      if (isOpen) setOpen(n.id, false);
      else to = flat.find((m) => m.id === n.parent);
    } else if (k === 'Enter' || k === ' ') pick(n.id);
    else return;
    e.preventDefault();
    if (to) go(to.id);
  }

  function onclick(n) {
    go(n.id);
    if (n.kids) setOpen(n.id, !open.has(n.id));
    pick(n.id);
  }
</script>

<ul role="tree" part="tree" class="tree" aria-label={label || undefined} {onkeydown}>
  {#each flat as n (n.id)}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <li
      role="treeitem"
      class="item"
      class:kids={n.kids}
      tabindex={n.id === focusId ? 0 : -1}
      aria-level={n.level}
      aria-setsize={n.size}
      aria-posinset={n.pos}
      aria-expanded={n.kids ? String(open.has(n.id)) : undefined}
      aria-selected={String(n.id === selected)}
      onfocus={() => (cur = n.id)}
      onclick={() => onclick(n)}
    >{n.text}</li>
  {/each}
</ul>
