<svelte:options customElement={{ tag: 'li-backups', shadow: 'open', extend: kit(css) }} />

<script>
  // li-backups: owner-only backups. Paste the age identity once (password-type
  // li-input, read on save then wiped; only recipient + last four render), run a backup,
  // and run a restore drill: the drill restores the newest backup into a NEW file and
  // this panel prints that path; the live database is never replaced. Every write needs
  // a fresh passkey (HEARTH-08: the backup folder too): a 403 step_up opens the shell's li-step-up prompt and retries once.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { drill, run, saveKey, setTarget, status, why } from '../src/api.js';
  import css from './backups.css?inline';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, stepUp = askStepUp } = $props();
  let st = $state(null);
  let busy = $state(false);
  let field = $state(null);
  let folder = $state(null);
  let epoch = $state(0);
  let result = $state({ text: '', bad: false });
  let msg = $state(null);

  const load = async () => (st = await status(api));

  async function say(text, bad = false) {
    result = { text, bad };
    await tick();
    msg?.focus();
  }

  async function act(go) {
    busy = true;
    try {
      const text = await go();
      await load();
      await say(text);
    } catch (e) {
      await say(why(e), true);
    }
    busy = false;
  }

  function take() {
    const v = field?.value ?? '';
    if (field) field.value = '';
    epoch += 1;
    return v.trim();
  }

  const onKey = () => act(async () => `Backup key saved, ends in ${(await saveKey(api, take(), stepUp)).last4}.`);
  const onTarget = () =>
    act(async () => {
      const t = await setTarget(api, (folder?.value ?? '').trim() || null, stepUp);
      return t.kind === 'folder' ? `Backups now go to ${t.path}.` : 'Backups now go to the built-in backups store.';
    });
  const onRun = () => act(async () => `Backup done: ${(await run(api, stepUp))?.id ?? ''}.`);
  const onDrill = () =>
    act(async () => {
      const d = await drill(api, stepUp);
      if (!d.ok) throw new Error(`The restore drill failed: ${d.error || 'unknown error'}.`);
      return `Restore drill ok. Restored into a new file: ${d.path}`;
    });

  $effect(() => {
    if (api) load().catch((e) => say(why(e), true));
  });
</script>

<section class="stack" aria-labelledby="bk-h" data-backups>
  <h2 id="bk-h">Backups</h2>
  <p class="note">Backups are sealed to your age key. A restore drill writes a new file and never replaces the live database.</p>
  {#if st}
    <p class="note" data-key>{st.key ? `Backup key set, ends in ${st.key.last4}.` : 'No backup key yet.'}</p>
    <div class="row">
      {#key epoch}
        <li-input bind:this={field} type="password" autocomplete="off" label={st.key ? 'New age identity' : 'Paste your age identity'} hint="Sealed in the vault. Only the last four characters are shown."></li-input>
      {/key}
      <li-button data-act="key" disabled={busy} onclick={onKey}>Save key</li-button>
    </div>
    <div class="row">
      <li-input bind:this={folder} label="Backup folder" value={st.target.path} hint="A USB disk, a second disk or a synced folder (full path). Leave empty for the built-in backups store."></li-input>
      <li-button data-act="target" disabled={busy} onclick={onTarget}>Save folder</li-button>
    </div>
    <div class="row">
      <li-button variant="primary" data-act="run" disabled={busy || !st.key} onclick={onRun}>Run backup</li-button>
      <li-button data-act="drill" disabled={busy || !st.runs.length} onclick={onDrill}>Restore drill</li-button>
    </div>
    <dl class="facts">
      <dt>Live database</dt><dd data-live>{st.live}</dd>
      <dt>Saved to</dt><dd data-target>{st.target.kind === 'folder' ? st.target.path : 'Built-in backups store'}</dd>
      <dt>Backups</dt><dd data-runs>{st.runs.filter((r) => r.status === 'ok').length} ok of {st.runs.length}</dd>
    </dl>
    {#if st.drills.length}
      <ol class="rows" data-drills>
        {#each st.drills as d (d.id)}
          <li class="card item"><span class="chip">{d.status === 'drill_ok' ? 'ok' : 'failed'}</span><span class="code">{d.path || d.error}</span></li>
        {/each}
      </ol>
    {/if}
  {/if}
  <p class={result.bad ? 'err' : 'note'} tabindex="-1" role="status" aria-live="polite" bind:this={msg} data-result>{result.text}</p>
</section>
