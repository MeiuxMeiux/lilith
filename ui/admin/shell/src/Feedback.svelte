<svelte:options customElement={{ tag: 'li-admin-feedback', shadow: 'open', extend: kit(css) }} />

<script module>
  import { kit } from '../../../kit/src/host.js';
  const css = `:host{display:inline-block}.fb{display:grid;gap:.75rem;min-width:0}
textarea{font:inherit;color:var(--li-text);background:var(--li-surface);border:1px solid var(--li-border);border-radius:.5rem;padding:.5rem;min-height:6rem;resize:vertical;scrollbar-width:thin;scrollbar-color:var(--li-scrollbar-thumb) var(--li-scrollbar-track)}
.row{display:flex;flex-wrap:wrap;gap:.5rem;align-items:center}p[role=status]{margin:0;color:var(--li-muted)}`;
  const KINDS = [['bug', 'Bug'], ['idea', 'Idea'], ['question', 'Question']];
</script>

<script>
  // li-admin-feedback: the always-there Feedback button of the admin header (lazy chunk,
  // src/panels.js). Bug, idea or question -> one ticket through the same POST /p/tickets/new
  // the site uses (staff session + CSRF header, so bot guard, quotas and audit are the
  // server's, unchanged). A screenshot is opt-in, bugs only, taken after its own click;
  // ideas are filed as kind idea for the roadmap (the host links them to a request).
  // Without getDisplayMedia (phone browsers) a picture pick stands in, same limits as the
  // site report form (report-shots.js hint: PNG/JPEG/WebP, 4 MB).
  import { CSRF_HEADER } from './api.js';
  import { BYTES, TYPES, capture, hint } from '../../../site-islands/report-shots.js';
  import { say } from '../../../site-islands/report-words.js';

  const csrf = () => document.querySelector('meta[name="csrf-token"]')?.getAttribute('content') ?? '';

  let open = $state(false);
  let kind = $state('bug');
  let title = $state('');
  let body = $state('');
  let shot = $state(null);
  let msg = $state('');
  let busy = $state(false);
  const canSnap = !!globalThis.navigator?.mediaDevices?.getDisplayMedia;
  const ready = $derived(!busy && title.trim() && body.trim());

  async function snap() {
    msg = '';
    try { shot = await capture(navigator.mediaDevices); } catch { msg = 'No screenshot was taken.'; }
  }

  function pick(e) {
    const [f] = e.detail?.files ?? [];
    const why = f ? hint(0, f) : e.detail?.rejected?.[0]?.reason === 'size' ? 'too_large' : 'bad_image';
    if (why) return (msg = say(422, why));
    msg = '';
    shot = f;
  }

  async function send() {
    if (!ready) return;
    busy = true;
    msg = 'Sending…';
    const fd = new FormData();
    fd.set('title', title.trim());
    fd.set('body', body);
    fd.set('kind', kind);
    fd.set('page_url', location.pathname); // own path: the server joins its origin
    if (shot && kind === 'bug') fd.append('shot', shot, shot.name);
    try {
      const r = await fetch('/p/tickets/new', { method: 'POST', body: fd, credentials: 'same-origin', headers: { accept: 'application/json', [CSRF_HEADER]: csrf() } });
      const j = await r.json().catch(() => ({}));
      if (r.status === 201) {
        title = ''; body = ''; shot = null;
        msg = kind === 'idea' ? `Thanks! Idea #${j.number} is on the roadmap list.` : `Thanks! Ticket #${j.number}.`;
      } else msg = say(r.status, j.error);
    } catch {
      msg = say(0, 'offline');
    }
    busy = false;
  }
</script>

<li-button variant="secondary" pressed={open} onclick={() => (open = !open)}>Feedback</li-button>
<li-modal {open} label="Feedback" onclose={() => (open = false)}>
  <form class="fb" onsubmit={(e) => { e.preventDefault(); send(); }}>
    <li-radio-group value={kind} aria-label="Kind" onchange={(e) => (kind = e.target.value)}>
      {#each KINDS as [k, l] (k)}<li-radio value={k} label={l}></li-radio>{/each}
    </li-radio-group>
    <li-input label="Title" value={title} oninput={(e) => (title = e.target.value ?? '')}></li-input>
    <label class="fb">What happened, or what would help?
      <textarea maxlength="8000" bind:value={body}></textarea></label>
    {#if kind === 'bug' && !canSnap}<li-file-drop accept={TYPES.join(',')} max-size={BYTES} label={shot ? `Picture: ${shot.name}. Press to pick another` : 'Add a picture (PNG, JPEG or WebP, up to 4 MB)'} onfiles={pick}></li-file-drop>{/if}
    <div class="row">
      {#if kind === 'bug' && canSnap}<li-button variant="secondary" onclick={snap}>{shot ? 'Retake screenshot' : 'Add a screenshot'}</li-button>{/if}
      {#if shot && kind === 'bug'}<li-button variant="secondary" onclick={() => (shot = null)}>{canSnap ? 'Remove screenshot' : 'Remove picture'}</li-button>{/if}
      <li-button disabled={!ready} onclick={send}>Send</li-button>
    </div>
    <p role="status">{msg}</p>
  </form>
</li-modal>
