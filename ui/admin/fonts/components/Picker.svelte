<svelte:options customElement={{ tag: 'li-font-picker', shadow: 'open', props: { skinId: { type: 'String', attribute: 'skin-id' } }, extend: kit(css) }} />

<script module>
  import { ROLES, families, stack } from '../src/draft.js';

  /** Preview rules: one font-family per role, catalog faces only (no url(), no fetch). */
  export function previewText(fonts) {
    return ROLES.filter((r) => families('any').includes(fonts?.[r]))
      .map((r) => `.pv-${r}{font-family:${stack(fonts[r])}}`)
      .join('');
  }
</script>

<script>
  // li-font-picker: three role selects (display, body, mono) over the vendored fonts.toml
  // faces. A pick saves a new draft revision through the injected SkinStore (`store`) that
  // changes only that role's --li-font-* token. The preview wears the picked faces through
  // a constructable sheet: kit fonts.css already serves them same-origin, so nothing fetches.
  import { emit, kit } from '../../../kit/src/host.js';
  import { fontsOf, pickFont } from '../src/draft.js';
  import css from './fonts.css?inline';

  let { store = null, skinId = '' } = $props();
  const me = $host();
  const LABEL = { display: 'Display font', body: 'Body font', mono: 'Mono font' };
  const LIST = {
    display: families('display').concat(families('body')),
    body: families('body').concat(families('display')),
    mono: families('mono'),
  };
  let fonts = $state({});
  let status = $state({ text: '', bad: false });
  let own = null;
  try {
    own = new CSSStyleSheet();
  } catch {
    own = null;
  }

  $effect(() => {
    if (!store || !skinId) return;
    store.load(skinId).then((b) => (fonts = b ? fontsOf(b) : {}), () => (fonts = {}));
  });

  $effect(() => {
    const root = me.shadowRoot;
    if (!own || !root) return;
    own.replaceSync(previewText(fonts));
    if (!root.adoptedStyleSheets.includes(own)) root.adoptedStyleSheets = [...root.adoptedStyleSheets, own];
  });

  async function pick(role, family) {
    if (fonts[role] === family) return;
    const before = fonts;
    fonts = { ...fonts, [role]: family };
    try {
      if (!store) throw new Error('No skin store is connected, so the pick was not saved.');
      const r = await pickFont(store, skinId, role, family);
      status = { text: `${LABEL[role]} set to ${family} (draft revision ${r.rev}).`, bad: false };
      emit(me, 'font', { role, family, rev: r.rev });
    } catch (e) {
      fonts = before;
      status = { text: e.message, bad: true };
    }
  }
</script>

<section class="stack" aria-labelledby="h">
  <h3 id="h">Type roles</h3>
  {#if !skinId}
    <p class="note" role="status">Choose a skin draft to edit its fonts.</p>
  {:else}
    <div class="stack" role="group" aria-labelledby="h">
      {#each ROLES as role (role)}
        <li-select data-role={role} label={LABEL[role]} value={fonts[role] ?? ''} onchange={(e) => pick(role, e.detail.value)}>
          {#each LIST[role] as f (f)}<li-option value={f}>{f}</li-option>{/each}
        </li-select>
      {/each}
    </div>
    <div class="preview" aria-label="Font preview" role="region">
      <p class="pv-display big">Nocturne after dark</p>
      <p class="pv-body">Body text reads at a calm size, with fallbacks if a face is missing.</p>
      <p class="pv-mono small">let mode = "night"; // mono</p>
    </div>
  {/if}
  <p class={status.bad ? 'warn' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
