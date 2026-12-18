<svelte:options customElement={{ tag: 'li-skin-diy', shadow: 'open', extend: kit(css) }} />

<script>
  // li-skin-diy: the DIY default skin. 2..4 li-color-wheel seeds -> the server's derive()
  // (both modes at AA) previewed as two sample cards + every token + the nudge list ->
  // "Set as default" saves a new settings revision. The mode default and the visitor
  // choice switch save on change. The shell hands it `.api` (CSRF-carrying client).
  import { kit } from '../../../kit/src/host.js';
  import { MAX_SEEDS, MIN_SEEDS, derivePreview, loadSettings, previewOf, previewSheet, saveSettings, settingsBody, startSeeds, why } from '../src/diy.js';
  import css from './diy.css?inline';

  let { api = null } = $props();
  const me = $host();
  let cur = $state(null);
  let seeds = $state([]);
  let preview = $state(null);
  let opened = $state(false);
  let status = $state({ text: '', bad: false });
  let seq = 0;
  let own = null;
  try {
    own = new CSSStyleSheet();
  } catch {
    own = null;
  }

  const say = (text, bad = false) => (status = { text, bad });
  const isDiy = $derived(!!cur?.default?.seeds);

  // Nothing is fetched until the admin opens the panel (the Appearance page stays quiet).
  $effect(() => {
    if (!api || !opened) return;
    say('Loading skin settings.');
    loadSettings(api).then(
      (d) => ((cur = d.settings), (seeds = startSeeds(d.settings)), say(''), refresh()),
      (e) => say(why(e), true),
    );
  });

  $effect(() => {
    const root = me.shadowRoot;
    if (!own || !root) return;
    own.replaceSync(previewSheet(preview));
    if (!root.adoptedStyleSheets.includes(own)) root.adoptedStyleSheets = [...root.adoptedStyleSheets, own];
  });

  async function refresh() {
    const n = ++seq;
    try {
      const p = previewOf(await derivePreview(api, seeds));
      if (n === seq) preview = p;
    } catch (e) {
      if (n === seq) say(why(e), true);
    }
  }

  const setSeed = (i, v) => ((seeds = seeds.map((s, j) => (j === i ? v : s))), refresh());
  const addSeed = () => ((seeds = [...seeds, seeds[seeds.length - 1]]), refresh());
  const dropSeed = (i) => ((seeds = seeds.filter((_, j) => j !== i)), refresh());

  async function save(change, done) {
    try {
      const r = await saveSettings(api, settingsBody($state.snapshot(cur), change));
      cur = r.settings;
      say(`${done} (revision ${r.rev}).`);
    } catch (e) {
      say(why(e), true);
    }
  }
  const setDefault = () => save({ seeds }, 'These colours are now the site default');
  // A kit control re-announces its value when `cur` changes; only a real change saves.
  const setMode = (e) => e.detail.value !== cur.mode_default && save({ mode: e.detail.value }, `Visitors now start in ${e.detail.value} mode`);
  const setChoice = (e) => (e.detail.checked ? 'on' : 'off') !== cur.user_choice && save({ choice: e.detail.checked }, e.detail.checked ? 'Visitors can pick a skin' : 'Every visitor wears the default');
  const tokens = (mode) => Object.entries(preview?.[mode]?.tokens ?? {});
</script>

<section class="stack" aria-labelledby="h" aria-busy={opened && !cur && !status.bad}>
  <h2 id="h">Your own colours</h2>
  <p class="lede">Pick 2 to 4 colours. Lilith builds a dark and a light theme from them that are easy to read (WCAG AA), and lists every colour it had to adjust.</p>
  {#if !opened}<div class="bar"><li-button variant="secondary" onclick={() => (opened = true)}>Use my own colours</li-button></div>{/if}
  <p class="status" role="status" data-bad={status.bad || undefined}>{status.text}</p>
  {#if cur}
    <p class="note" data-current>Site default now: {isDiy ? 'your own colours' : `the ${cur.default.pack} skin`}.</p>
    <ul class="seeds" aria-label="Seed colours">
      {#each seeds as s, i (i)}
        <li class="seed">
          <li-color-wheel label={`Seed ${i + 1}`} value={s} onchange={(e) => setSeed(i, e.detail.value)}></li-color-wheel>
          {#if seeds.length > MIN_SEEDS}<li-button variant="secondary" onclick={() => dropSeed(i)}>Remove seed {i + 1}</li-button>{/if}
        </li>
      {/each}
    </ul>
    <div class="bar">
      {#if seeds.length < MAX_SEEDS}<li-button variant="secondary" onclick={addSeed}>Add a seed</li-button>{/if}
      <li-button onclick={setDefault} disabled={!preview}>Set as default</li-button>
    </div>
    {#if preview}
      <div class="samples">
        {#each ['dark', 'light'] as mode (mode)}
          <article class={`sample ${mode}`} data-mode={mode} aria-label={`${mode} preview`}>
            <h3>{mode === 'dark' ? 'Dark' : 'Light'}</h3>
            <p>Body text on the page. <span class="muted">Muted text.</span> <span class="link">A link.</span></p>
            <div class="card"><p>Text on a card.</p><span class="chip">Accent</span></div>
            <ul class="tokens" aria-label={`${mode} tokens`}>
              {#each tokens(mode) as [k, v] (k)}
                <li><span class="sw" data-t={k} aria-hidden="true"></span><code>{k}</code><code class="val">{v}</code></li>
              {/each}
            </ul>
            <h4>Adjusted for contrast</h4>
            {#if preview[mode].nudges.length}
              <ul class="nudges" data-nudges={mode}>
                {#each preview[mode].nudges as n, j (j)}<li>{n}</li>{/each}
              </ul>
            {:else}
              <p class="note" data-nudges={mode}>Nothing: every pair met AA as picked.</p>
            {/if}
          </article>
        {/each}
      </div>
    {/if}
    <li-radio-group label="Mode new visitors start in" value={cur.mode_default} onchange={setMode}>
      <li-radio value="auto" label="Follow their device"></li-radio>
      <li-radio value="dark" label="Dark"></li-radio>
      <li-radio value="light" label="Light"></li-radio>
    </li-radio-group>
    <li-switch label="Let visitors pick their own skin and mode" checked={cur.user_choice === 'on'} onchange={setChoice}></li-switch>
  {/if}
</section>
