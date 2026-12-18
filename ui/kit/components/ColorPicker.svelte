<svelte:options
  customElement={{
    tag: 'li-color-picker',
    shadow: 'open',
    props: {
      value: { type: 'String', reflect: true },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css, { form: true }),
  }}
/>

<script module>
  /** 3 or 6 hex digits, optional leading '#', any case -> lowercase '#rrggbb'; else ''. */
  export function hex(s) {
    const m = String(s ?? '').trim().toLowerCase().match(/^#?([0-9a-f]{3}|[0-9a-f]{6})$/);
    if (!m) return '';
    return '#' + (m[1].length === 3 ? [...m[1]].map((c) => c + c).join('') : m[1]);
  }
</script>

<script>
  // li-color-picker: swatches bound to skin tokens (`swatches="accent ok danger"` ->
  // var(--li-accent)...) as a radiogroup with a roving tabindex (arrows wrap and pick,
  // Home/End), plus a hex text field (Enter or change commits; bad input sets
  // aria-invalid and keeps the value). Always outputs '#rrggbb' (`change`, form value).
  // No native color input. Swatch and preview colors go in through a per-instance
  // constructable sheet built only from validated token names and hex values.
  import { emit, formValue, kit } from '../src/host.js';
  import css from './color-picker.css?inline';

  let { value = '', name = '', label = 'Color', swatches = 'accent ok danger muted text surface bg border', disabled = false } =
    $props();
  const me = $host();
  const v = $derived(hex(value));
  const toks = $derived(String(swatches ?? '').split(/[\s,]+/).filter((t) => /^[a-z][a-z0-9-]*$/.test(t)));
  let hexes = $state([]);
  let cur = $state(0);
  let draft = $state('');
  let bad = $state(false);
  let own = null;
  try {
    own = new CSSStyleSheet();
  } catch {
    own = null;
  }

  const read = () => {
    const cs = getComputedStyle(me);
    return toks.map((t) => hex(cs.getPropertyValue(`--li-${t}`)));
  };

  $effect(() => {
    hexes = read();
    const root = me.shadowRoot;
    if (own && root && !root.adoptedStyleSheets.includes(own)) root.adoptedStyleSheets = [...root.adoptedStyleSheets, own];
  });

  $effect(() => {
    const rules = toks.map((t, i) => `.sw[data-i="${i}"]{background:var(--li-${t})}`);
    if (v) rules.push(`.preview{background:${v}}`);
    own?.replaceSync(rules.join('\n'));
  });

  $effect(() => {
    draft = v;
    bad = false;
    formValue(me, v || null);
  });

  const checked = $derived(hexes.findIndex((h) => h && h === v));
  const tabAt = $derived(checked >= 0 ? checked : cur);

  function set(h, token) {
    if (disabled || !h || h === v) return;
    value = h;
    me.value = h;
    emit(me, 'change', { value: h, name, token });
  }

  function pick(i) {
    cur = i;
    hexes = read();
    set(hexes[i], toks[i]);
    me.shadowRoot.querySelectorAll('.sw')[i]?.focus();
  }

  function onkeydown(e) {
    const n = toks.length;
    const i = tabAt;
    const to = { ArrowRight: i + 1, ArrowDown: i + 1, ArrowLeft: i - 1, ArrowUp: i - 1, Home: 0, End: n - 1 }[e.key];
    if (to !== undefined && n) return void (e.preventDefault(), pick((to + n) % n));
    if (e.key === ' ' || e.key === 'Enter') return void (e.preventDefault(), pick(i));
  }

  function commit() {
    const h = hex(draft);
    bad = !h;
    if (h) set(h, undefined);
  }
</script>

<span id="l" class="label">{label}</span>
<div class="row">
  <span class="preview" part="preview" aria-hidden="true"></span>
  <input
    data-focus
    class="hex"
    part="input"
    type="text"
    maxlength="7"
    autocomplete="off"
    spellcheck="false"
    placeholder="#rrggbb"
    aria-label={`${label} hex`}
    aria-invalid={bad ? 'true' : undefined}
    {disabled}
    bind:value={draft}
    onchange={commit}
    onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), commit())}
  />
</div>
<div role="radiogroup" part="swatches" class="swatches" aria-labelledby="l" aria-disabled={disabled ? 'true' : undefined}>
  {#each toks as t, i (t)}
    <button
      type="button"
      role="radio"
      class="sw"
      data-i={i}
      title={t}
      aria-label={t}
      aria-checked={i === checked ? 'true' : 'false'}
      tabindex={i === tabAt && !disabled ? 0 : -1}
      {disabled}
      {onkeydown}
      onclick={() => pick(i)}
    ></button>
  {/each}
</div>
