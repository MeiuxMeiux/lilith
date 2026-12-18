<script>
  // Poster for the saved event: pick a size, see it, download the PNG. The server renders it
  // from the skin's poster template (no outside service); edits show after Save.
  import { POSTER_SIZES, posterUrl } from '../src/api.js';

  let { e } = $props();
  let size = $state('feed');
  const pick = $derived(POSTER_SIZES.find((s) => s.value === size) ?? POSTER_SIZES[0]);
  const url = $derived(posterUrl(e, pick.value));
  const options = POSTER_SIZES.map(({ value, label }) => ({ value, label }));

  function download() {
    const a = document.createElement('a');
    a.href = url;
    a.download = `poster-${pick.value}.png`;
    a.click();
  }
</script>

<div class="stack poster" data-poster>
  <div class="row">
    <span class="grow name">Poster</span>
    <li-button variant="secondary" data-act="poster-download" onclick={download}>Download PNG</li-button>
  </div>
  <li-segmented label="Poster size" data-field="poster-size" value={size} {options} onchange={(ev) => (size = ev.detail?.value ?? size)}></li-segmented>
  <img class="poster-img" data-poster-img src={url} width={pick.w} height={pick.h} alt={`Poster preview, ${pick.label}`} loading="lazy" />
  <p class="note">Shows the last saved version. Save to update it.</p>
</div>
