<script>
  // One item: focal point (li-focal-point: click or arrows), live crop previews at phone
  // and desktop ratios following it, the editable metadata, and where the item is used.
  // Save posts the whole Meta (media.manage); a generated image of a person is refused by
  // the server, so the switch and consent stay honest rather than hidden. Next to fix opens
  // the next item in the list that still has a to-do (unsaved edits here are dropped).
  // Retire hides it from the library (refused, with the pages named, while a page shows it).
  import { untrack } from 'svelte';
  import { CONSENTS } from '../src/api.js';
  import { CONSENT, RATIOS, TODO, position, todo } from '../src/library.js';

  let { d, src = '', busy = false, onsave, onclose, onnext = null, onretire = null } = $props();
  let m = $state(untrack(() => ({ ...d.item.meta }))); // a copy per opened item ({#key} remounts)
  const v = (e) => e.currentTarget.value ?? '';
  const left = $derived(todo({ ...d.item, meta: m }));
  const at = (node, p) => {
    const set = (q) => node.style.setProperty('object-position', q);
    set(p);
    return { update: set };
  };
</script>

<section class="stack card" aria-labelledby="detail-h" data-detail={d.item.id}>
  <div class="row">
    <h3 id="detail-h">{m.alt || d.item.mime || 'Item'}</h3>
    <li-button class="end" variant="secondary" data-act="close" onclick={onclose}>Close</li-button>
  </div>
  {#each left as t}<span class="chip todo" data-todo={t}>{TODO[t]}</span>{/each}
  {#if d.item.kind === 'image'}
    <li-focal-point src={src} x={m.focal_x} y={m.focal_y} label="Focal point: the part that stays in view when cropped"
      data-field="focal" onfocal={(e) => ((m.focal_x = e.detail.x), (m.focal_y = e.detail.y))}></li-focal-point>
    {#if src}
      <div class="crops" data-crops>
        {#each RATIOS as r}
          <figure class="crop" data-crop={r.key}>
            <img class={`ratio-${r.key}`} {src} alt="" loading="lazy" decoding="async" use:at={position(m.focal_x, m.focal_y)}
              onerror={(e) => (e.currentTarget.hidden = true)} />
            <figcaption class="note">{r.label}</figcaption>
          </figure>
        {/each}
      </div>
    {:else}
      <p class="note" data-crops-later>Crop previews show for files dropped in this session; the focal point still saves.</p>
    {/if}
  {/if}
  <li-input label="Alt text" data-field="alt" value={m.alt} required={d.item.kind === 'image'}
    hint="Describe the image for people who cannot see it." oninput={(e) => (m.alt = v(e))}></li-input>
  <li-input label="Credit" data-field="credit" value={m.credit} hint="Who made it, as it should be printed." oninput={(e) => (m.credit = v(e))}></li-input>
  <li-input label="Licence" data-field="licence" value={m.licence} hint="For example: owned, CC BY 4.0, used with permission." oninput={(e) => (m.licence = v(e))}></li-input>
  <li-input label="Source address (optional)" data-field="source_url" value={m.source_url} oninput={(e) => (m.source_url = v(e))}></li-input>
  <li-select label="Consent" data-field="consent" value={m.consent} onchange={(e) => (m.consent = e.detail.value)}>
    {#each CONSENTS as c}<li-option value={c}>{CONSENT[c]}</li-option>{/each}
  </li-select>
  <li-switch label="Shows a person" data-field="has_person" checked={m.has_person} onchange={(e) => (m.has_person = e.detail.checked)}></li-switch>
  <div class="row">
    <li-button data-act="save" disabled={busy} onclick={() => onsave($state.snapshot(m))}>Save details</li-button>
    {#if onnext}<li-button variant="secondary" data-act="next" disabled={busy} onclick={onnext}>Next to fix</li-button>{/if}
    {#if onretire}<li-button class="end" variant="secondary" data-act="retire" disabled={busy} onclick={onretire}>Retire</li-button>{/if}
  </div>
  <h3>Where it is used</h3>
  {#if d.uses.length}
    <ul class="rows" data-uses>
      {#each d.uses as u}<li class="item"><span class="code">{u.owner}</span><span class="chip" class:on={u.published}>{u.published ? 'published' : 'draft'}</span></li>{/each}
    </ul>
  {:else}
    <p class="note" data-unused>Not used on any page yet.</p>
  {/if}
</section>
