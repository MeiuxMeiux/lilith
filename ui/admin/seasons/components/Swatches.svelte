<script>
  // Preview swatches for one season variant: token classes only; the colours come from the
  // panel's constructable sheet (src/preview.js) keyed on data-preview + data-variant.
  import { TOKENS } from '../src/api.js';

  let { id, variant } = $props();
</script>

<span class="swatches" data-preview={id} data-variant={variant} aria-hidden="true">
  <span class="tag">{variant}</span>
  {#each TOKENS as t (t)}<span class={`sw t-${t}`} data-token={t}></span>{/each}
</span>
