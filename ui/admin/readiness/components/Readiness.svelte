<svelte:options customElement={{ tag: 'li-admin-readiness', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-readiness: the setup checklist on admin Home. Each row is green or red (the
  // server decides, nothing is ticked here) with the reason and a "Fix it" link to the
  // panel that fixes it; the guarded switches sit beside it, locked until their checks are
  // green. li-* controls only.
  import { kit } from '../../../kit/src/host.js';
  import { load, why } from '../src/api.js';
  import Guard from './Guard.svelte';
  import css from './readiness.css?inline';

  let { api = null } = $props();
  let st = $state(null);
  let error = $state('');
  const green = $derived(st ? st.checks.filter((c) => c.ok).length : 0);
  const reload = () => load(api).then((v) => ((st = v), (error = '')), (e) => (error = why(e)));

  $effect(() => {
    if (api) reload();
  });
</script>

<section class="wrap" aria-labelledby="rd-h" data-readiness>
  <div class="card stack">
    <div class="head">
      <h2 id="rd-h" class="grow">Setup readiness</h2>
      {#if st}<span class="note" data-count>{green} of {st.checks.length} ready</span>{/if}
    </div>
    {#if error}
      <p class="err" data-error>{error}</p>
    {:else if !st}
      <p class="note">Checking setup.</p>
    {:else}
      <ul class="rows scroll" data-checks>
        {#each st.checks as c (c.id)}
          <li class="check" class:ok={c.ok} data-check={c.id} data-ok={c.ok}>
            <span class="mark" aria-hidden="true">{c.ok ? '✓' : '!'}</span>
            <span class="text">
              <span class="name">{c.label}<span class="sr">{c.ok ? ' (ready)' : ' (not ready)'}</span></span>
              {#if !c.ok && c.reason}<span class="note">{c.reason}</span>{/if}
            </span>
            {#if !c.ok && c.fix}<a class="fix" href={c.fix} data-fix>Fix it<span class="sr">: {c.label}</span></a>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {#if st}
    <div class="stack" data-switches>
      {#each st.switches as s (s.key)}
        <Guard {api} {s} checks={st.checks} onchanged={reload} />
      {/each}
    </div>
  {/if}
</section>
