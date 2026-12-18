<svelte:options
  customElement={{
    tag: 'li-upload',
    shadow: 'open',
    props: {
      action: { type: 'String' },
      accept: { type: 'String' },
      maxSize: { type: 'Number', attribute: 'max-size' },
      csrf: { type: 'String' },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-upload: one image. Drop, paste or browse through li-file-drop; a local object-URL
  // preview shows at once, the file POSTs (multipart field `file`, x-csrf-token header)
  // with a progress bar and a Cancel button. li-focal-point on the preview picks x,y.
  // The server answers JSON {key, variants, colour, placeholder}; `upload` emits
  // {key, focal:{x,y}, media}. `uploaderror` {reason: size|type|server|network, status}.
  // The precheck is a courtesy: the server sniffs and caps every upload itself.
  import { onDestroy } from 'svelte';
  import { emit, kit } from '../src/host.js';
  import css from './upload.css?inline';
  import './Button.svelte';
  import './FileDrop.svelte';
  import './FocalPoint.svelte';

  let { action = '', accept = 'image/jpeg,image/png,image/gif,image/webp', maxSize = 20971520, csrf = '', label = 'Drop an image, paste one, or press Enter to browse', disabled = false } = $props();
  const me = $host();
  const SAY = { size: 'That file is too large.', type: 'That file type is not allowed.', server: 'The server refused the upload.', network: 'The upload failed. Check the connection and try again.' };
  let phase = $state('idle'); // idle | sending | done | error
  let url = $state('');
  let pct = $state(null);
  let reason = $state('');
  let status = $state('');
  let focal = $state({ x: 0.5, y: 0.5 });
  let xhr = null;
  let bar = $state();

  $effect(() => bar?.style.setProperty('--li-pct', `${pct ?? 0}%`));
  onDestroy(() => (xhr?.abort(), drop()));

  function drop() {
    if (url) URL.revokeObjectURL(url);
    url = '';
  }

  function fail(why, code = 0) {
    phase = 'error';
    reason = why;
    status = '';
    emit(me, 'uploaderror', { reason: why, status: code });
  }

  function onfiles(e) {
    e.stopPropagation();
    const { files, rejected } = e.detail;
    if (!files.length) return rejected.length && (drop(), fail(rejected[0].reason === 'size' ? 'size' : 'type'));
    xhr?.abort();
    drop();
    url = URL.createObjectURL(files[0]);
    focal = { x: 0.5, y: 0.5 };
    send(files[0]);
  }

  function send(file) {
    const x = (xhr = new XMLHttpRequest());
    phase = 'sending';
    reason = '';
    pct = null;
    status = `Uploading ${file.name}`;
    x.upload.onprogress = (p) => (pct = p.lengthComputable && p.total ? Math.round((p.loaded / p.total) * 100) : null);
    x.onerror = () => xhr === x && ((xhr = null), fail('network'));
    x.onload = () => {
      if (xhr !== x) return;
      xhr = null;
      const code = x.status;
      if (code === 413) return fail('size', code);
      if (code === 415) return fail('type', code);
      let body = null;
      try {
        body = JSON.parse(x.responseText);
      } catch {
        body = null;
      }
      if (code < 200 || code > 299 || typeof body?.key !== 'string' || !body.key) return fail('server', code);
      phase = 'done';
      pct = 100;
      status = 'Uploaded';
      emit(me, 'upload', { key: body.key, focal: { ...focal }, media: body });
    };
    x.open('POST', action);
    if (csrf) x.setRequestHeader('x-csrf-token', csrf);
    const fd = new FormData();
    fd.append('file', file, file.name);
    x.send(fd);
  }

  function cancel() {
    const x = xhr;
    xhr = null;
    x?.abort();
    drop();
    phase = 'idle';
    pct = null;
    status = 'Upload cancelled';
    emit(me, 'uploadcancel', {});
  }

  function onfocal(e) {
    e.stopPropagation();
    focal = { x: e.detail.x, y: e.detail.y };
    emit(me, 'focal', { ...focal });
  }
</script>

<li-file-drop part="drop" {accept} max-size={maxSize} {label} {disabled} {onfiles}></li-file-drop>
{#if url}
  <li-focal-point part="preview" src={url} x={focal.x} y={focal.y} {disabled} {onfocal}></li-focal-point>
{/if}
{#if phase === 'sending'}
  <div class="row">
    <div bind:this={bar} class="bar" class:busy={pct === null} part="progress" role="progressbar" aria-label="Upload progress" aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct ?? undefined}>
      <span class="fill"></span>
    </div>
    <!-- li-button wraps a native button: keys and role come with it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <li-button part="cancel" variant="ghost" onclick={cancel}>Cancel</li-button>
  </div>
{/if}
<p class="status" part="status" role="status">{status}</p>
<p class="error" part="error" role="alert" data-reason={reason || undefined}>{reason ? SAY[reason] : ''}</p>
