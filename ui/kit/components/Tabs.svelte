<svelte:options
  customElement={{
    tag: 'li-tabs',
    shadow: 'open',
    props: { selected: { type: 'Number', reflect: true } },
    extend: kit(css),
  }}
/>

<script module>
  let n = 0;
</script>

<script>
  // li-tabs: light-DOM <li-tab> and <li-panel> children, paired by order. The kit sets
  // role=tab/tabpanel, ids, aria-selected/controls/labelledby and a roving tabindex on
  // them (same tree, so id references resolve). Arrows wrap, Home/End jump; focus
  // activates (automatic activation). A `disabled` tab is skipped.
  import { emit, kit } from '../src/host.js';
  import css from './tabs.css?inline';

  let { selected = 0, label = '' } = $props();
  const me = $host();
  const uid = `li-tabs-${++n}`;
  const kids = (tag) => [...me.children].filter((c) => c.localName === tag);

  function sync() {
    const t = kids('li-tab');
    const p = kids('li-panel');
    t.forEach((tab, i) => {
      tab.slot = 'tab';
      tab.id ||= `${uid}-t${i}`;
      tab.setAttribute('role', 'tab');
      tab.setAttribute('aria-selected', String(i === selected));
      if (tab.hasAttribute('disabled')) tab.setAttribute('aria-disabled', 'true');
      tab.tabIndex = i === selected ? 0 : -1;
      if (p[i]) tab.setAttribute('aria-controls', (p[i].id ||= `${uid}-p${i}`));
    });
    p.forEach((panel, i) => {
      panel.setAttribute('role', 'tabpanel');
      panel.tabIndex = 0;
      panel.hidden = i !== selected;
      if (t[i]) panel.setAttribute('aria-labelledby', t[i].id);
    });
  }

  function activate(i, focus) {
    const t = kids('li-tab');
    if (!t[i] || t[i].hasAttribute('disabled')) return;
    if (i !== selected) {
      selected = i;
      me.selected = i;
      emit(me, 'change', { index: i });
    }
    sync();
    if (focus) t[i].focus();
  }

  function onkeydown(e) {
    const t = kids('li-tab');
    const on = t.map((_, k) => k).filter((k) => !t[k].hasAttribute('disabled'));
    const pos = on.indexOf(t.indexOf(e.target));
    if (pos < 0) return;
    const to = { ArrowRight: on[(pos + 1) % on.length], ArrowLeft: on[(pos - 1 + on.length) % on.length], Home: on[0], End: on.at(-1) }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    activate(to, true);
  }

  function onclick(e) {
    const tab = e.target.closest?.('li-tab');
    if (tab) activate(kids('li-tab').indexOf(tab), false);
  }

  $effect(() => {
    me.addEventListener('keydown', onkeydown);
    me.addEventListener('click', onclick);
    const mo = new MutationObserver(sync);
    mo.observe(me, { childList: true });
    return () => {
      me.removeEventListener('keydown', onkeydown);
      me.removeEventListener('click', onclick);
      mo.disconnect();
    };
  });

  $effect(() => {
    void selected;
    sync();
  });
</script>

<div role="tablist" part="tablist" class="list" aria-label={label || undefined}>
  <svelte:element this={'slot'} name="tab" />
</div>
<div part="panels" class="panels"><svelte:element this={'slot'} /></div>
