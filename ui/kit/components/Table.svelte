<svelte:options
  customElement={{
    tag: 'li-table',
    shadow: 'open',
    props: {
      columns: { type: 'Array' },
      rows: { type: 'Array' },
      select: { type: 'String', reflect: true },
      sort: { type: 'String', reflect: true },
      dir: { type: 'String', reflect: true },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-table: data table from `columns` [{key,label,sortable}] and `rows` [{id,...}]
  // (JSON attributes or properties), rendered in shadow so every id ref stays local.
  // Sortable headers are buttons; the sorted column carries aria-sort and a click cycles
  // ascending/descending (`sort` event). With select="single|multi" the table is a grid:
  // rows take a roving tabindex, Up/Down/Home/End move, Space/Enter toggle aria-selected,
  // Ctrl/Cmd+A selects all in multi (`select` event with the selected ids).
  import { emit, kit } from '../src/host.js';
  import css from './table.css?inline';

  let { columns = [], rows = [], label = '', select = '', sort = '', dir = 'ascending' } = $props();
  const me = $host();
  let picked = $state(new Set());
  let cur = $state(0);
  const grid = $derived(select === 'single' || select === 'multi');
  const coll = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
  const idOf = (r) => String(r.id ?? rows.indexOf(r));
  const cmp = (a, b) =>
    typeof a === 'number' && typeof b === 'number' ? a - b : coll.compare(String(a ?? ''), String(b ?? ''));
  const view = $derived.by(() => {
    const r = [...(rows ?? [])];
    const s = dir === 'descending' ? -1 : 1;
    return sort ? r.sort((a, b) => s * cmp(a[sort], b[sort])) : r;
  });

  function sortBy(key) {
    dir = sort === key && dir === 'ascending' ? 'descending' : 'ascending';
    sort = key;
    me.sort = key;
    me.dir = dir;
    emit(me, 'sort', { key, dir });
  }

  function choose(next) {
    picked = next;
    emit(me, 'select', { ids: [...next] });
  }

  function toggle(i) {
    const id = idOf(view[i]);
    const next = new Set(select === 'multi' ? picked : []);
    picked.has(id) ? next.delete(id) : next.add(id);
    choose(next);
  }

  function move(i) {
    cur = Math.max(0, Math.min(view.length - 1, i));
    me.shadowRoot.querySelectorAll('tbody tr')[cur]?.focus();
  }

  function onkeydown(e) {
    const k = e.key;
    const to = { ArrowDown: cur + 1, ArrowUp: cur - 1, Home: 0, End: view.length - 1 }[k];
    if (to !== undefined) return void (e.preventDefault(), move(to));
    if (k === ' ' || k === 'Enter') return void (e.preventDefault(), toggle(cur));
    if (k.toLowerCase() === 'a' && (e.ctrlKey || e.metaKey) && select === 'multi') {
      e.preventDefault();
      choose(new Set(view.map(idOf)));
    }
  }
</script>

<table
  part="table"
  class="table"
  role={grid ? 'grid' : undefined}
  aria-label={label || undefined}
  aria-multiselectable={select === 'multi' ? 'true' : undefined}
>
  <thead>
    <tr>
      {#each columns ?? [] as c (c.key)}
        <th scope="col" aria-sort={c.key === sort ? dir : undefined}>
          {#if c.sortable}
            <button type="button" class="sort" onclick={() => sortBy(c.key)}>{c.label ?? c.key}</button>
          {:else}{c.label ?? c.key}{/if}
        </th>
      {/each}
    </tr>
  </thead>
  <tbody>
    {#each view as r, i (idOf(r))}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
      <tr
        tabindex={grid ? (i === cur ? 0 : -1) : undefined}
        aria-selected={grid ? String(picked.has(idOf(r))) : undefined}
        onfocus={() => (cur = i)}
        onkeydown={grid ? onkeydown : undefined}
        onclick={grid ? () => ((cur = i), toggle(i)) : undefined}
      >
        {#each columns ?? [] as c (c.key)}<td>{r[c.key] ?? ''}</td>{/each}
      </tr>
    {/each}
  </tbody>
</table>
