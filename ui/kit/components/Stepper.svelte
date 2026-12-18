<svelte:options
  customElement={{
    tag: 'li-stepper',
    shadow: 'open',
    props: { current: { type: 'Number', reflect: true } },
    extend: kit(css),
  }}
/>

<script>
  // li-stepper: multi-step form. Each light-DOM child is a step (name from data-label); only the
  // current one is shown. Next checks that step's fields (checkValidity, reportValidity on the
  // first bad one) before moving on; the last Next fires `complete`. The step list lets you go
  // back to any step already reached; "Step n of m: label" speaks in a live region.
  import { tick } from 'svelte';
  import { emit, kit } from '../src/host.js';
  import css from './stepper.css?inline';

  let { current = 0, label = 'Progress', back = 'Back', next = 'Next', finish = 'Finish' } = $props();
  const me = $host();
  let steps = $state([]);
  let reached = $state(0);
  const at = $derived(Math.min(Math.max(0, Math.floor(Number(current) || 0)), Math.max(0, steps.length - 1)));
  const said = $derived(steps.length ? `Step ${at + 1} of ${steps.length}: ${steps[at]}` : '');

  function read() {
    steps = [...me.children].map((c, i) => c.dataset.label || c.getAttribute('aria-label') || `Step ${i + 1}`);
  }
  $effect(() => {
    read();
    const mo = new MutationObserver(read);
    mo.observe(me, { childList: true, attributeFilter: ['data-label'], subtree: false });
    return () => mo.disconnect();
  });
  $effect(() => {
    [...me.children].forEach((c, i) => c.toggleAttribute('hidden', i !== at));
    if (at > reached) reached = at;
  });

  const fields = (el) => [...el.querySelectorAll('*')].filter((f) => typeof f.checkValidity === 'function' && f !== el);
  function valid() {
    const bad = fields(me.children[at] || me).find((f) => !f.checkValidity());
    if (!bad) return true;
    bad.reportValidity?.();
    bad.focus?.();
    return false;
  }

  async function go(i) {
    if (i === at || i < 0 || i >= steps.length) return;
    current = i;
    me.current = i;
    emit(me, 'step', { index: i, label: steps[i] });
    await tick();
    const pane = me.children[i];
    (pane?.querySelector('[autofocus]') || pane)?.focus?.({ preventScroll: false });
  }

  function forward() {
    if (!valid()) return;
    if (at === steps.length - 1) return emit(me, 'complete', { index: at });
    reached = Math.max(reached, at + 1);
    go(at + 1);
  }
</script>

<nav class="head" part="steps" aria-label={label}>
  <ol class="steps">
    {#each steps as s, i}
      <li class:done={i < at} class:now={i === at}>
        <button
          type="button"
          class="dot"
          aria-current={i === at ? 'step' : undefined}
          disabled={i > reached || undefined}
          onclick={() => go(i)}
        ><span class="n" aria-hidden="true">{i + 1}</span><span class="t">{s}</span></button>
      </li>
    {/each}
  </ol>
</nav>
<div class="body" part="body"><slot></slot></div>
<div class="foot" part="actions">
  <button type="button" class="btn" disabled={at === 0 || undefined} onclick={() => go(at - 1)}>{back}</button>
  <button type="button" class="btn primary" data-focus onclick={forward}>{at === steps.length - 1 ? finish : next}</button>
</div>
<span class="sr" role="status" aria-live="polite">{said}</span>
