<script>
  // Rich text as spans: each span is its text, a toggle per mark (bold, italic, underline,
  // strike, code) and an optional link. Stored as the block model's spans + marks; no
  // editable-HTML, no HTML round trip.
  import { MARKS, blankSpan } from '../src/blocks.js';

  let { f, set, name } = $props();
  const v = (e) => e.currentTarget.value ?? '';
  const WORD = { bold: 'Bold', italic: 'Italic', underline: 'Underline', strike: 'Strike', code: 'Code' };
</script>

<div class="stack" data-spans={name}>
  {#each f.spans as s, j}
    <fieldset data-span={j}>
      <legend>Text run {j + 1}</legend>
      <li-input label="Text" data-field="span-text" value={s.text} oninput={(e) => set(s, 'text', v(e))}></li-input>
      <div class="row">
        {#each MARKS as m}
          <li-check label={WORD[m]} data-mark={m} checked={s[m]} onchange={(e) => set(s, m, e.detail.checked)}></li-check>
        {/each}
      </div>
      <li-input label="Link (optional)" data-field="span-href" value={s.href} oninput={(e) => set(s, 'href', v(e))}></li-input>
      <li-button variant="secondary" data-act="span-remove" disabled={f.spans.length < 2} onclick={() => set(f, 'spans', f.spans.filter((_, k) => k !== j))}>Remove run</li-button>
    </fieldset>
  {/each}
  <li-button variant="secondary" data-act="span-add" onclick={() => set(f, 'spans', [...f.spans, blankSpan()])}>Add text run</li-button>
</div>
