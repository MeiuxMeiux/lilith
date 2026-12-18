<script>
  // Roster: one card per member (tier chip, phone, cert chips), add a cert per member, add
  // a member at the end. Search, tier and certificate filters with a CSV of what is shown;
  // Renew opens the form with the kind filled in (the new last day is always typed by staff).
  // Edit and Archive/Restore per member live in MemberEdit.
  // li-* controls only (li-date for expiry, never a native date input).
  import { tick } from 'svelte';
  import { addCert, addMember, why } from '../src/api.js';
  import { certState, chipText } from '../src/certs.js';
  import { csvHref, find, missing, options, pickCerts } from '../src/filters.js';
  import MemberEdit from './MemberEdit.svelte';

  let { api, st, now, onchanged } = $props();
  let fresh = $state({ name: '', tier: 'adult', phone: '' });
  let open = $state(''); // member id with the add-cert form open
  let cert = $state({ kind: '', expires: '' });
  let busy = $state(false);
  let result = $state({ text: '', bad: false });
  let msg = $state(null);
  let q = $state('');
  let tier = $state('');
  let picks = $state([]);
  const found = $derived(find(st, q, tier));
  const shown = $derived(pickCerts(found, st, now, picks));
  const label = (k) => st.kinds.find((x) => x.value === k)?.label ?? k;
  const tiers = $derived([
    { value: 'adult', label: st.tiers.adult },
    { value: 'junior', label: st.tiers.junior },
  ]);
  const form = (m, kind = '') => ((open = m.id), (cert = { kind, expires: '' }));

  async function run(fn, done) {
    busy = true;
    try {
      await fn();
      result = { text: done, bad: false };
      onchanged();
    } catch (e) {
      result = { text: why(e), bad: true };
    }
    busy = false;
    await tick();
    msg?.focus();
  }
  const saveMember = () => run(async () => (await addMember(api, fresh), (fresh = { name: '', tier: 'adult', phone: '' })), `Added ${fresh.name.trim()}.`);
  const saveCert = (m) => run(async () => (await addCert(api, m.id, cert), (open = ''), (cert = { kind: '', expires: '' })), `Certificate added for ${m.name}.`);
</script>

{#if st.members.length}
  <div class="row" data-find>
    <li-input label="Search" data-field="q" placeholder="Name or phone" value={q} onchange={(e) => (q = e.detail?.value ?? '')}></li-input>
    <li-segmented label="Show tier" data-field="show-tier" options={[{ value: '', label: 'All' }, ...tiers]} value={tier} onchange={(e) => (tier = e.detail?.value ?? '')}></li-segmented>
  </div>
  <li-chip-picker label="Certificates" data-field="certs" options={options(found, st, now)} value={picks} onchange={(e) => (picks = e.detail?.value ?? [])}></li-chip-picker>
  {#if shown.length}<a class="link" data-act="csv" href={csvHref(shown, st, now)} download="crew-certificates.csv">CSV of {shown.length} shown (names and expiry dates)</a>{/if}
{/if}
<ul class="rows" data-roster>
  {#each shown as m (m.id)}
    <li class="card stack" data-member={m.id}>
      <div class="head">
        <h3 class="grow">{m.name}</h3>
        <span class="chip tier" data-tier={m.tier}>{st.tiers[m.tier]}</span>
        {#if m.archived}<span class="chip none" data-archived>Archived</span>{/if}
      </div>
      {#if m.phone}<p class="note">{m.phone}</p>{/if}
      <div class="row" data-certs>
        {#each m.certs as c (c.id)}
          {@const state = certState(c.expires, now)}
          <span class="chip {state}" data-cert={c.kind} data-state={state}>{chipText(label(c.kind), c.expires, now)}</span>
          {#if state !== 'ok'}<li-button variant="secondary" data-act="renew" data-kind={c.kind} onclick={() => form(m, c.kind)}>Renew<span class="sr">{` ${label(c.kind)} for ${m.name}`}</span></li-button>{/if}
        {:else}
          <span class="note" data-nocerts>No certificates on file.</span>
        {/each}
      </div>
      {#if m.certs.length && missing(m, st.kinds).length}<p class="note" data-missing>Not on file: {missing(m, st.kinds).map((k) => k.label).join(', ')}</p>{/if}
      <MemberEdit {api} {st} {m} {onchanged} />
      {#if open === m.id}
        <div class="row" data-certform>
          <li-select label="Certificate" data-field="kind" value={cert.kind} placeholder="Pick one" onchange={(e) => (cert.kind = e.detail?.value ?? '')}>
            {#each st.kinds as k (k.value)}<li-option value={k.value}>{k.label}</li-option>{/each}
          </li-select>
          <li-date label="Expires" data-field="expires" value={cert.expires} min={now} onchange={(e) => (cert.expires = e.detail?.value ?? '')}></li-date>
          <li-button data-act="save-cert" disabled={busy} onclick={() => saveCert(m)}>Save</li-button>
          <li-button variant="ghost" data-act="cancel-cert" onclick={() => (open = '')}>Cancel</li-button>
        </div>
      {:else}
        <li-button variant="ghost" data-act="add-cert" onclick={() => form(m)}>Add certificate<span class="sr">{` for ${m.name}`}</span></li-button>
      {/if}
    </li>
  {:else}
    <li class="note" data-empty>{st.members.length ? 'No member matches.' : 'No crew yet. Add the first member below.'}</li>
  {/each}
</ul>
<div class="card stack" data-add>
  <h3>Add a member</h3>
  <div class="row">
    <li-input label="Name" data-field="name" value={fresh.name} onchange={(e) => (fresh.name = e.detail?.value ?? '')}></li-input>
    <li-input label="Phone" data-field="phone" value={fresh.phone} onchange={(e) => (fresh.phone = e.detail?.value ?? '')}></li-input>
  </div>
  <li-segmented label="Tier" data-field="tier" options={tiers} value={fresh.tier} onchange={(e) => (fresh.tier = e.detail?.value ?? 'adult')}></li-segmented>
  <li-button data-act="add-member" disabled={busy} onclick={saveMember}>Add member</li-button>
</div>
<p class={result.bad ? 'err' : 'note'} role="status" tabindex="-1" bind:this={msg} data-result>{result.text}</p>
