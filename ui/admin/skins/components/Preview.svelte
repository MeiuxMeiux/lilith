<svelte:options customElement={{ tag: 'li-skin-preview', shadow: 'open', props: { variant: { type: 'String', reflect: true } }, extend: kit(css) }} />

<script module>
  import { tokenMaps } from '../src/tokens.js';

  /** The edited skin's tokens as one rule on .preview. Values come from the generator only
   *  (validated #rrggbb, catalog font names, numbers); anything else is dropped. */
  export function sheetText(skin, variant) {
    const t = tokenMaps(skin);
    const map = variant === 'light' ? { ...t.dark, ...t.light } : t.dark;
    const safe = Object.entries(map).filter(([k, v]) => /^[a-z0-9-]+$/.test(k) && !/[;{}<>\\]|url\(/i.test(v));
    return `.preview{${safe.map(([k, v]) => `--li-${k}:${v}`).join(';')}}`;
  }
</script>

<script>
  // li-skin-preview: a live sample page of kit components wearing the edited skin. The
  // skin's tokens enter through a per-instance constructable sheet (never a style attribute), so the
  // preview stays inside a strict CSP. An animated background wraps the page in li-motion.
  import { kit } from '../../../kit/src/host.js';
  import css from './preview.css?inline';

  let { skin = null, variant = 'dark' } = $props();
  const me = $host();
  let own = null;
  try {
    own = new CSSStyleSheet();
  } catch {
    own = null;
  }

  $effect(() => {
    const root = me.shadowRoot;
    if (!own || !root || !skin) return;
    own.replaceSync(sheetText(skin, variant));
    if (!root.adoptedStyleSheets.includes(own)) root.adoptedStyleSheets = [...root.adoptedStyleSheets, own];
  });
  const animated = $derived(skin?.bg.kind === 'animated');
</script>

{#snippet page()}
  <h2>{skin?.manifest.name ?? ''}</h2>
  <p>Nocturne turns quiet evenings into a ritual. <span class="link">Read the story</span>.</p>
  <p class="muted">Muted copy for captions and hints, with <code>mono</code> for details.</p>
  <div class="card">
    <li-input label="Email" placeholder="you@nocturne.example"></li-input>
    <div class="row">
      <li-button>Join the list</li-button>
      <li-button variant="secondary">Later</li-button>
    </div>
    <div class="row">
      <li-switch label="Evening digest" checked></li-switch>
      <li-check label="Remember me"></li-check>
    </div>
    <div class="row">
      <span class="chip accent">accent</span><span class="chip ok">ok</span>
      <span class="chip danger">danger</span><span class="chip muted">muted</span>
    </div>
  </div>
  {#if skin?.bg.kind === 'image'}<p class="muted">Background image: assets/background.{skin.asset?.ext} (re-encoded on upload).</p>{/if}
{/snippet}

<section class="preview" part="preview" data-theme={variant} data-li-motion={skin?.manifest.motion} aria-label="Skin preview">
  {#if animated}
    <li-motion preset={skin.bg.preset}>{@render page()}</li-motion>
  {:else}
    {@render page()}
  {/if}
</section>
