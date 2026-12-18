<script>
  // Code pad: a custom keypad (no native number input, no phone keyboard covering the sheet).
  // Digits only, up to `max`; the code is shown masked and lives only in this component.
  let { value = $bindable(''), max = 10 } = $props();
  const KEYS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', 'clear', '0', 'back'];
  const press = (k) => {
    if (k === 'clear') value = '';
    else if (k === 'back') value = value.slice(0, -1);
    else if (value.length < max) value += k;
  };
  const label = (k) => (k === 'clear' ? 'Clear' : k === 'back' ? 'Delete' : k);
</script>

<p class="code" data-code aria-live="polite">{value ? '•'.repeat(value.length) : 'Type the pickup code'}</p>
<div class="pad" role="group" aria-label="Code pad">
  {#each KEYS as k (k)}
    <li-button variant="secondary" data-key={k} onclick={() => press(k)}>{label(k)}</li-button>
  {/each}
</div>
