<svelte:options customElement={{ tag: 'li-account-add-device', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-add-device: the single-use add link, shown once. `link` is the server's
  // {link, svg, expires_ms}. The QR is drawn natively from the SVG's viewBox and path
  // (src/link.js qrParts, never injected HTML) on a light token background; copy link;
  // a countdown to expiry. At 0 the link and QR are dropped. Done fires `done`.
  import { kit, emit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { clock, qrParts, secondsLeft } from '../src/link.js';

  let { link = null } = $props();
  const me = $host();
  let now = $state(Date.now());
  let copied = $state('');
  const qr = $derived(qrParts(link?.svg));
  const left = $derived(link ? secondsLeft(link.expires_ms, now) : 0);

  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
  $effect(() => {
    if (link && left === 0) emit(me, 'done', { expired: true });
  });

  async function copy() {
    try {
      await navigator.clipboard.writeText(link.link);
      copied = 'Link copied.';
    } catch {
      copied = 'Copy failed. Select the link and copy it by hand.';
    }
  }
</script>

{#if link && left > 0}
  <div class="secret" role="group" aria-label="Add-device link, shown once">
    <p class="note">Scan this with the other device, or open the link there. It works once and will not be shown again.</p>
    {#if qr}
      <div class="qr">
        <svg viewBox="0 0 {qr.side} {qr.side}" shape-rendering="crispEdges" role="img" aria-label="QR code for the add-device link">
          <path fill="currentColor" d={qr.d} />
        </svg>
      </div>
    {/if}
    <code data-secret>{link.link}</code>
    <p class="note" role="timer" aria-live="off">Expires in <span class="clock">{clock(left)}</span></p>
    <span class="actions">
      <li-button variant="secondary" onclick={copy}>Copy link</li-button>
      <li-button onclick={() => emit(me, 'done', { expired: false })}>Done</li-button>
    </span>
    <p class="note" role="status">{copied}</p>
  </div>
{/if}
