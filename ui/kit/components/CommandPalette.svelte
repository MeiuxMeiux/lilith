<svelte:options
  customElement={{
    tag: 'li-command-palette',
    shadow: 'open',
    props: { open: { type: 'Boolean', reflect: true } },
    extend: kit(css),
  }}
/>

<script module>
  export { score } from '../src/palette.js';
</script>

<script>
  // li-command-palette: Ctrl/Cmd+K (anywhere in the document) toggles a modal dialog
  // with a combobox field over a listbox of light-DOM <li-command value hint keywords>
  // children, fuzzy-ranked as you type over the text and the (hidden) keywords; an empty
  // query keeps document order, so a host lists pins and recents first. Up/Down move aria-activedescendant (wrap),
  // Enter runs (`command` event {value}), Esc, a backdrop click or Ctrl/Cmd+K close it
  // (`close` event) and focus returns to the element that had it. Tab stays in the field.
  // Grouped commands (`group`, `detail`; src/palette.js rank) follow the ranked ones; typing emits `query` {q}.
  import { emit, kit } from '../src/host.js';
  import { cap, rank, read as list } from '../src/palette.js';
  import css from './command-palette.css?inline';

  let { open = false, label = 'Commands', placeholder = 'Type a command' } = $props();
  const me = $host();
  let cmds = $state([]);
  let q = $state('');
  let active = $state(0);
  let field = $state();
  let back = null;
  // Focus to restore: the deepest active element, through open shadow roots (a host's own button).
  const deep = (a = document.activeElement) => (a?.shadowRoot?.activeElement ? deep(a.shadowRoot.activeElement) : a);
  // Only a capped slice renders (CAP scored rows + grouped); `more` counts the rest.
  const all = $derived(rank(cmds, q));
  const hits = $derived(cap(all));
  const more = $derived(all.length - hits.length);
  const read = () => (cmds = list(me));
  $effect(() => void (active >= hits.length && (active = 0)));

  const show = () => (open = me.open = true);

  function close() {
    if (!open) return;
    open = false;
    me.open = false;
    q = '';
    active = 0;
    emit(me, 'close');
    const b = back;
    back = null;
    if (b?.isConnected && b !== document.body) b.focus();
  }

  function run(i) {
    const c = hits[i];
    if (!c) return;
    close();
    emit(me, 'command', { value: c.value });
  }

  $effect(() => {
    read();
    const mo = new MutationObserver(read);
    mo.observe(me, { childList: true, subtree: true, characterData: true, attributeFilter: ['value', 'hint', 'keywords', 'group', 'detail'] });
    const onkey = (e) => {
      if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'k') return;
      e.preventDefault();
      open ? close() : show();
    };
    document.addEventListener('keydown', onkey);
    return () => (mo.disconnect(), document.removeEventListener('keydown', onkey));
  });

  $effect(() => {
    if (!open || !field) return;
    back ??= deep();
    field.focus();
  });

  function onkeydown(e) {
    const n = hits.length;
    const to = { ArrowDown: active + 1, ArrowUp: active - 1 }[e.key];
    if (to !== undefined) return void (e.preventDefault(), n && (active = (to + n) % n));
    if (e.key === 'Enter') return void (e.preventDefault(), run(active));
    if (e.key === 'Tab') return void e.preventDefault();
    if (e.key === 'Escape') return void (e.preventDefault(), e.stopPropagation(), close());
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" part="backdrop" onclick={close}></div>
  <div class="dialog" part="dialog" role="dialog" aria-modal="true" aria-label={label}>
    <input
      bind:this={field}
      bind:value={q}
      oninput={(e) => ((active = 0), emit(me, 'query', { q: e.currentTarget.value }))}
      class="field"
      part="field"
      type="text"
      role="combobox"
      autocomplete="off"
      spellcheck="false"
      aria-label={label}
      aria-autocomplete="list"
      aria-controls="lb"
      aria-expanded={hits.length ? 'true' : 'false'}
      aria-activedescendant={hits.length ? `o${active}` : undefined}
      {placeholder}
      {onkeydown}
    />
    <ul id="lb" role="listbox" part="listbox" class="list" aria-label={label}>
      {#each hits as c, i (c.i)}
        {#if c.head}<li role="presentation" class="group">{c.head}</li>{/if}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id={`o${i}`}
          role="option"
          class:active={i === active}
          aria-selected={i === active ? 'true' : 'false'}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => run(i)}
        >{c.text}{#if c.detail}<span class="detail">{c.detail}</span>{/if}{#if c.hint}<kbd class="hint">{c.hint}</kbd>{/if}</li>
      {/each}
    </ul>
    <p class="empty" role="status">{hits.length ? (more ? `${more} more: type to narrow` : '') : 'No matches'}</p>
  </div>
{/if}
