<svelte:options customElement={{ tag: 'li-admin-roles', shadow: 'open', extend: kit(css + act) }} />

<script>
  // li-admin-roles: the role matrix. Rows are registered permissions, columns are roles.
  // Built-in columns are read-only (a mark per cell) with a Copy button that makes a new
  // custom role from that preset; custom columns get one li-switch per cell, which
  // grants or revokes that perm live. The shell's client `.api` adds CSRF and runs the
  // step-up prompt. Roles are never deleted from here (the server has no such route).
  // The Activity view (BURN A2-06) is the read-only who-did-what log.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { copy, load, setPerm, validName, why } from '../src/api.js';
  import css from './roles.css?inline';
  import act from './activity.css?inline';
  import Activity from './Activity.svelte';

  let { api = null } = $props();
  let perms = $state([]);
  let roles = $state([]);
  let mode = $state('loading'); // loading | ready | denied | failed
  let from = $state(''); // preset being copied
  let name = $state('');
  let busy = $state('');
  let status = $state({ text: '', bad: false });
  let root = $state();
  let view = $state('roles');
  const views = [{ value: 'roles', label: 'Roles' }, { value: 'activity', label: 'Activity' }];

  const fail = (e) => {
    if (e?.status === 403 && mode !== 'ready') mode = 'denied';
    status = { text: why(e), bad: true };
  };

  async function refresh() {
    try {
      ({ perms, roles } = await load(api));
      mode = 'ready';
    } catch (e) {
      if (e?.status !== 403) mode = 'failed';
      fail(e);
    }
  }

  $effect(() => {
    if (api) refresh();
  });

  async function startCopy(role) {
    (from = role), (name = '');
    await tick();
    root?.querySelector('li-input[data-field="name"]')?.focus();
  }

  async function makeCopy() {
    if (!validName(name)) return (status = { text: why({ status: 400 }), bad: true });
    busy = 'copy';
    try {
      await copy(api, from, name);
      status = { text: `Created ${name} from ${from}.`, bad: false };
      from = '';
      await refresh();
    } catch (e) {
      fail(e);
    }
    busy = '';
  }

  async function flip(role, perm, on, sw) {
    busy = `${role}/${perm}`;
    try {
      await setPerm(api, role, perm, on);
      status = { text: `${on ? 'Granted' : 'Revoked'} ${perm} ${on ? 'to' : 'from'} ${role}.`, bad: false };
    } catch (e) {
      sw.checked = !on; // the switch flipped itself: put it back
      fail(e);
    }
    await refresh(); // the server's truth
    busy = '';
  }
</script>

<section class="stack" aria-labelledby="roles-h" bind:this={root}>
  <div class="head">
    <h2 id="roles-h">{view === 'roles' ? 'Roles' : 'Activity'}</h2>
    <li-segmented label="Show" data-field="view" options={views} value={view} onchange={(e) => (view = e.detail?.value ?? 'roles')}></li-segmented>
  </div>
  {#if view === 'activity'}
    <Activity {api} />
  {:else if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot manage roles.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading roles.</p>
  {:else if mode === 'ready'}
    <p class="note">Built-in roles are fixed. Copy one to make a custom role, then switch its permissions.</p>
    {#if from}
      <div class="confirm stack" role="group" aria-label="Copy role" data-copy={from}>
        <li-input label={`New role copied from ${from}`} data-field="name" value={name} oninput={(e) => (name = e.currentTarget.value ?? '')}></li-input>
        <div class="row">
          <li-button data-act="create" variant="primary" disabled={busy === 'copy'} onclick={makeCopy}>Create copy</li-button>
          <li-button data-act="cancel" variant="secondary" onclick={() => (from = '')}>Cancel</li-button>
        </div>
      </div>
    {/if}
    <div class="scroll" role="region" aria-label="Role matrix" tabindex="-1">
      <table>
        <thead>
          <tr>
            <th scope="col">Permission</th>
            {#each roles as r (r.name)}
              <th scope="col" data-role={r.name} data-builtin={r.builtin}>
                <span class="name">{r.name}</span>
                <span class="note">{r.builtin ? 'built-in' : 'custom'}</span>
                <li-button data-act="copy" variant="secondary" onclick={() => startCopy(r.name)}>Copy</li-button>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each perms as p (p)}
            <tr data-perm={p}>
              <th scope="row">{p}</th>
              {#each roles as r (r.name)}
                <td data-cell={`${r.name}/${p}`}>
                  {#if r.builtin}
                    <span class={r.perms.has(p) ? 'yes' : 'no'}>{r.perms.has(p) ? 'Yes' : 'No'}</span>
                  {:else}
                    <li-switch aria-label={`${p} for ${r.name}`} checked={r.perms.has(p)} disabled={busy === `${r.name}/${p}`} onchange={(e) => flip(r.name, p, e.detail.checked, e.currentTarget)}></li-switch>
                  {/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>
