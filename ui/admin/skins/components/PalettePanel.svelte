<svelte:options customElement={{ tag: 'li-skin-palette', shadow: 'open', props: { variant: { type: 'String' } }, extend: kit(css) }} />

<script>
  // li-skin-palette: seed color, then every role of the variant being edited with its own
  // picker and inline contrast warnings (the AA/AAA pairs contrast.sh enforces). A hand-set
  // role is kept across seed changes until reset. Emits `edit` ({op, ...}) only.
  import { emit, kit } from '../../../kit/src/host.js';
  import { check, minFor, warningsFor } from '../src/contrast.js';
  import { colors } from '../src/model.js';
  import { ROLES } from '../src/palette.js';
  import css from './panel.css?inline';

  let { skin = null, variant = 'dark' } = $props();
  const me = $host();
  const c = $derived(skin ? colors(skin)[variant] : null);
  const min = $derived(skin ? minFor(skin.manifest.id) : 4.5);
  const results = $derived(c ? check(c, min) : []);
  const best = (role) => results.filter((r) => r.fg === role || r.bg === role).reduce((m, r) => Math.min(m, r.ratio), Infinity);
  const edit = (e) => emit(me, 'edit', e);
</script>

{#if skin}
  <div class="stack">
    <li-color-picker label="Seed color" swatches="accent" value={skin.seed} onchange={(e) => edit({ op: 'seed', value: e.detail.value })}></li-color-picker>
    <p class="note">Editing the {variant} variant. Target: {min === 7 ? 'AAA 7:1' : 'AA 4.5:1'}.</p>
    {#each ROLES as role (role)}
      {@const warns = warningsFor(results, role)}
      <div class="role" data-role={role}>
        <div class="head">
          <span class="name">--li-{role}</span>
          {#if Number.isFinite(best(role))}<span class="lvl">lowest {best(role)}:1</span>{/if}
          {#if skin.locked[variant][role]}
            <li-button variant="secondary" onclick={() => edit({ op: 'unlock', variant, role })}>Reset {role}</li-button>
          {/if}
        </div>
        <li-color-picker label={role} swatches="" value={c[role]} onchange={(e) => edit({ op: 'role', variant, role, value: e.detail.value })}></li-color-picker>
        {#each warns as w (w.fg + w.bg)}
          <p class="warn" data-warn>{w.fg} on {w.bg}: {w.ratio}:1, below {min === 7 ? 'AAA 7' : 'AA 4.5'}</p>
        {/each}
      </div>
    {/each}
  </div>
{/if}
