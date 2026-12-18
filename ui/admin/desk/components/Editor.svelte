<script>
  // The story editor: headline, byline, splash and the block body as plain-text rows
  // (paragraphs and headings via li-input; other blocks are kept and shown as labels).
  // Save POSTs only text through /edit with CSRF. Readonly renders the same text as <p>.
  import { edit } from '../src/api.js';
  import { body, row, rows, words } from '../src/blocks.js';

  let { api, run, story, readonly = false, onsaved } = $props();
  let headline = $state('');
  let byline = $state('');
  let splash = $state('');
  let list = $state([]);
  let error = $state('');
  let saved = $state('');
  let busy = $state(false);
  const count = $derived(words(list));

  $effect(() => {
    headline = story.headline;
    byline = story.byline;
    splash = story.splash;
    list = rows(story.body);
  });

  const set = (r, v) => ((r.text = v), (saved = ''));
  const add = (kind) => (list = [...list, row(kind)]);
  const drop = (k) => (list = list.filter((r) => r.key !== k));

  async function save() {
    const h = headline.trim();
    if (!h) return void (error = 'A story needs a headline.');
    busy = true;
    let next = null;
    const fields = { headline: h, byline: byline.trim(), splash: splash.trim(), body: body(list) };
    error = await run(async () => (next = await edit(api, story.id, fields)));
    busy = false;
    if (!error) ((saved = 'Saved.'), onsaved?.(next));
  }
</script>

<div class="card stack" data-part="editor">
  <h3>Story</h3>
  {#if readonly}
    {#if story.byline}<p class="note">By <span data-byline>{story.byline}</span></p>{/if}
    <div class="stack body" data-body>
      {#each list as r (r.key)}
        {#if r.kind === 'h'}<h4 data-row="h">{r.text}</h4>
        {:else if r.kind === 'p'}<p data-row="p">{r.text}</p>
        {:else}<p class="note" data-row="keep">[{r.text}]</p>{/if}
      {/each}
    </div>
  {:else}
    <li-input label="Headline" data-field="headline" value={headline} required oninput={(e) => ((headline = e.currentTarget.value ?? ''), (saved = ''))}></li-input>
    <li-input label="Byline" data-field="byline" value={byline} oninput={(e) => (byline = e.currentTarget.value ?? '')}></li-input>
    <li-input label="Splash image key" data-field="splash" value={splash} hint="A media key from the library." oninput={(e) => (splash = e.currentTarget.value ?? '')}></li-input>
    <div class="stack body" data-body>
      {#each list as r, i (r.key)}
        <div class="row" data-row={r.kind}>
          {#if r.kind === 'keep'}
            <p class="note grow">[{r.text}] kept as is</p>
          {:else}
            <li-input class="grow" label={r.kind === 'h' ? 'Heading' : `Paragraph ${i + 1}`} data-field="row" value={r.text}
              oninput={(e) => set(r, e.currentTarget.value ?? '')}></li-input>
          {/if}
          <li-button data-act="remove" variant="secondary" onclick={() => drop(r.key)}>Remove</li-button>
        </div>
      {/each}
    </div>
    <div class="row">
      <li-button data-act="add-p" variant="secondary" onclick={() => add('p')}>Add paragraph</li-button>
      <li-button data-act="add-h" variant="secondary" onclick={() => add('h')}>Add heading</li-button>
      <li-button data-act="save" variant="primary" disabled={busy} onclick={save}>Save</li-button>
    </div>
    <p class="note" data-words>{count} words</p>
    <p class="note" role="status" data-saved>{saved}</p>
  {/if}
  <p class="err" role="alert" data-editor-error>{error}</p>
</div>
