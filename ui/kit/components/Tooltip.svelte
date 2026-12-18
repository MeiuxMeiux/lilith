<svelte:options customElement={{ tag: 'li-tooltip', shadow: 'open', extend: kit(css) }} />

<script module>
  let n = 0;
</script>

<script>
  // li-tooltip: wraps one trigger element. Shows on hover and on focus, hides on leave,
  // blur or Esc. The tip text lives in a light-DOM role=tooltip span (slot "tip") so the
  // trigger's aria-describedby resolves in the same tree. Never writes a title attribute.
  import { kit } from '../src/host.js';
  import css from './tooltip.css?inline';

  let { text = '' } = $props();
  const me = $host();
  const id = `li-tip-${++n}`;
  let shown = $state(false);
  const tip = document.createElement('span');
  tip.slot = 'tip';
  tip.id = id;
  tip.setAttribute('role', 'tooltip');

  function link() {
    const t = [...me.children].find((c) => c !== tip);
    if (!t) return;
    const ids = (t.getAttribute('aria-describedby') ?? '').split(/\s+/).filter(Boolean);
    if (!ids.includes(id)) t.setAttribute('aria-describedby', [...ids, id].join(' '));
  }

  const on = {
    mouseenter: () => (shown = true),
    mouseleave: () => (shown = me.matches(':focus-within')),
    focusin: () => (shown = true),
    focusout: () => (shown = false),
    keydown: (e) => {
      if (e.key === 'Escape' && shown) shown = false;
    },
  };

  $effect(() => {
    me.append(tip);
    link();
    for (const [k, f] of Object.entries(on)) me.addEventListener(k, f);
    return () => {
      tip.remove();
      for (const [k, f] of Object.entries(on)) me.removeEventListener(k, f);
    };
  });

  $effect(() => {
    tip.textContent = text;
  });
</script>

<span class="wrap">
  <svelte:element this={'slot'} onslotchange={link} />
  <span class="tip" part="tip" hidden={!shown}><svelte:element this={'slot'} name="tip" /></span>
</span>
