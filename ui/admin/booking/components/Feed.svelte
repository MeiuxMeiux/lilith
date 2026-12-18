<script>
  // Calendar link: the private ICS feed URL for a phone or desktop calendar app (calendar
  // plugin). One button, a confirm (a new link stops the old one everywhere), then the URL
  // once with Copy. The shell client asks for a fresh step-up when the server wants one.
  import { feedLink } from '../src/api.js';
  import { feedWhy } from '../src/words.js';

  let { api = null } = $props();
  let ask = $state(false);
  let busy = $state(false);
  let url = $state('');
  let copied = $state('');
  let err = $state('');

  async function go() {
    busy = true;
    err = '';
    try {
      url = await feedLink(api);
      copied = '';
      ask = false;
    } catch (e) {
      err = feedWhy(e);
    } finally {
      busy = false;
    }
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(url);
      copied = 'Copied.';
    } catch {
      copied = 'Copy failed. Select the link and copy it by hand.';
    }
  }
</script>

<div class="card stack" data-feed>
  <h3>Calendar link</h3>
  <p class="note">Follow your bookings and gigs in your phone's calendar app with a private link. Keep it to yourself: anyone with it can read the calendar.</p>
  {#if url}
    <div class="stack" role="group" aria-label="Private calendar link, shown once">
      <code class="msg" data-feed-url>{url}</code>
      <div class="row">
        <li-button data-act="feed-copy" variant="primary" onclick={copy}>Copy link</li-button>
        <li-button data-act="feed-done" variant="secondary" onclick={() => ((url = ''), (copied = ''))}>Done</li-button>
      </div>
      <p class="note" aria-live="polite" data-feed-copied>{copied}</p>
    </div>
  {:else if ask}
    <div class="stack" role="group" aria-label="New calendar link" data-feed-confirm>
      <p>A new link stops the old one in every calendar app that uses it.</p>
      <div class="row">
        <li-button data-act="feed-go" variant="primary" disabled={busy} onclick={go}>Get the new link</li-button>
        <li-button data-act="feed-cancel" variant="secondary" onclick={() => (ask = false)}>Cancel</li-button>
      </div>
    </div>
  {:else}
    <div class="row"><li-button data-act="feed" onclick={() => ((ask = true), (err = ''))}>Get calendar link</li-button></div>
  {/if}
  <p class="err" role="alert" data-feed-err>{err}</p>
</div>
