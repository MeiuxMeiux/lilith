<svelte:options
  customElement={{
    tag: 'li-file-drop',
    shadow: 'open',
    props: {
      accept: { type: 'String' },
      maxSize: { type: 'Number', attribute: 'max-size' },
      multiple: { type: 'Boolean' },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-file-drop: a role=button drop zone. Drag files onto it, paste them while it has
  // focus, or press Enter/Space (or click) to open the browse dialog (the native input
  // stays hidden and carries the same label). A client-side precheck against
  // `accept` (".png,image/*") and `max-size` (bytes) splits files into accepted and
  // rejected (`files` event: {files, rejected:[{name, reason}]}) and announces the result
  // in a status region. This is a courtesy only: the server re-validates every upload.
  import { emit, kit } from '../src/host.js';
  import css from './file-drop.css?inline';

  let { accept = '', maxSize = 0, multiple = false, disabled = false, label = 'Drop files here or press Enter to browse' } =
    $props();
  const me = $host();
  const WHY = { type: 'type not allowed', size: 'too large', count: 'only one file allowed' };
  let input = $state();
  let over = $state(false);
  let status = $state('');
  const rules = $derived(String(accept ?? '').toLowerCase().split(',').map((s) => s.trim()).filter(Boolean));

  function typeOk(f) {
    const n = f.name.toLowerCase();
    const t = (f.type || '').toLowerCase();
    return !rules.length || rules.some((r) => (r.startsWith('.') ? n.endsWith(r) : r.endsWith('/*') ? t.startsWith(r.slice(0, -1)) : t === r));
  }

  function take(list) {
    const all = [...(list ?? [])];
    const files = [];
    const rejected = [];
    all.forEach((f, i) => {
      const reason = !multiple && i > 0 ? 'count' : !typeOk(f) ? 'type' : maxSize > 0 && f.size > maxSize ? 'size' : '';
      reason ? rejected.push({ name: f.name, reason }) : files.push(f);
    });
    const no = rejected.map((r) => `${r.name}: ${WHY[r.reason]}`).join('; ');
    status = `${files.length} file${files.length === 1 ? '' : 's'} ready` + (no ? `. Rejected ${no}` : '');
    emit(me, 'files', { files, rejected });
  }

  function browse() {
    if (!disabled) input?.click();
  }

  function drag(e) {
    e.preventDefault();
    if (!disabled) over = true;
  }

  function ondrop(e) {
    e.preventDefault();
    over = false;
    if (!disabled) take(e.dataTransfer?.files);
  }
</script>

<div
  data-focus
  part="zone"
  class="zone"
  class:over
  role="button"
  tabindex={disabled ? -1 : 0}
  aria-disabled={disabled ? 'true' : undefined}
  aria-describedby="st"
  onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), browse())}
  onclick={browse}
  ondragenter={drag}
  ondragover={drag}
  ondragleave={() => (over = false)}
  {ondrop}
  onpaste={(e) => !disabled && e.clipboardData?.files?.length && (e.preventDefault(), take(e.clipboardData.files))}
>
  <span class="label">{label}</span>
</div>
<input
  bind:this={input}
  type="file"
  hidden
  tabindex="-1"
  aria-label={label}
  accept={accept || undefined}
  {multiple}
  onchange={() => (take(input.files), (input.value = ''))}
/>
<p id="st" part="status" class="status" role="status">{status}</p>
