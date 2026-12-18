<script>
  // Quick add: title, date (li-date) and start (li-time, 22:00 by default) in the browser's
  // zone; Add gig saves a draft gig at once. On a phone: title, date, a day, Add = 4 taps,
  // then the row's Public switch announces it. Everything else waits for Edit.
  import { create, event } from '../src/api.js';
  import { why } from '../src/words.js';
  import { epoch, here } from '../src/zone.js';

  let { api = null, onadd } = $props();
  const tz = here();
  let title = $state('');
  let date = $state('');
  let time = $state('22:00');
  let err = $state('');
  let busy = $state(false);

  async function add() {
    err = '';
    const at = epoch(date, time, tz);
    if (!title.trim()) return (err = 'Give it a title.');
    if (at === null) return (err = 'Pick a date.');
    busy = true;
    try {
      const e = event({ title: title.trim(), kind: 'gig', starts_at: at, tz, status: 'draft' });
      e.id = await create(api, e);
      title = '';
      date = '';
      onadd?.(e);
    } catch (x) {
      err = why(x);
    } finally {
      busy = false;
    }
  }
</script>

<div class="card stack" data-quick>
  <h3>Quick add</h3>
  <div class="row">
    <li-input class="grow" label="Title" data-field="quick-title" value={title} required
      oninput={(e) => (title = e.currentTarget.value ?? '')}></li-input>
    <li-date label="Date" data-field="quick-date" value={date} onchange={(e) => (date = e.detail?.value ?? '')}></li-date>
    <li-time label="Start" data-field="quick-time" value={time} {tz} onchange={(e) => (time = e.detail?.value ?? time)}></li-time>
  </div>
  <p class="err" role="alert" data-quick-err>{err}</p>
  <div class="row">
    <li-button data-act="quick-add" disabled={busy} onclick={add}>Add gig</li-button>
    <span class="note">Saved as a draft in {tz}; switch Public on to announce it.</span>
  </div>
</div>
