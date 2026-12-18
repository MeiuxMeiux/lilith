<svelte:options customElement={{ tag: 'li-admin-funnels', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-funnels: every funnel (live or draft), a new one from a starter, and one
  // funnel opened in li-funnel-view. Starter and name are all a new funnel needs.
  import { kit } from '../../../kit/src/host.js';
  import { create, index, request, slugify, why } from '../src/api.js';
  import './View.svelte';
  import css from './funnels.css?inline';

  let { api = null } = $props();
  let mode = $state('loading'); // loading | ready | denied | failed
  let funnels = $state([]);
  let starters = $state([]);
  let open = $state('');
  let adding = $state(false);
  let draft = $state({ starter: '', title: '', slug: '' });
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  const say = (text, bad = false) => (status = { text, bad });
  const NAME = { waitlist: 'Waitlist', download: 'Free download', newsletter: 'Newsletter', launch: 'Launch day' };

  const load = async () => {
    try {
      ({ funnels, starters } = await index(api));
      mode = 'ready';
    } catch (e) {
      mode = e?.status === 403 || e?.status === 401 ? 'denied' : 'failed';
      if (mode === 'failed') say(why(e), true);
    }
  };
  $effect(() => {
    if (api) load();
  });
  const start = () => ((draft = { starter: starters[0] ?? '', title: '', slug: '' }), (adding = true), say(''));
  async function make() {
    busy = true;
    try {
      const body = request(draft);
      await create(api, body);
      adding = false;
      await load();
      open = body.slug;
      say(`${body.title} is ready as a draft. Check the words, then go live.`);
    } catch (e) {
      say(why(e), true);
    }
    busy = false;
  }
</script>

<section class="stack" aria-labelledby="fun-h">
  <h2 id="fun-h">Funnels</h2>
  {#if mode === 'denied'}
    <p class="note" data-mode="denied"><strong>No access.</strong> Your role cannot see funnels.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading the funnels.</p>
  {:else if mode === 'failed'}
    <div class="row"><li-button data-act="retry" variant="secondary" onclick={load}>Try again</li-button></div>
  {:else if open}
    <li-funnel-view {api} slug={open} onback={() => ((open = ''), load())}></li-funnel-view>
  {:else}
    {#if adding}
      <form class="card stack" data-form onsubmit={(e) => (e.preventDefault(), make())}>
        <h3>New funnel</h3>
        <li-select label="Starter" value={draft.starter} data-field="starter" onchange={(e) => (draft.starter = e.detail?.value ?? draft.starter)}>
          {#each starters as s (s)}<li-option value={s}>{NAME[s] ?? s}</li-option>{/each}
        </li-select>
        <li-input label="Name" data-field="title" value={draft.title} oninput={(e) => (draft.title = e.currentTarget.value ?? '')}></li-input>
        <li-input label="Address" data-field="slug" hint={`/p/funnels/${draft.slug || slugify(draft.title) || 'your-name'}`} value={draft.slug} oninput={(e) => (draft.slug = e.currentTarget.value ?? '')}></li-input>
        <div class="row">
          <li-button data-act="create" variant="primary" disabled={busy} onclick={make}>Create draft</li-button>
          <li-button data-act="cancel" variant="secondary" disabled={busy} onclick={() => (adding = false)}>Cancel</li-button>
        </div>
      </form>
    {:else}
      <div class="row"><li-button data-act="new" variant="primary" onclick={start}>New funnel</li-button></div>
    {/if}
    {#each funnels as f (f.slug)}
      <div class="card row" data-funnel={f.slug}>
        <h3 class="label">{f.title}</h3>
        <span class="chip" data-live={f.live}>{f.live ? 'Live' : 'Draft'}</span>
        <code>/p/funnels/{f.slug}</code>
        <li-button data-act="open" variant="secondary" onclick={() => ((open = f.slug), say(''))}>Open</li-button>
      </div>
    {:else}
      <p class="note" data-empty>No funnels yet. Start one from a starter: a waitlist, a free download, a newsletter or a launch.</p>
    {/each}
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
