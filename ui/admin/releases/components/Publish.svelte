<script>
  // Publish form: channel, version (vX.Y.Z), notes, and one target row per (os, arch) naming
  // a file already in the server's releases inbox. The server hashes and copies it in.
  import { OSES, publish } from '../src/api.js';

  let { api, busy, run, channels } = $props();
  let channel = $state('');
  let version = $state('');
  let notes = $state('');
  let targets = $state([{ os: 'linux', arch: 'x86_64', path: '' }]);
  const pick = $derived(channel || channels[0] || '');
  const val = (e) => e.currentTarget.value ?? '';

  const add = () => (targets = [...targets, { os: 'linux', arch: '', path: '' }]);
  const drop = (i) => (targets = targets.filter((_, j) => j !== i));

  async function submit() {
    const body = { channel: pick, version: version.trim(), notes: notes.trim(), targets: targets.map((t) => ({ os: t.os, arch: t.arch.trim(), path: t.path.trim() })) };
    const ok = await run(async () => `Published ${(await publish(api, body))?.version ?? body.version} on ${body.channel}.`);
    if (ok) ((version = ''), (notes = ''), (targets = [{ os: 'linux', arch: 'x86_64', path: '' }]));
  }
</script>

<section class="card stack" aria-labelledby="rl-pub" data-publish>
  <h3 id="rl-pub">Publish a release</h3>
  <p class="note">Put the files in the releases inbox on the server first; paths are relative to it.</p>
  <div class="row">
    <li-select label="Channel" data-field="channel" value={pick} onchange={(e) => (channel = e.detail?.value || '')}>
      {#each channels as c (c)}<li-option value={c}>{c}</li-option>{/each}
    </li-select>
    <li-input label="Version" data-field="version" hint="Like v1.2.3" value={version} oninput={(e) => (version = val(e))}></li-input>
  </div>
  <li-input label="Notes" data-field="notes" value={notes} oninput={(e) => (notes = val(e))}></li-input>
  {#each targets as t, i (i)}
    <div class="row" data-target-row={i}>
      <li-select label="System" value={t.os} onchange={(e) => (t.os = e.detail?.value || 'linux')}>
        {#each OSES as o (o)}<li-option value={o}>{o}</li-option>{/each}
      </li-select>
      <li-input label="Architecture" data-field="arch" value={t.arch} oninput={(e) => (t.arch = val(e))}></li-input>
      <li-input label="Inbox path" data-field="path" value={t.path} oninput={(e) => (t.path = val(e))}></li-input>
      {#if targets.length > 1}<li-button data-act="drop" disabled={busy} onclick={() => drop(i)}>Remove</li-button>{/if}
    </div>
  {/each}
  <div class="row">
    <li-button data-act="add" disabled={busy || targets.length >= 16} onclick={add}>Add target</li-button>
    <li-button variant="primary" data-act="publish" disabled={busy} onclick={submit}>Publish</li-button>
  </div>
</section>
