<script>
  // After Change details: what happened, that no mail went out, Reply, and Undo for 15
  // minutes (checked at the tap; a server refusal reads the same).
  import { undoChange, undoOpen } from '../src/fix.js';

  let { api = null, u, onundone, onreply } = $props();
  let said = $state('');
  let busy = $state(false);
  const CLOSED = 'Undo closed after 15 minutes. Use Change details to move it again.';
  const RETAKEN = 'The old dates are booked by someone else now, so nothing changed. Use Change details to pick other dates.';

  async function undo() {
    if (!undoOpen(u)) return (said = CLOSED);
    busy = true;
    try {
      await undoChange(api, u.id);
      onundone?.();
    } catch (e) {
      said = e?.status === 422 ? CLOSED : e?.status === 409 ? RETAKEN : e?.status === 403 ? 'Your role cannot undo changes (needs intake.manage).' : (e?.message ?? CLOSED);
    } finally {
      busy = false;
    }
  }
</script>

<div class="card row" data-undo>
  <span class="note grow">{said || `Changed ${u.name}. No mail went out.`}</span>
  {#if !said}<li-button variant="secondary" data-act="undo" disabled={busy} onclick={undo}>Undo</li-button>{/if}
  <li-button variant="secondary" data-act="reply-fix" onclick={() => onreply?.()}>Reply</li-button>
</div>
