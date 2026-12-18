<svelte:options customElement={{ tag: 'li-skin-type', shadow: 'open', extend: kit(css) }} />

<script>
  // li-skin-type: skin name and id, type pairing (display/body/mono from the vendored
  // fonts.toml catalog only), the light/dark pair's default and the motion preset.
  // Emits `edit` ({op, ...}) only.
  import { emit, kit } from '../../../kit/src/host.js';
  import { families } from '../src/fonts.js';
  import { MOTION } from '../src/model.js';
  import css from './panel.css?inline';

  let { skin = null } = $props();
  const me = $host();
  const edit = (e) => emit(me, 'edit', e);
  const slots = [
    ['display', 'Display font', families('display').concat(families('body'))],
    ['body', 'Body font', families('body').concat(families('display'))],
    ['mono', 'Mono font', families('mono')],
  ];
</script>

{#if skin}
  <div class="stack">
    <li-input label="Skin name" value={skin.manifest.name} onchange={(e) => edit({ op: 'name', value: e.detail.value })}></li-input>
    <li-input label="Skin id" hint="a-z, 0-9 and dashes" value={skin.manifest.id} onchange={(e) => edit({ op: 'id', value: e.detail.value })}></li-input>
    <h3>Type pairing</h3>
    {#each slots as [slot, label, list] (slot)}
      <li-select {label} value={skin.fonts[slot]} onchange={(e) => edit({ op: 'font', slot, value: e.detail.value })}>
        {#each list as f (f)}<li-option value={f}>{f}</li-option>{/each}
      </li-select>
    {/each}
    <h3>Variants and motion</h3>
    <li-radio-group label="Default variant" value={skin.manifest.default_variant} onchange={(e) => edit({ op: 'variant', value: e.detail.value })}>
      <li-radio value="dark" label="Dark"></li-radio>
      <li-radio value="light" label="Light"></li-radio>
    </li-radio-group>
    <li-radio-group label="Motion" value={skin.manifest.motion} onchange={(e) => edit({ op: 'motion', value: e.detail.value })}>
      {#each MOTION as m (m)}<li-radio value={m} label={m}></li-radio>{/each}
    </li-radio-group>
  </div>
{/if}
