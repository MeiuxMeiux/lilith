<script>
  // Beta codes: mint (label -> the code, shown once here and never stored), list by label and
  // fingerprint, revoke. Only the fingerprint is ever listed.
  import { mint, revoke } from '../src/api.js';

  let { api, busy, run, codes } = $props();
  let label = $state('');
  let minted = $state('');

  async function onMint() {
    let code = '';
    const ok = await run(async () => {
      const d = await mint(api, label.trim());
      code = typeof d?.code === 'string' ? d.code : '';
      return `Code minted (${d?.fingerprint ?? ''}). Copy it now: it is not shown again.`;
    });
    minted = ok ? code : '';
    if (ok) label = '';
  }

  function onRevoke(c) {
    minted = '';
    return run(async () => {
      await revoke(api, c.fp);
      return `Revoked ${c.label} (${c.fp}).`;
    });
  }
</script>

<section class="card stack" aria-labelledby="rl-codes" data-codes>
  <h3 id="rl-codes">Beta codes</h3>
  <div class="row">
    <li-input label="Label" data-field="label" hint="Who the code is for" value={label} oninput={(e) => (label = e.currentTarget.value ?? '')}></li-input>
    <li-button data-act="mint" disabled={busy} onclick={onMint}>Mint code</li-button>
  </div>
  {#if minted}
    <p class="card code" data-minted>{minted}</p>
  {/if}
  {#if codes.length}
    <ul class="rows" data-code-list>
      {#each codes as c (c.fp)}
        <li class="item" data-code={c.fp}>
          <span class="name">{c.label}</span>
          <span class="code">{c.fp}</span>
          {#if c.revoked}
            <span class="chip">revoked</span>
          {:else}
            <li-button data-act="revoke" disabled={busy} onclick={() => onRevoke(c)}>Revoke</li-button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>
