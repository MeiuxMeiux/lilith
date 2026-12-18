<svelte:options
  customElement={{
    tag: 'li-toast',
    shadow: 'open',
    props: {
      duration: { type: 'Number' },
      closeLabel: { type: 'String', attribute: 'close-label' },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-toast: a toast region. `el.show(text, { urgent, duration })` adds a message to a
  // polite (role=status) or assertive (role=alert) live region; both regions exist from
  // the start so assistive tech hears additions. Messages auto-dismiss after `duration`
  // ms (0 = sticky). Hover or focus inside pauses every timer with its remaining time;
  // leaving resumes. Esc dismisses the newest. Text renders as text, never HTML.
  import { emit, kit } from '../src/host.js';
  import css from './toast.css?inline';

  let { duration = 5000, closeLabel = 'Dismiss' } = $props();
  const me = $host();
  let items = $state([]);
  const timers = new Map();
  let seq = 0;
  let hover = false;
  let focus = false;

  function arm(id) {
    const t = timers.get(id);
    if (!t || !(t.left > 0) || hover || focus) return;
    t.at = Date.now();
    t.timer = setTimeout(() => dismiss(id), t.left);
  }

  function hold() {
    for (const t of timers.values()) {
      if (!t.timer) continue;
      clearTimeout(t.timer);
      t.timer = 0;
      t.left -= Date.now() - t.at;
    }
  }

  const update = () => (hover || focus ? hold() : timers.forEach((_, id) => arm(id)));

  function show(text, opts = {}) {
    const id = ++seq;
    items.push({ id, text: String(text), urgent: !!opts.urgent });
    timers.set(id, { left: Number(opts.duration ?? duration), timer: 0, at: 0 });
    arm(id);
    return id;
  }

  function dismiss(id) {
    const t = timers.get(id);
    if (!t) return;
    clearTimeout(t.timer);
    timers.delete(id);
    items = items.filter((i) => i.id !== id);
    emit(me, 'dismiss', { id });
  }

  me.show = show;
  me.dismiss = dismiss;

  const inside = (n) => !!n && (me.contains(n) || me.shadowRoot.contains(n));
  const on = {
    mouseenter: () => ((hover = true), update()),
    mouseleave: () => ((hover = false), update()),
    focusin: () => ((focus = true), update()),
    focusout: (e) => inside(e.relatedTarget) || ((focus = false), update()),
    keydown: (e) => {
      if (e.key !== 'Escape' || !items.length) return;
      e.preventDefault();
      dismiss(items.at(-1).id);
    },
  };

  $effect(() => {
    for (const [k, f] of Object.entries(on)) me.addEventListener(k, f);
    return () => {
      for (const [k, f] of Object.entries(on)) me.removeEventListener(k, f);
      timers.forEach((t) => clearTimeout(t.timer));
    };
  });
</script>

{#snippet toast(it)}
  <div class="toast" part="toast" class:urgent={it.urgent}>
    <span class="text">{it.text}</span>
    <button class="x" type="button" aria-label={closeLabel} onclick={() => dismiss(it.id)}>&times;</button>
  </div>
{/snippet}

<div class="stack" part="stack">
  <div role="status" aria-live="polite" class="region">
    {#each items.filter((i) => !i.urgent) as it (it.id)}{@render toast(it)}{/each}
  </div>
  <div role="alert" aria-live="assertive" class="region">
    {#each items.filter((i) => i.urgent) as it (it.id)}{@render toast(it)}{/each}
  </div>
</div>
