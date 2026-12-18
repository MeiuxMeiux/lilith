<script>
  // Flyer from the media library: Choose flyer opens the shared li-media-picker (single,
  // images only); the event keeps only the media id. Remove clears it. The picked alt
  // text names it here; an id from an earlier session reads as "Flyer chosen".
  let { api = null, value = '', onpick } = $props();
  let open = $state(false);
  let alt = $state('');

  function chose(e) {
    open = false;
    const it = e.detail?.items?.[0];
    if (!it?.id) return;
    alt = String(it.alt ?? '');
    onpick?.(String(it.id));
  }
</script>

<div class="row" data-flyer>
  <span class="grow note" data-flyer-name>
    {#if value}Flyer: {alt || 'chosen'}{:else}No flyer yet.{/if}
  </span>
  <li-button variant="secondary" data-act="flyer-pick" onclick={() => (open = true)}>{value ? 'Change flyer' : 'Choose flyer'}</li-button>
  {#if value}<li-button variant="secondary" data-act="flyer-clear" onclick={() => ((alt = ''), onpick?.(''))}>Remove flyer</li-button>{/if}
  <li-media-picker {open} {api} onclose={() => (open = false)} onpick={chose}></li-media-picker>
</div>
