<svelte:options
  customElement={{
    tag: 'li-card-bg',
    shadow: 'open',
    props: {
      variants: { type: 'String' },
      src: { type: 'String' },
      base: { type: 'String' },
      placeholder: { type: 'String' },
      colour: { type: 'String' },
      x: { type: 'Number' },
      y: { type: 'Number' },
      sizes: { type: 'String' },
      alt: { type: 'String' },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-card-bg: a card whose background is an uploaded image, with slotted text on top.
  // Paint order: dominant colour, then the tiny placeholder, then the real image (srcset
  // from the width variants) fades in once loaded. The focal point (x,y in 0..1) drives
  // object-position. A --li-scrim layer, faded in with a mask, sits under the text so
  // --li-text on it keeps AA. Reduced motion: no fade, no sheen. Values arrive through
  // CSSOM setProperty only, after validation (hex colour, URLs without spaces or commas).
  // `variants`: JSON [{url | key, width}] (key is joined to `base`), smallest first.
  import { kit } from '../src/host.js';
  import css from './card-bg.css?inline';

  let { variants = '', src = '', base = '', placeholder = '', colour = '', x = 0.5, y = 0.5, sizes = '100vw', alt = '' } =
    $props();
  let loaded = $state(false);
  let media;
  const safe = (u) => typeof u === 'string' && /^[^\s,"'()<>\\]+$/.test(u);
  const clamp = (v) => Math.min(1, Math.max(0, Number.isFinite(+v) ? +v : 0.5));
  const list = $derived(parse(variants));
  const set = $derived(list.map((v) => `${v.url} ${v.width}w`).join(', '));
  const best = $derived(safe(src) ? src : (list.at(-1)?.url ?? ''));

  function parse(raw) {
    let arr = raw;
    if (typeof raw === 'string') {
      try {
        arr = raw ? JSON.parse(raw) : [];
      } catch {
        arr = [];
      }
    }
    if (!Array.isArray(arr)) return [];
    return arr
      .map((v) => ({ url: v?.url ?? (base && v?.key ? `${base}${v.key}` : ''), width: Math.floor(Number(v?.width)) }))
      .filter((v) => safe(v.url) && v.width > 0)
      .sort((a, b) => a.width - b.width);
  }

  $effect(() => {
    const c = String(colour ?? '').trim();
    if (/^#[0-9a-fA-F]{6}$/.test(c)) media.style.setProperty('--li-card-dominant', c);
    else media.style.removeProperty('--li-card-dominant');
  });
  $effect(() => {
    media.style.setProperty('--li-card-pos', `${Math.round(clamp(x) * 100)}% ${Math.round(clamp(y) * 100)}%`);
  });
  $effect(() => {
    void best;
    loaded = false;
  });
</script>

<div bind:this={media} class="media" part="media" aria-hidden={alt ? undefined : 'true'}>
  {#if safe(placeholder)}<img class="ph" part="placeholder" src={placeholder} alt="" />{/if}
  {#if best}
    <img
      class="img"
      class:loaded
      part="image"
      src={best}
      srcset={set || undefined}
      sizes={set ? sizes : undefined}
      alt={alt}
      decoding="async"
      loading="lazy"
      onload={() => (loaded = true)}
    />
  {/if}
  <span class="sheen" part="sheen"></span>
  <span class="scrim" part="scrim"></span>
</div>
<div class="body" part="body"><slot></slot></div>
