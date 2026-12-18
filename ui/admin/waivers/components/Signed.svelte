<script>
  // Signed list for one doc: kid names joined from Families (household.view; without it the
  // signer's typed name), searched in the browser by kid name or signer, expiry filter on the
  // server, one row per signature with its stored PDF and Revoke (reason required). Revoked
  // rows stay listed, marked. CSV of the rows on screen; a line says if the evidence chain holds.
  import { pdf, signed, why } from '../src/api.js';
  import { chain, csvHref, match, named, names } from '../src/manage.js';
  import Revoke from './Revoke.svelte';

  let { api, doc } = $props();
  let q = $state('');
  let exp = $state('all');
  let raw = $state(null);
  let map = $state(undefined);
  let intact = $state(undefined);
  let error = $state('');
  let revoking = $state(null);
  let again = $state(0);
  const EXP = [{ value: 'all', label: 'All' }, { value: 'soon', label: 'Expiring in 30 days' }, { value: 'expired', label: 'Expired' }];

  $effect(() => {
    if (!api) return;
    names(api).then((m) => (map = m), () => (map = null));
    chain(api).then((v) => (intact = v));
  });
  $effect(() => {
    const [d, e] = [doc.id, exp];
    void again;
    signed(api, d, '', e).then((v) => { raw = v; error = ''; }, (x) => { error = why(x); raw = []; });
  });
  const rows = $derived(raw && map !== undefined ? match(named(raw, map), q) : null);
  const done = () => { revoking = null; again++; };
</script>

<div class="signed" data-view="signed">
  <div class="bar">
    <li-input label="Kid or signer" data-field="q" placeholder="Name" value={q} onchange={(e) => (q = e.detail?.value ?? '')}></li-input>
    <li-segmented label="Expiry" data-field="expiry" value={exp} options={EXP} onchange={(e) => (exp = e.detail?.value ?? 'all')}></li-segmented>
    {#if rows?.length}<a class="pdf" data-act="csv" href={csvHref(rows)} download={`waivers-${doc.slug || 'signed'}.csv`}>CSV of {rows.length} shown</a>{/if}
  </div>
  {#if intact !== undefined}
    <p class={intact === false ? 'err' : 'muted'} data-chain={intact === null ? 'unknown' : String(intact)}>
      {intact === true ? 'Evidence chain intact: no signature or revocation has been altered.' : intact === false ? 'Evidence chain broken: a stored record was altered. Keep the PDFs and tell the owner.' : 'Evidence chain not checked (needs the waivers permission).'}
    </p>
  {/if}
  {#if map === null}<p class="muted" data-names="off">Kid names need the household view permission; showing the signer's name.</p>{/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if rows && !rows.length && !error}
    <p class="muted" data-empty>No signatures match.</p>
  {:else if rows}
    <ul class="rows scroll" aria-label="Signatures">
      {#each rows as r (r.id)}
        <li data-row={r.id} class:revoked={r.revoked}>
          <span class="k">{r.who}</span>
          <span class="muted">by {r.signer}, v{r.version}, {r.signed}{r.expires ? `, until ${r.expires}` : ''}</span>
          {#if r.revoked}<span class="chip" data-revoked>Revoked</span>{/if}
          <a class="pdf" href={pdf(r.id)} download aria-label={`PDF for ${r.who}, signed ${r.signed}`}>PDF</a>
          {#if !r.revoked}<li-button data-act="revoke" variant="secondary" onclick={() => (revoking = r)}>Revoke<span class="sr">{` waiver of ${r.who}`}</span></li-button>{/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if revoking}<Revoke {api} row={revoking} ondone={done} onclose={() => (revoking = null)} />{/if}
</div>
