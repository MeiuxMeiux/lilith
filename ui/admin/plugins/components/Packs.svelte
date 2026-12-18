<svelte:options customElement={{ tag: 'li-admin-packs', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-packs: installed data-only packs (skins, sections, mail, funnel, motion) and
  // upload. Upload is an install, so the shell's step-up prompt may appear and the client
  // retries once. A refusal shows the server's typed reason in plain words, its detail
  // verbatim, and the signer fingerprint; an install shows who signed it.
  import { emit, kit } from '../../../kit/src/host.js';
  import { packs, uninstall, upload } from '../src/api.js';
  import { rejection, signerText, trustBanner } from '../src/packs.js';
  import css from './plugins.css?inline';

  let { api = null } = $props();
  const me = $host();
  let rows = $state([]);
  let refused = $state(null);
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  const say = (text, bad = false) => (status = { text, bad });
  const active = $derived(rows.filter((r) => (r.state ?? 'active') === 'active'));
  const banner = $derived(trustBanner(active));

  async function refresh() {
    if (!api) return;
    try {
      rows = await packs(api);
    } catch (e) {
      say(e.message, true);
    }
  }
  $effect(() => {
    refresh();
  });

  async function onfiles(e) {
    const file = e.detail?.files?.[0];
    refused = null;
    if (!file) return say('That file was not accepted: a pack is one .zip up to 8 MB.', true);
    busy = true;
    say(`Checking ${file.name}.`);
    try {
      const r = await upload(api, file);
      if (r.rejected) {
        refused = rejection(r.rejected);
        say(`${file.name} was not installed.`, true);
      } else if (r.installed) {
        const i = r.installed;
        say(`Installed ${i.name ?? i.id} ${i.version ?? ''}. ${signerText(i.signer, i.trusted)}`);
        emit(me, 'pack-installed', { pack: i });
        await refresh();
      } else say('The server gave no result for that upload.', true);
    } catch (err) {
      say(err.message, true);
    } finally {
      busy = false;
    }
  }

  async function remove(row) {
    try {
      const r = await uninstall(api, row.id);
      say(r.restored ? `Removed ${row.name}; the previous version ${r.restored.version} is active again.` : `Removed ${row.name}.`);
      await refresh();
    } catch (err) {
      say(err.message, true);
    }
  }
</script>

<section class="stack" aria-labelledby="ph">
  <h2 id="ph">Packs</h2>
  <p class="note">Packs add skins, section presets, mail and funnel templates and motion presets. They hold data only, never code.</p>
  <p class="note" data-trust-policy>Unsigned packs are accepted until trusted signing keys are entered; upload only packs from a source you trust.</p>
  {#if banner}<p class="warn" role="note" data-unsigned>{banner}</p>{/if}
  {#if active.length}
    <ul class="list packs" aria-label="Installed packs">
      {#each active as r (r.id)}
        <li class="card stack" data-pack={r.id}>
          <div class="head">
            <strong>{r.name}</strong>
            <span class="meta">{r.id} v{r.version} · {r.kind}</span>
            <li-button data-act="uninstall" variant="secondary" onclick={() => remove(r)}>Remove {r.name}</li-button>
          </div>
          <p class="note">{signerText(r.signer, r.trusted)}</p>
          {#if r.signer}<p class="fp" data-signer>Signer: <code>{r.signer}</code></p>{/if}
        </li>
      {/each}
    </ul>
  {:else}
    <p class="note">No packs installed.</p>
  {/if}
  <li-file-drop accept=".zip,application/zip" max-size="8388608" disabled={busy} label="Upload a pack: drop a .zip or press Enter to browse" onfiles={onfiles}></li-file-drop>
  {#if refused}
    <div class="refused stack" role="alert" data-reason={refused.reason}>
      <p><strong>Refused:</strong> {refused.text}</p>
      {#if refused.detail}<p class="fp" data-detail>Detail: <code>{refused.detail}</code></p>{/if}
      <p class="fp" data-signer>{#if refused.signer}Signer: <code>{refused.signer}</code>{:else}Unsigned pack.{/if}</p>
    </div>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
