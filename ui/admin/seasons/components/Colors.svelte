<script>
  // Per-token overrides: one li-switch per token (dark and light always override the same
  // set, as the server requires), then one li-color-wheel per overridden token in each
  // variant, with a token-class preview. A server contrast refusal for this season shows
  // in its variant, naming the failing pair; the panel computes no contrast of its own.
  import { toHex } from '../../../kit/components/ColorWheel.svelte';
  import { TOKENS } from '../src/api.js';
  import Swatches from './Swatches.svelte';

  let { dark = $bindable({}), light = $bindable({}), contrast = null } = $props();
  const start = toHex(0.6, 0.15, 280); // the wheel's own resting colour
  const on = $derived(TOKENS.filter((t) => t in dark));
  const vars = [['dark', 'Dark'], ['light', 'Light']];
  const bad = (v, t) => contrast?.variant === v && contrast.pair.includes(t);

  function flip(t, yes) {
    const d = { ...dark }, l = { ...light };
    if (yes) (d[t] ??= l[t] ?? start), (l[t] ??= d[t]);
    else delete d[t], delete l[t];
    (dark = d), (light = l);
  }
  function set(v, t, hex) {
    if (!/^#[0-9a-f]{6}$/i.test(hex ?? '')) return;
    if (v === 'dark') dark = { ...dark, [t]: hex.toLowerCase() };
    else light = { ...light, [t]: hex.toLowerCase() };
  }
</script>

<fieldset class="stack" data-colors>
  <legend>Colour overrides</legend>
  <div class="row">
    {#each TOKENS as t (t)}
      <li-switch label={`Override ${t}`} data-token={t} checked={t in dark} onchange={(e) => flip(t, e.detail.checked)}></li-switch>
    {/each}
  </div>
  {#each vars as [v, label] (v)}
    <div class="stack" data-variant-group={v}>
      <span class="row"><strong>{label}</strong><Swatches id="-draft" variant={v} /></span>
      {#if on.length}
        <div class="row">
          {#each on as t (t)}
            <li-color-wheel label={`${t} (${v})`} data-wheel={`${v}/${t}`} data-bad={bad(v, t) ? '' : undefined}
              value={(v === 'dark' ? dark : light)[t]} onchange={(e) => set(v, t, e.detail?.value)}></li-color-wheel>
          {/each}
        </div>
      {/if}
      {#if contrast?.variant === v}
        <p class="err" role="alert" data-err="contrast">
          {contrast.text}{#if contrast.pair.length === 2}{' '}<span data-pair>Failing pair: {contrast.pair[0]} on {contrast.pair[1]}.</span>{/if}
        </p>
      {/if}
    </div>
  {/each}
  {#if !on.length}<p class="note">No overrides: the skin's own colours stay.</p>{/if}
</fieldset>
