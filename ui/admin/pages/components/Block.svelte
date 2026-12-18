<script>
  // One block's field form, per kind (heading, rich_text, image, list, cta, hero, links,
  // text_fx, quote_card, gallery, marquee = a list of ribbon phrases). Edits go through `set(obj, key, value)` owned by the editor; a kind the
  // editor does not know is kept as is and only named. li-* controls only. Image and gallery
  // pick from the media library through the shared li-media-picker (`api` = shell client).
  import Gallery from './Gallery.svelte';
  import Spans from './Spans.svelte';
  import { RIBBON_LEN, RIBBON_MAX } from '../src/blocks.js';

  let { r, set, bad = false, api = null } = $props();
  let picking = $state(false);
  const picked = (it) => (set(r.f, 'src', it.src), !r.f.alt.trim() && it.alt && set(r.f, 'alt', it.alt));
  const v = (e) => e.currentTarget.value ?? '';
  const id = (k) => `${r.key}-${k}`;
  const LEVELS = [1, 2, 3, 4, 5, 6];
  const QUOTE = [['title', 'Title'], ['rate', 'Rate per hour ($)', 'decimal'], ['min', 'Minimum hours', 'numeric'], ['max', 'Maximum hours (up to 24)', 'numeric'], ['pct', 'Gratuity (%)', 'decimal'], ['note', 'Note (optional)']];
</script>

{#snippet level(f)}
  <li-select label="Level" data-field="level" value={String(f.level)} onchange={(e) => set(f, 'level', Number(e.detail.value))}>
    {#each LEVELS as n}<li-option value={String(n)}>Heading {n}</li-option>{/each}
  </li-select>
{/snippet}

{#snippet link(o, what)}
  <li-input label={`${what} label`} data-field="label" value={o.label} oninput={(e) => set(o, 'label', v(e))}></li-input>
  <li-input label={`${what} link`} data-field="href" value={o.href} hint="A site path like /about, or a full https address." oninput={(e) => set(o, 'href', v(e))}></li-input>
{/snippet}

<div class="fields" data-fields={r.kind}>
  {#if r.kind === 'gallery' && !r.f}
    <Gallery b={r.raw} {api} {bad} onchange={(next) => set(r, 'raw', next)} />
  {:else if !r.f}
    <p class="note" data-kept>Kept as is: this {r.kind} block is edited elsewhere.</p>
  {:else if r.kind === 'heading'}
    {@render level(r.f)}
    <li-input label="Heading text" data-field="text" value={r.f.text} oninput={(e) => set(r.f, 'text', v(e))}></li-input>
  {:else if r.kind === 'rich_text'}
    <Spans f={r.f} {set} name={id('s')} />
  {:else if r.kind === 'image'}
    <li-input label="Image source" data-field="src" value={r.f.src} hint="Choose from the library, or an uploaded file path." oninput={(e) => set(r.f, 'src', v(e))}></li-input>
    <li-button variant="secondary" data-act="image-pick" onclick={() => (picking = true)}>Choose from library</li-button>
    <li-media-picker open={picking} {api} onclose={() => (picking = false)} onpick={(e) => ((picking = false), picked(e.detail.items[0]))}></li-media-picker>
    <li-input label="Alt text" data-field="alt" required value={r.f.alt} error={bad && !r.f.alt.trim() ? 'Alt text is required.' : ''}
      hint="Describe the image for people who cannot see it." oninput={(e) => set(r.f, 'alt', v(e))}></li-input>
  {:else if r.kind === 'list' || r.kind === 'marquee'}
    {#if r.kind === 'list'}
      <li-switch label="Numbered list" data-field="ordered" checked={r.f.ordered} onchange={(e) => set(r.f, 'ordered', e.detail.checked)}></li-switch>
    {/if}
    {#each r.f.items as item, j}
      <div class="row">
        <li-input class="grow" label={`Item ${j + 1}`} data-field="item" value={item}
          hint={r.kind === 'marquee' ? `A short phrase (up to ${RIBBON_LEN} characters); the ribbon scrolls them.` : ''} oninput={(e) => set(r.f.items, j, v(e))}></li-input>
        <li-button variant="secondary" data-act="item-remove" disabled={r.f.items.length < 2} onclick={() => set(r.f, 'items', r.f.items.filter((_, k) => k !== j))}>Remove item</li-button>
      </div>
    {/each}
    <li-button variant="secondary" data-act="item-add" disabled={r.kind === 'marquee' && r.f.items.length >= RIBBON_MAX} onclick={() => set(r.f, 'items', [...r.f.items, ''])}>Add item</li-button>
  {:else if r.kind === 'cta'}
    {@render link(r.f, 'Button')}
  {:else if r.kind === 'hero'}
    <li-input label="Hero title" data-field="title" value={r.f.title} oninput={(e) => set(r.f, 'title', v(e))}></li-input>
    <li-input label="Hero text" data-field="text" value={r.f.text} oninput={(e) => set(r.f, 'text', v(e))}></li-input>
    {@render link(r.f.cta, 'Button (optional)')}
  {:else if r.kind === 'links'}
    <li-input label="List title (optional)" data-field="title" value={r.f.title} oninput={(e) => set(r.f, 'title', v(e))}></li-input>
    {#each r.f.items as it, j}
      <fieldset data-item={j}>
        <legend>Link {j + 1}</legend>
        {@render link(it, 'Link')}
        <li-input label="Note (optional)" data-field="note" value={it.note} oninput={(e) => set(it, 'note', v(e))}></li-input>
        <li-button variant="secondary" data-act="item-remove" disabled={r.f.items.length < 2} onclick={() => set(r.f, 'items', r.f.items.filter((_, k) => k !== j))}>Remove link</li-button>
      </fieldset>
    {/each}
    <li-button variant="secondary" data-act="item-add" disabled={r.kind === 'marquee' && r.f.items.length >= RIBBON_MAX} onclick={() => set(r.f, 'items', [...r.f.items, { label: '', href: '', note: '' }])}>Add link</li-button>
  {:else if r.kind === 'text_fx'}
    {@render level(r.f)}
    <li-input label="Heading text" data-field="text" value={r.f.text} oninput={(e) => set(r.f, 'text', v(e))}></li-input>
    <li-input label="Effect" data-field="effect" value={r.f.effect} hint="A text effect name, or a chain like type+dust." oninput={(e) => set(r.f, 'effect', v(e))}></li-input>
    <li-input label="Seed (optional)" data-field="seed" inputmode="numeric" value={r.f.seed} hint="A whole number; the same seed plays the same way." oninput={(e) => set(r.f, 'seed', v(e))}></li-input>
  {:else if r.kind === 'quote_card'}
    {#each QUOTE as [k, label, mode]}
      <li-input {label} data-field={k} inputmode={mode} value={r.f[k]} oninput={(e) => set(r.f, k, v(e))}></li-input>
    {/each}
  {/if}
</div>
