<svelte:options
  customElement={{
    tag: 'li-admin-nav',
    shadow: 'open',
    props: {
      tree: { type: 'Array' }, pins: { type: 'Array' }, closed: { type: 'Array' },
      current: { type: 'String', reflect: true }, density: { type: 'String', reflect: true },
      collapsed: { type: 'Boolean', reflect: true }, fixed: { type: 'Boolean' },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-admin-nav (H14-02): the registry tree (src/registry.js tree()) in a <nav> landmark.
  // Expanded: pinned entries, then every group as a disclosure (button aria-expanded);
  // sub-groups and "More" (siblings past 8, with a filter field) collapse too. Collapsed:
  // an icon rail, one button per group (tooltip = name); a button opens that group in a
  // flyout, Esc or a click outside closes it and focus returns to the rail. Links are real
  // anchors to `#/p/<id>`; the active one has aria-current="page". Up/Down/Home/End move
  // focus (wrap, inside the flyout when focus is there); Right/Left open/close a group.
  // State lives in the shell: events `navigate` {id}, `navtoggle` {key}, `navrail`,
  // `navdensity` {value}. `fixed` hides the collapse and density controls (360 px menu).
  import { tick } from 'svelte';
  import { emit, kit } from '../../../kit/src/host.js';
  import { iconFor, iconWord, paths } from '../src/icons.js'; import { label as countText } from '../src/badges.js';
  import { toHash } from '../src/nav.js';
  import { DENSITIES, domId, groupKey, holds, initial } from '../src/rail.js';
  import css from './nav.css?inline';

  let { tree = [], pins = [], closed = [], current = '', density = 'compact', collapsed = false, fixed = false, label = 'Admin' } = $props();
  const me = $host();
  const root = () => me.shadowRoot;
  const DENS = DENSITIES.map((v) => ({ value: v, label: v[0].toUpperCase() + v.slice(1) }));
  let fly = $state('');
  let filters = $state({});
  const shut = $derived(new Set(closed ?? []));
  const flyGroup = $derived(collapsed ? (tree ?? []).find((g) => g.group === fly) : undefined);
  // A group's glyph: its own name when it maps, else the first entry's resolved icon.
  const iconOf = (g) => iconWord(g.group) || [...g.items, ...g.more].map(iconFor).find(Boolean) || '';
  // NAV-PERF-FIX: hidden rows stay mounted; the filter flips `hidden`, it never re-creates rows.
  const hit = (p, k) => p.label.toLowerCase().includes((filters[k] ?? '').trim().toLowerCase());

  const go = (id) => ((fly = ''), emit(me, 'navigate', { id }));
  const flip = (k) => emit(me, 'navtoggle', { key: k });

  async function openFly(g) {
    fly = fly === g ? '' : g;
    await tick();
    if (fly) root().querySelector('.fly [data-nav]')?.focus();
  }

  function closeFly() {
    const g = fly;
    fly = '';
    root().querySelector(`[data-rail="${CSS.escape(g)}"]`)?.focus();
  }

  $effect(() => {
    const away = (e) => fly && !e.composedPath().includes(me) && (fly = '');
    document.addEventListener('pointerdown', away);
    return () => document.removeEventListener('pointerdown', away);
  });

  function onkeydown(e) {
    const el = root().activeElement;
    if (e.key === 'Escape' && fly) return void (e.preventDefault(), closeFly());
    const k = el?.dataset?.key;
    if (k && (e.key === 'ArrowRight' || e.key === 'ArrowLeft')) {
      if (shut.has(k) === (e.key === 'ArrowRight')) flip(k);
      return void e.preventDefault();
    }
    if (el?.dataset?.rail && e.key === 'ArrowRight') return void (e.preventDefault(), openFly(el.dataset.rail));
    const inFly = !!el?.closest('.fly');
    const list = [...root().querySelectorAll('[data-nav]')].filter((x) => !x.closest('[hidden]') && !!x.closest('.fly') === inFly);
    const i = list.indexOf(el);
    if (i < 0) return;
    const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: list.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    list[(to + list.length) % list.length].focus();
  }
</script>

{#snippet glyph(name, fallback)}
  {@const d = paths(name)}
  <span class="icon" data-icon={name || undefined} aria-hidden="true">{#if d.length}<svg viewBox="0 0 24 24" focusable="false">{#each d as p, i (i)}<path d={p} />{/each}</svg>{:else}{initial(fallback)}{/if}</span>
{/snippet}

{#snippet link(p, off = false)}
  <li hidden={off}>
    <a href={toHash(p.id)} data-nav data-id={p.id} aria-current={p.id === current ? 'page' : undefined} onclick={() => go(p.id)}>
      {@render glyph(iconFor(p), p.label)}<span class="label">{p.label}</span>{#if p.count}<span class="badge">{countText(p.count)}</span>{/if}
    </a>
  </li>
{/snippet}

{#snippet section(k, title, g, level, more, fx = '')}
  {@const open = !shut.has(k)}
  <div class="sec" data-level={level}>
    <button type="button" class="head" data-nav data-key={k} aria-expanded={String(open)} aria-controls={fx + domId(k)} onclick={() => flip(k)}>
      {#if level === 1}{@render glyph(iconOf(g), title)}{/if}<span class="label">{title}</span><span class="chev" aria-hidden="true"></span>
    </button>
    <div id={fx + domId(k)} hidden={!open}>{@render body(g, k, level, more, fx)}</div>
  </div>
{/snippet}

{#snippet body(g, k, level, more, fx = '')}
  {#if more}
    <input class="filter" type="search" placeholder="Filter" aria-label={`Filter more in ${k.split('/')[0]}`} value={filters[k] ?? ''} oninput={(e) => (filters = { ...filters, [k]: e.currentTarget.value })} />
  {/if}
  <ul>{#each g.items as p (p.id)}{@render link(p, more && !hit(p, k))}{/each}</ul>
  {#each g.subs ?? [] as s (s.group)}{@render section(groupKey(k, s.group), s.group, s, level + 1, false, fx)}{/each}
  {#if g.more.length}{@render section(groupKey(k, '~more'), 'More', { items: g.more, more: [] }, level + 1, true, fx)}{/if}
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (arrow keys are delegated to the controls inside) -->
<nav aria-label={label} data-walkthrough="nav" {onkeydown}>
  {#if collapsed}
    <ul class="rail">
      {#each tree ?? [] as g (g.group)}
        <li>
          <button type="button" class="railbtn" data-nav data-rail={g.group} aria-label={g.group} title={g.group} aria-haspopup="true" aria-expanded={String(fly === g.group)} aria-controls="fly" class:here={holds(g, current)} onclick={() => openFly(g.group)}>
            {@render glyph(iconOf(g), g.group)}
          </button>
        </li>
      {/each}
    </ul>
    {#if flyGroup}
      <div class="fly" id="fly" role="group" aria-label={flyGroup.group}><h2 class="flytitle">{flyGroup.group}</h2>{@render body(flyGroup, flyGroup.group, 1, false, 'fly-')}</div>
    {/if}
  {/if}
  <!-- Stable DOM: collapsing hides the tree and the density control (nothing torn down); CSS does the rest. -->
  <div class="tree" hidden={collapsed}>
    {#if pins?.length}
      <h2 class="pinned" id="pinned">Pinned</h2>
      <ul aria-labelledby="pinned">{#each pins as p (p.id)}{@render link(p)}{/each}</ul>
    {/if}
    {#each tree ?? [] as g (g.group)}{@render section(g.group, g.group, g, 1, false)}{/each}
  </div>
  {#if !(tree ?? []).length}<p class="empty">No panels yet. Enable a plugin to add one here.</p>{/if}
  {#if !fixed}
    <div class="foot">
      <button type="button" class="tool" aria-expanded={String(!collapsed)} aria-label={collapsed ? 'Expand menu' : 'Collapse menu'} title={collapsed ? 'Expand menu' : 'Collapse menu'} onclick={() => ((fly = ''), emit(me, 'navrail'))}><span class="chev" aria-hidden="true"></span></button>
      <li-segmented hidden={collapsed} label="Row density" value={density} options={DENS} onchange={(e) => (e.stopPropagation(), emit(me, 'navdensity', { value: e.detail.value }))}></li-segmented>
    </div>
  {/if}
</nav>
