<script>
  // One item's thumbnail: the local preview when this session has one, else the staff
  // preview's smallest cut, loaded lazily over a swatch in the item's stored colour (set
  // through CSSOM, never a style string); the swatch stays while loading and on error.
  let { i, src = '' } = $props();
  let shown = $state(false);
  let bad = $state(false);
  const tint = (node, c) => {
    const set = (v) => (/^#[0-9a-fA-F]{6}$/.test(v ?? '') ? node.style.setProperty('--tint', v) : node.style.removeProperty('--tint'));
    set(c);
    return { update: set };
  };
</script>

<span class="thumb" use:tint={i.colour} data-thumb data-state={bad ? 'error' : shown ? 'shown' : 'loading'}>
  {#if src && i.kind === 'image' && !bad}
    <img {src} alt={i.meta.alt} loading="lazy" decoding="async" class:shown onload={() => (shown = true)} onerror={() => (bad = true)} />
  {:else}
    <span class="kind">{i.kind || 'file'}</span>
  {/if}
</span>
