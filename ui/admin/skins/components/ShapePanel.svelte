<svelte:options customElement={{ tag: 'li-skin-shape', shadow: 'open', extend: kit(css) }} />

<script>
  // li-skin-shape: corner radius, accent glow, and the background: flat, gradient
  // (radial or linear, angle, strength), animated (an li-motion preset) or an image file
  // (precheck only: type and the loader's 256 KB cap; the server re-encodes). Emits `edit`.
  import { emit, kit } from '../../../kit/src/host.js';
  import { ANIMATED, BG_KINDS, IMAGE_EXT, IMAGE_MAX } from '../src/model.js';
  import css from './panel.css?inline';

  let { skin = null } = $props();
  const me = $host();
  let note = $state('');
  const edit = (e) => emit(me, 'edit', e);
  const val = (e) => e.detail.value;

  async function image(e) {
    const f = e.detail.files[0];
    const ext = f?.name.split('.').pop().toLowerCase().replace('jpeg', 'jpg');
    if (!f || !IMAGE_EXT.includes(ext)) return (note = e.detail.rejected[0]?.reason ?? 'webp, png or jpg only');
    note = '';
    edit({ op: 'asset', value: { ext, bytes: new Uint8Array(await f.arrayBuffer()) } });
  }
</script>

{#if skin}
  <div class="stack">
    <li-slider label="Corner radius (rem)" min={0} max={2} step={0.125} value={skin.radius} onchange={(e) => edit({ op: 'radius', value: val(e) })}></li-slider>
    <h3>Glow</h3>
    <li-slider label="Glow size (px)" min={0} max={64} value={skin.glow.size} onchange={(e) => edit({ op: 'glow', size: val(e) })}></li-slider>
    <li-slider label="Glow strength (%)" min={0} max={100} value={skin.glow.strength} onchange={(e) => edit({ op: 'glow', strength: val(e) })}></li-slider>
    <h3>Background</h3>
    <li-radio-group label="Background" value={skin.bg.kind} onchange={(e) => edit({ op: 'bg', kind: val(e) })}>
      {#each BG_KINDS as k (k)}<li-radio value={k} label={k} disabled={k === 'image' && !skin.asset}></li-radio>{/each}
    </li-radio-group>
    {#if skin.bg.kind === 'gradient' || skin.bg.kind === 'animated'}
      <li-radio-group label="Gradient shape" value={skin.bg.shape} onchange={(e) => edit({ op: 'bg', shape: val(e) })}>
        <li-radio value="radial" label="Corner glow"></li-radio>
        <li-radio value="linear" label="Linear wash"></li-radio>
      </li-radio-group>
      {#if skin.bg.shape === 'linear'}
        <li-slider label="Angle (deg)" min={0} max={360} step={15} value={skin.bg.angle} onchange={(e) => edit({ op: 'bg', angle: val(e) })}></li-slider>
      {/if}
      <li-slider label="Gradient strength (%)" min={0} max={100} value={skin.bg.strength} onchange={(e) => edit({ op: 'bg', strength: val(e) })}></li-slider>
    {/if}
    {#if skin.bg.kind === 'animated'}
      <li-select label="Animation" value={skin.bg.preset} onchange={(e) => edit({ op: 'bg', preset: val(e) })}>
        {#each ANIMATED as p (p)}<li-option value={p}>{p}</li-option>{/each}
      </li-select>
    {/if}
    <li-file-drop accept=".webp,.png,.jpg,.jpeg" max-size={IMAGE_MAX} label="Background image: drop a file or press Enter" onfiles={image}></li-file-drop>
    {#if skin.asset}
      <li-button variant="secondary" onclick={() => edit({ op: 'asset', value: null })}>Remove image</li-button>
    {/if}
    {#if note}<p class="warn" role="alert">{note}</p>{/if}
  </div>
{/if}
