<svelte:options customElement={{ tag: 'li-admin-coin', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-coin: each physical coin or key the site shows. Show/hide on the site, and
  // where its short link goes: a coin with a provider token repoints through the
  // provider; a show-only coin saves the new destination as its setting. Add a coin.
  // Writes ask for a fresh passkey (li-step-up) and retry once. Labels render as text.
  import { kit } from '../../../kit/src/host.js';
  import { overview, repoint, save, why } from '../src/api.js';
  import css from './coin.css?inline';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, stepUp = askStepUp } = $props();
  let mode = $state('loading'); // loading | ready | denied | failed
  let coins = $state([]);
  let dest = $state({}); // slug -> draft destination
  let busy = $state(false);
  let adding = $state(false);
  let draft = $state({ label: '', slug: '', provider: '', key_id: '', key_slug: '', destination: '' });
  let status = $state({ text: '', bad: false });

  const say = (text, bad = false) => (status = { text, bad });
  const NEW = [['label', 'Name'], ['slug', 'Short id (letters, digits, -)'], ['provider', 'Provider address (https://)'], ['key_id', 'Provider key number'], ['key_slug', 'Provider key id'], ['destination', 'Goes to (https://)']];

  $effect(() => {
    if (!api) return;
    overview(api).then(
      (v) => ((coins = v), (dest = Object.fromEntries(v.map((c) => [c.slug, c.destination]))), (mode = 'ready')),
      (e) => (e?.status === 403 || e?.status === 401 ? (mode = 'denied') : ((mode = 'failed'), say(why(e), true))),
    );
  });

  async function run(fn) {
    busy = true;
    try {
      say(await fn());
    } catch (e) {
      say(why(e), true);
    }
    busy = false;
  }
  const put = (c) => (coins = coins.map((x) => (x.slug === c.slug ? c : x)));

  const toggle = (c, shown) => run(async () => (put(await save(api, { ...c, shown }, stepUp)), shown ? `${c.label} is shown on the site.` : `${c.label} is hidden from the site.`));

  const point = (c) =>
    run(async () => {
      const to = (dest[c.slug] ?? '').trim();
      if (!to) throw new Error('Enter where the coin should go.');
      const destination = c.has_token ? await repoint(api, c.slug, to, stepUp) : (await save(api, { ...c, destination: to }, stepUp)).destination;
      put({ ...c, destination });
      dest[c.slug] = destination;
      return `${c.label} now goes to ${destination}.`;
    });

  const add = () =>
    run(async () => {
      const d = Object.fromEntries(Object.entries(draft).map(([k, v]) => [k, String(v).trim()]));
      if (NEW.some(([k]) => !d[k])) throw new Error('Fill in every field first.');
      if (!/^[1-9][0-9]{0,15}$/.test(d.key_id)) throw new Error('The provider key number is a whole number.');
      const c = await save(api, { ...d, key_id: Number(d.key_id), token: null, front: null, back: null, shown: true, has_token: false, link: '' }, stepUp);
      coins = [...coins, c];
      dest[c.slug] = c.destination;
      adding = false;
      draft = { label: '', slug: '', provider: '', key_id: '', key_slug: '', destination: '' };
      return `${c.label} added (show-only).`;
    });
</script>

<section class="stack" aria-labelledby="coin-h">
  <h2 id="coin-h">Coin</h2>
  {#if mode === 'denied'}
    <p class="note" data-mode="denied"><strong>No access.</strong> Only the owner can change coins.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading the coins.</p>
  {:else if mode === 'ready'}
    <p class="note">A coin is a physical coin or key with a short link. Hide one to take it off the site; change where its link goes.</p>
    {#each coins as c (c.slug)}
      <div class="card stack" data-coin={c.slug}>
        <h3 class="label">{c.label}</h3>
        <p class="note"><code>{c.link}</code></p>
        <li-switch data-field="shown" label="Shown on the site" checked={c.shown} disabled={busy} onchange={(e) => toggle(c, e.detail.checked)}></li-switch>
        <li-input label="Goes to" data-field="destination" value={dest[c.slug] ?? ''} oninput={(e) => (dest[c.slug] = e.currentTarget.value ?? '')}></li-input>
        <p class="note">{c.has_token ? 'Repointing asks the coin provider to send the link to the new address.' : 'Show-only: no provider token, so the new address is saved here only.'}</p>
        <div class="row"><li-button data-act="point" disabled={busy} onclick={() => point(c)}>{c.has_token ? 'Repoint' : 'Save address'}</li-button></div>
      </div>
    {:else}
      <p class="note" data-empty>No coins yet.</p>
    {/each}
    {#if adding}
      <div class="card stack" data-new>
        <h3>Add a coin</h3>
        {#each NEW as [k, label] (k)}
          <li-input {label} data-field={k} value={draft[k]} oninput={(e) => (draft[k] = e.currentTarget.value ?? '')}></li-input>
        {/each}
        <div class="row">
          <li-button data-act="add" variant="primary" disabled={busy} onclick={add}>Add coin</li-button>
          <li-button data-act="cancel" variant="secondary" onclick={() => (adding = false)}>Cancel</li-button>
        </div>
      </div>
    {:else}
      <div class="row"><li-button data-act="new" variant="secondary" onclick={() => (adding = true)}>Add a coin</li-button></div>
    {/if}
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
