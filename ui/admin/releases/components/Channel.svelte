<script>
  // One channel: current pointer, every manifest with its targets (size + sha256), a
  // "point here" action on older manifests, rollback, and the append-only pointer log.
  import { point, rollback, size } from '../src/api.js';

  let { api, ch, busy, run } = $props();
  const cur = $derived(ch.current?.id ?? -1);
  const date = (ms) => (ms ? new Date(ms).toISOString().slice(0, 10) : '');

  const onPoint = (r) => run(async () => `${ch.name} now points at ${(await point(api, ch.name, r.id))?.version ?? r.version}.`);
  const onBack = () => run(async () => `${ch.name} rolled back to ${(await rollback(api, ch.name))?.version ?? 'the previous release'}.`);
</script>

<section class="card stack" aria-label="{ch.name} channel" data-channel={ch.name}>
  <div class="row head">
    <h3>{ch.name}</h3>
    <span class="note" data-current>{ch.current ? `Current: ${ch.current.version}` : 'Nothing published yet.'}</span>
    <li-button data-act="rollback" disabled={busy || ch.history.length < 2} onclick={onBack}>Roll back</li-button>
  </div>
  {#if ch.releases.length}
    <ol class="rows" data-list>
      {#each ch.releases as r (r.id)}
        <li class="item stack" data-release={r.version}>
          <div class="row">
            <span class="name">{r.version}</span>
            {#if r.id === cur}<span class="chip" data-chip="current">current</span>{/if}
            <span class="note">{date(r.at)}</span>
            {#if r.id !== cur}
              <li-button data-act="point" data-id={r.id} disabled={busy} onclick={() => onPoint(r)}>Point here</li-button>
            {/if}
          </div>
          {#if r.notes}<p class="note">{r.notes}</p>{/if}
          <ul class="rows targets">
            {#each r.artifacts as a (a.os + a.arch)}
              <li class="target" data-target="{a.os}-{a.arch}">
                <span class="chip">{a.os} {a.arch}</span>
                <span class="code">{a.file}</span>
                <span class="note" data-size>{size(a.size)}</span>
                <span class="code sha" data-sha>{a.sha256}</span>
              </li>
            {/each}
          </ul>
        </li>
      {/each}
    </ol>
  {/if}
  {#if ch.history.length}
    <h4>Pointer log</h4>
    <ol class="rows" data-history>
      {#each ch.history as h, i (i)}
        <li class="row"><span class="name">{h.version}</span><span class="chip">{h.why}</span><span class="note">{h.by}</span></li>
      {/each}
    </ol>
  {/if}
</section>
