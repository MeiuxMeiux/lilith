<script>
  // The pinned spot of a ticket (DS-49) over a live preview of its page. The frame is the
  // page's path on this origin as a skin preview (`?skin=`: the one framable page form),
  // sandboxed same-origin without scripts, so no island or feedback code runs inside and the
  // panel can read its layout. The marker is re-placed like the site does it: by selector
  // first, then by percent (site-islands/pin.js spot), and the frame scrolls to it. The
  // frame takes the reporter's viewport width; a narrower panel scrolls it (thin, themed).
  import { spot } from '../../../site-islands/pin.js';
  import { frameSrc } from '../src/api.js';

  let { t } = $props();
  const a = $derived(t.anchor);
  const src = $derived(a ? frameSrc(t.page_url, a.skin) : '');
  const size = $derived.by(() => {
    const m = /^(\d+)x(\d+)$/.exec(a?.viewport ?? '');
    const [w, h] = m ? [+m[1], +m[2]] : [1280, 800];
    return { w: Math.min(Math.max(w, 320), 1920), h: Math.min(Math.max(h, 240), 720) };
  });
  let mark = $state(null); // {x, y, by} in frame px, or null until the frame loads
  let frame = $state();
  let stage = $state();
  let dot = $state();
  // Sizes and the marker go through CSSOM custom properties (no style attribute; CSP-clean).
  $effect(() => {
    stage?.style.setProperty('--pin-w', `${size.w}px`);
    stage?.style.setProperty('--pin-h', `${size.h}px`);
  });
  $effect(() => {
    if (!dot || !mark) return;
    dot.style.setProperty('--pin-x', `${mark.x}px`);
    dot.style.setProperty('--pin-y', `${mark.y}px`);
  });

  function place() {
    mark = null;
    const w = frame?.contentWindow;
    if (!w?.document?.documentElement) return;
    const s = spot(a, w);
    w.scrollTo(Math.max(0, s.x - size.w / 2), Math.max(0, s.y - size.h / 2));
    mark = { x: s.x - w.scrollX, y: s.y - w.scrollY, by: s.by };
  }
</script>

{#if a}
  <section class="stack" aria-label="Pinned spot" data-anchor>
    <p class="note" data-anchor-where>
      Pinned at {a.x_pct}% across, {a.y_pct}% down{a.viewport ? `, on a ${a.viewport} screen` : ''}{a.skin ? `, skin ${a.skin}` : ''}.
      {#if mark}Placed by {mark.by === 'selector' ? 'its element' : 'percent'}.{/if}
    </p>
    {#if a.selector}<p class="code" data-anchor-sel>{a.selector}</p>{/if}
    {#if src}
      <div class="pin-view" data-pin-view>
        <div class="pin-stage" bind:this={stage}>
          <iframe bind:this={frame} {src} title="Live preview of the pinned page" sandbox="allow-same-origin" loading="lazy" onload={place} data-pin-frame></iframe>
          {#if mark}<span class="pin-mark" aria-hidden="true" bind:this={dot} data-pin-mark={mark.by}></span>{/if}
        </div>
      </div>
    {:else}
      <p class="note" data-anchor-noframe>No live preview: the report did not say which page or skin it was on.</p>
    {/if}
  </section>
{/if}
