<script>
  // Status actions (content.publish holders only; the parent never mounts this otherwise):
  // Publish, Schedule (a day from li-date plus a local time from li-time, sent as at_ms,
  // future only), Archive (a status, never a delete) and Back to draft. One POST per
  // action; the server answers the truth.
  import { parts, schedule as at } from '../src/post.js';
  import { when, LABEL } from '../src/words.js';

  let { status, at_ms = 0, busy = false, onstatus } = $props();
  const start = parts(at_ms);
  let date = $state(start.date);
  let time = $state(start.time || '09:00');
  let atErr = $state('');

  function schedule() {
    const r = at(date, time);
    atErr = r.error ?? '';
    if (r.at_ms) onstatus('scheduled', r.at_ms);
  }
</script>

<section class="stack" aria-labelledby="st-h" data-status>
  <h3 id="st-h">Status <span class="chip" data-chip={status}>{LABEL[status]}</span></h3>
  {#if status === 'scheduled' && at_ms}<p class="note" data-at>Goes live {when(at_ms)} (local time).</p>{/if}
  <div class="row">
    {#if status !== 'published'}<li-button variant="primary" data-act="publish" disabled={busy} onclick={() => onstatus('published')}>Publish</li-button>{/if}
    {#if status !== 'draft'}<li-button variant="secondary" data-act="draft" disabled={busy} onclick={() => onstatus('draft')}>Back to draft</li-button>{/if}
    {#if status !== 'archived'}<li-button variant="secondary" data-act="archive" disabled={busy} onclick={() => onstatus('archived')}>Archive</li-button>{/if}
  </div>
  <div class="row">
    <li-date label="Publish on" data-field="at-date" value={date}
      onchange={(e) => ((date = e.detail?.value ?? date), (atErr = ''))}></li-date>
    <li-time label="At (local time)" data-field="at-time" value={time}
      onchange={(e) => ((time = e.detail?.value ?? time), (atErr = ''))}></li-time>
    <li-button variant="secondary" data-act="schedule" disabled={busy} onclick={schedule}>Schedule</li-button>
  </div>
  {#if atErr}<p class="err" role="alert" data-err="at">{atErr}</p>{/if}
</section>
