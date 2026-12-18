<svelte:options customElement={{ tag: 'li-admin-fonts', shadow: 'open', props: { skinId: { type: 'String', attribute: 'skin-id' } }, extend: kit(css) }} />

<script>
  // li-admin-fonts: the Fonts admin panel. The shell hands it `.api` (admin client); the
  // SkinStore (`.store`) and the draft's id (`skin-id`) come from the skin builder wiring.
  import { kit } from '../../../kit/src/host.js';
  import css from './fonts.css?inline';
  import './Picker.svelte';
  import './Upload.svelte';

  let { api = null, store = null, skinId = '' } = $props();
</script>

<div class="stack">
  <li-font-picker {store} skin-id={skinId}></li-font-picker>
  <li-font-upload {api}></li-font-upload>
</div>
