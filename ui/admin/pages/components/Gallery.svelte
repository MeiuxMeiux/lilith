<script>
  // Gallery block form: the images in order, each with alt text, Move earlier / later and
  // Remove; reorder by drag (the handle row is draggable) or by keyboard (Alt+Arrow on an
  // image's handle; the block's own Alt+Arrow is not triggered). Add images opens the
  // shared li-media-picker (multiple). Changes go through `onchange(nextBlock)`.
  import { tick } from 'svelte';
  import { add, gallery, images, reorder, thumb } from '../src/gallery.js';

  let { b, onchange, api = null, bad = false } = $props();
  const imgs = $derived(images(b));
  let picking = $state(false);
  let dragged = $state(-1);
  let live = $state('');
  let root;

  const put = (xs) => onchange(gallery(b, xs));
  async function mv(from, to, focus = false) {
    const next = reorder(imgs, from, to);
    if (next === imgs) return;
    put(next);
    live = `Image moved to position ${to + 1} of ${next.length}.`;
    await tick();
    if (focus) root?.querySelector(`[data-img="${to}"] [data-img-handle]`)?.focus();
  }
  function keys(e, i) {
    if (!e.altKey || !['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.key)) return;
    e.preventDefault();
    e.stopPropagation();
    mv(i, i + (e.key === 'ArrowUp' || e.key === 'ArrowLeft' ? -1 : 1), true);
  }
  const start = (e, i) => ((dragged = i), e.dataTransfer?.setData('text/plain', String(i)));
  function dropAt(e, i) {
    e.preventDefault();
    const from = dragged >= 0 ? dragged : Number(e.dataTransfer?.getData('text/plain'));
    dragged = -1;
    if (Number.isInteger(from)) mv(from, i);
  }
  const alt = (i, v) => put(imgs.map((x, j) => (j === i ? { ...x, alt: v } : x)));
</script>

<div class="stack" bind:this={root} data-gallery>
  {#if !imgs.length}<p class="note" data-gallery-empty>No images yet.</p>{/if}
  <ol class="rows gallery">
    {#each imgs as img, i (img.src)}
      <li class="card item" data-img={i} draggable="true" ondragstart={(e) => start(e, i)}
        ondragover={(e) => e.preventDefault()} ondrop={(e) => dropAt(e, i)} ondragend={() => (dragged = -1)}>
        <span class="handle" role="button" tabindex="0" data-img-handle aria-roledescription="sortable image"
          aria-label={`Image ${i + 1} of ${imgs.length}: ${img.alt || 'no alt text'}. Alt plus arrow keys to move.`}
          onkeydown={(e) => keys(e, i)}>⠿</span>
        {#if thumb(img.src)}<img class="mini" src={thumb(img.src)} alt="" />{/if}
        <li-input class="grow" label={`Image ${i + 1} alt text`} data-field="img-alt" required value={img.alt}
          error={bad && !img.alt.trim() ? 'Alt text is required.' : ''} oninput={(e) => alt(i, e.currentTarget.value ?? '')}></li-input>
        <li-button variant="secondary" data-act="img-up" disabled={i === 0} onclick={() => mv(i, i - 1)}>Move earlier</li-button>
        <li-button variant="secondary" data-act="img-down" disabled={i === imgs.length - 1} onclick={() => mv(i, i + 1)}>Move later</li-button>
        <li-button variant="secondary" data-act="img-remove" onclick={() => put(imgs.filter((_, j) => j !== i))}>Remove</li-button>
      </li>
    {/each}
  </ol>
  <p class="sr" role="status" data-gallery-live>{live}</p>
  <li-button variant="secondary" data-act="gallery-add" onclick={() => (picking = true)}>Add images</li-button>
  <li-media-picker multiple open={picking} {api} onclose={() => (picking = false)}
    onpick={(e) => ((picking = false), put(add(imgs, e.detail.items)))}></li-media-picker>
</div>
