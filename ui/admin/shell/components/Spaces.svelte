<svelte:options
  customElement={{
    tag: 'li-admin-spaces',
    shadow: 'open',
    props: { spaces: { type: 'Array' }, current: { type: 'String', reflect: true }, landing: { type: 'String' } },
    extend: kit(css),
  }}
/>

<script>
  // li-admin-spaces (W3-05b): the space switcher in the shell header. Stateless: the
  // shell owns the current space and hides this element when the nav says `rail: false`.
  // A skinned segmented switch (radiogroup of icon-led buttons, arrow keys move; never a
  // bare select or a 'Space' label); a pin glyph re-pins the user's landing space.
  // Events: `space` {id}, `spacepin` {id}.
  import { emit, kit } from '../../../kit/src/host.js';
  import { iconFor, paths } from '../src/icons.js';
  import css from './spaces.css?inline';

  let { spaces = [], current = '', landing = '' } = $props();
  const me = $host();
  const list = $derived(Array.isArray(spaces) ? spaces : []);
  const go = (id) => id && id !== current && emit(me, 'space', { id });
  function key(e) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!step || !list.length) return;
    e.preventDefault();
    const at = list.findIndex((s) => s.id === current);
    const next = list[(at + step + list.length) % list.length];
    go(next.id);
    queueMicrotask(() => me.shadowRoot?.querySelector(`[data-space="${next.id}"]`)?.focus());
  }
</script>

{#snippet glyph(name, fallback)}
  {@const d = paths(name)}
  {#if d.length}<svg class="glyph" viewBox="0 0 24 24" aria-hidden="true" focusable="false">{#each d as p, i (i)}<path d={p} />{/each}</svg>
  {:else}<span class="tile" aria-hidden="true">{fallback.slice(0, 1).toUpperCase()}</span>{/if}
{/snippet}

<div class="spaces" data-walkthrough="spaces">
  <div class="seg" role="radiogroup" aria-label="Switch area" tabindex="-1" onkeydown={key}>
    {#each list as s, i (s.id)}
      {@const on = s.id === current}
      <button type="button" role="radio" aria-checked={on} tabindex={on || (!current && i === 0) ? 0 : -1} data-space={s.id} onclick={() => go(s.id)}>
        {@render glyph(iconFor(s), s.label || s.id)}<span class="lbl">{s.label}</span>
      </button>
    {/each}
  </div>
  {#if current && current !== landing}
    <button type="button" class="pin" data-pin title="Open this area first when you sign in" onclick={() => emit(me, 'spacepin', { id: current })}>
      {@render glyph('pin', 'P')}<span class="lbl">Land here</span>
    </button>
  {:else if current}
    <span class="home" data-landing title="You land here when you sign in">{@render glyph('pin', 'P')}<span class="sr">Your landing space</span></span>
  {/if}
</div>
