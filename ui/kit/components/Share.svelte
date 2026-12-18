<svelte:options
  customElement={{
    tag: 'li-share',
    shadow: 'open',
    props: {
      url: { type: 'String' },
      title: { type: 'String' },
      container: { type: 'String' },
      matrix: { type: 'Array' },
      qrSvg: { type: 'String', attribute: 'qr-svg' },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-share: Copy link, Copy as quote, Share (only when navigator.share exists) and an
  // optional QR. The quote is the last text selection inside the element with id
  // `container` (cleared selection = `title`), formatted "quote" + link. Clipboard success
  // shows an li-toast; when the clipboard is missing or denied, the text appears selected in
  // a read-only field to copy by hand and `copyerror` {kind, reason: unavailable|denied}
  // fires. QR: a server-made `matrix` (bool rows) or `qr-svg` string (only viewBox and path d
  // are used), drawn with token colours; hidden when neither is given. No network calls.
  import { tick } from 'svelte';
  import { emit, kit } from '../src/host.js';
  import { canShare, copy, picked, qrPath, quote, rows, svgParts } from '../src/share.js';
  import css from './share.css?inline';
  import './Button.svelte';
  import './Toast.svelte';

  let { url = '', title = '', container = '', matrix = null, qrSvg = '', qrLabel = 'QR code for this link' } = $props();
  const me = $host();
  const SAY = { unavailable: 'Copying is not available here.', denied: 'Copying was blocked.' };
  const native = canShare();
  let last = '';
  let toast = $state();
  let field = $state();
  let manual = $state('');
  let reason = $state('');

  const link = () => url || location.href;
  const box = () => (container ? document.getElementById(container) : null);
  const qr = $derived.by(() => {
    const m = rows(matrix);
    if (m) return { vb: [0, 0, m.length + 8, m.length + 8], d: qrPath(m) };
    return svgParts(qrSvg);
  });

  function seen() {
    const t = picked(box());
    if (t) last = t;
    else if (!me.matches(':focus-within')) last = '';
  }

  $effect(() => {
    document.addEventListener('selectionchange', seen);
    return () => document.removeEventListener('selectionchange', seen);
  });

  async function put(kind, text) {
    const why = await copy(text);
    if (!why) {
      manual = '';
      toast?.show(kind === 'quote' ? 'Quote copied' : 'Link copied');
      emit(me, 'copy', { kind, text });
      return;
    }
    manual = text;
    reason = why;
    emit(me, 'copyerror', { kind, reason: why });
    await tick();
    field?.focus();
    field?.select();
  }

  const copyLink = () => put('link', link());
  const copyQuote = () => put('quote', quote(picked(box()) || last || title, link()));

  async function share() {
    try {
      await navigator.share({ title: title || undefined, url: link() });
      emit(me, 'share', { url: link() });
    } catch (e) {
      if (e?.name !== 'AbortError') toast?.show('Sharing failed.', { urgent: true });
    }
  }

  function close() {
    manual = '';
    me.focus();
  }

  function onkey(e) {
    if (e.key !== 'Escape' || !manual) return;
    e.preventDefault();
    e.stopPropagation();
    close();
  }
</script>

<!-- li-button wraps a native button: keys and role come with it -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="actions" part="actions" role="group" aria-label="Share">
  <li-button data-act="link" data-focus variant="secondary" onclick={copyLink}>Copy link</li-button>
  <li-button data-act="quote" variant="secondary" onclick={copyQuote}>Copy as quote</li-button>
  {#if native}
    <li-button data-act="share" variant="secondary" onclick={share}>Share</li-button>
  {/if}
</div>
{#if manual}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div class="manual" part="manual" role="group" aria-labelledby="li-share-why" data-reason={reason} onkeydown={onkey}>
    <p id="li-share-why" class="why" role="alert">{SAY[reason]} The text is selected: press Ctrl+C, or long-press to copy.</p>
    <textarea bind:this={field} readonly rows="3" aria-label="Text to copy" value={manual}></textarea>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <li-button data-act="done" variant="ghost" onclick={close}>Done</li-button>
  </div>
{/if}
{#if qr}
  <svg class="qr" part="qr" viewBox={qr.vb.join(' ')} role="img" aria-label={qrLabel} shape-rendering="crispEdges">
    <rect class="qr-bg" x={qr.vb[0]} y={qr.vb[1]} width={qr.vb[2]} height={qr.vb[3]} />
    <path class="qr-fg" d={qr.d} />
  </svg>
{/if}
<li-toast bind:this={toast} part="toast"></li-toast>
