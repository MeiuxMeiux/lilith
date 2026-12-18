<script>
  // Season end (household.manage): after this day the retention job clears sealed notes,
  // photos and profile files last changed before it. Shown only to managers; no purge here.
  import { seasonEnd } from '../src/filters.js';

  let { api } = $props();
  let day = $state('');
  let said = $state('');
  let bad = $state(false);

  async function save() {
    try {
      await seasonEnd(api, day);
      [said, bad] = [`Season end saved: ${day}. Sealed details last changed before it are cleared after that day.`, false];
    } catch (e) {
      [said, bad] = [e?.kind === 'input' ? e.message : e?.status === 401 || e?.status === 403 ? 'You need the household manage permission to set this.' : 'The server refused that date.', true];
    }
  }
</script>

<div class="bar" data-season>
  <li-date label="Season end (retention)" data-field="season-end" value={day} onchange={(e) => (day = e.detail?.value ?? '')}></li-date>
  <li-button data-act="season-save" variant="secondary" disabled={!day} onclick={save}>Save season end</li-button>
  {#if said}<p class={bad ? 'err' : 'muted'} role={bad ? 'alert' : 'status'} data-season-said>{said}</p>{/if}
</div>
