<script>
  // One story: headline/status/assignee, the review lock (pending only), the editor, the
  // flow moves the caller may make from this status (from FLOW + live perms, never a role
  // name), the publish checklist and draft links. A refused move shows its reason inline:
  // 403 a notice, 409 the lock holder or a stale status, 422 the blocking checks.
  import { allowed } from '../../shell/src/registry.js';
  import { act, checklist, moves, one, REVIEW, VERB } from '../src/api.js';
  import Checklist from './Checklist.svelte';
  import Editor from './Editor.svelte';
  import Links from './Links.svelte';
  import Lock from './Lock.svelte';

  let { api, run, who, id, onback } = $props();
  let s = $state(null);
  let checks = $state(null);
  let note = $state('');
  let error = $state('');
  let busy = $state(false);
  const may = (p) => who.perms === null || allowed(p, who.perms);
  const reviewer = $derived(may(REVIEW));
  const open = $derived(s && !['published', 'rejected'].includes(s.state));
  const theirs = $derived(Boolean(s?.lock && s.lock.holder !== who.me));
  const blocked = $derived((checks ?? []).filter((c) => c.blocking && !c.ok));
  const list = $derived(s ? moves(s.state, who.perms) : []);

  async function load() {
    error = await run(async () => (s = await one(api, id)));
    if (s) await recheck();
  }

  async function recheck() {
    checks = null;
    if (!reviewer || !['draft', 'pending'].includes(s.state)) return;
    const err = await run(async () => (checks = await checklist(api, id)));
    if (err) checks = null;
  }

  $effect(() => {
    if (api && id) load();
  });

  async function move(action) {
    if (busy || (action === 'publish' && blocked.length > 0)) return;
    busy = true;
    error = await run(async () => (s = await act(api, id, action, note.trim())));
    busy = false;
    if (error) return action === 'publish' ? recheck() : undefined;
    note = '';
    onback?.(`${VERB[action]}: "${s.headline}" is now ${s.state}.`);
  }

  async function changed(next) {
    s = next;
    await recheck();
  }
</script>

<div class="stack" data-part="story">
  <div class="row"><li-button data-act="back" variant="secondary" onclick={() => onback?.('')}>Back to stories</li-button></div>
  {#if s}
    <div class="card stack">
      <h3 class="headline" data-headline>{s.headline || '(no headline)'}</h3>
      <p class="meta">
        <span class="tag" data-status={s.state}>{s.state}</span>
        <span class="tag">{s.kind}</span>
        {#if s.origin === 'machine'}<span class="tag">machine draft</span>{/if}
      </p>
      <p class="note">Assignee <span class="mono" data-assignee>{s.author}</span></p>
    </div>
    {#if s.state === 'pending' && reviewer}
      <Lock {api} {run} {who} {id} lock={s.lock} onlock={(l) => (s = { ...s, lock: l })} />
    {/if}
    <Editor {api} {run} story={s} readonly={!open || theirs || !may('desk.write')} onsaved={changed} />
    {#if checks}
      <Checklist {checks} />
    {/if}
    {#if list.length}
      <div class="card stack" data-part="moves">
        <h3>Move</h3>
        <li-input label="Note (optional)" data-field="note" value={note} hint="Kept in the story log."
          oninput={(e) => (note = e.currentTarget.value ?? '')}></li-input>
        <div class="row">
          {#each list as m (m.action)}
            <li-button data-move={m.action} variant={m.action === 'reject' ? 'danger' : 'primary'}
              disabled={busy || (m.action === 'publish' && blocked.length > 0)} onclick={() => move(m.action)}>{VERB[m.action]}</li-button>
          {/each}
        </div>
        {#if list.some((m) => m.action === 'publish') && blocked.length > 0}
          <p class="note" data-publish-blocked>Publish is off until the checklist's blocking items pass.</p>
        {/if}
      </div>
    {/if}
    {#if reviewer && open}
      <Links {api} {run} {id} />
    {/if}
  {/if}
  <p class="err" role="alert" data-error>{error}</p>
</div>
