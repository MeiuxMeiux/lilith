<svelte:options customElement={{ tag: 'li-admin-mail', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-mail: the mail admin screen. Four li-tabs panels, each its own element fed
  // the shell's client `.api` (CSRF + step-up live there): inbox (stored text only),
  // outbox (status, search, plain reasons, CSV),
  // compose (template, variables, server preview), broadcasts (draft -> dry-run count and
  // cost vs cap -> send) and the deliverability checklist (instructions, no DNS calls).
  import { kit } from '../../../kit/src/host.js';
  import css from './mail.css?inline';
  import './Inbox.svelte';
  import './Outbox.svelte';
  import './Compose.svelte';
  import './Broadcasts.svelte';
  import './Deliver.svelte';

  let { api = null } = $props();
</script>

<section class="stack" aria-labelledby="mail-h">
  <h2 id="mail-h">Mail</h2>
  <li-tabs label="Mail sections">
    <li-tab>Inbox</li-tab>
    <li-tab>Outbox</li-tab>
    <li-tab>Compose</li-tab>
    <li-tab>Broadcasts</li-tab>
    <li-tab>Deliverability</li-tab>
    <li-panel><li-mail-inbox {api}></li-mail-inbox></li-panel>
    <li-panel><li-mail-outbox {api}></li-mail-outbox></li-panel>
    <li-panel><li-mail-compose {api}></li-mail-compose></li-panel>
    <li-panel><li-mail-broadcasts {api}></li-mail-broadcasts></li-panel>
    <li-panel><li-mail-deliver {api}></li-mail-deliver></li-panel>
  </li-tabs>
</section>
