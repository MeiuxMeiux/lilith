<script>
  // One item's thumbnail: the local preview when this session has one, else a swatch in
  // the item's stored colour (set through CSSOM, never a style string) with its kind.
  let { i, src = '' } = $props();
  const tint = (node, c) => {
    const set = (v) => (/^#[0-9a-fA-F]{6}$/.test(v ?? '') ? node.style.setProperty('--tint', v) : node.style.removeProperty('--tint'));
    set(c);
    return { update: set };
  };
</script>

<span class="thumb" use:tint={i.colour} data-thumb>
  {#if src && i.kind === 'image'}
    <img {src} alt={i.meta.alt} />
  {:else}
    <span class="kind">{i.kind || 'file'}</span>
  {/if}
</span>
