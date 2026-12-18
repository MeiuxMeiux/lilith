// The kit elements the shell registers up front: ui/kit/src/index.js minus LAZY, the heavy
// ones no shell screen shows. Every panel's src/index.js imports the full kit index, which
// vite.chunks.js keeps out of core: LAZY elements register when the first panel loads. Kept in
// step with the kit index by test/kit.test.js. Budget: admin initial gzip <= 80 kB (BUDGETS.md).
export const LAZY = ['Player', 'SignaturePad', 'Share', 'ColorWheel', 'ColorPicker'];
import '../../../kit/components/Button.svelte';
import '../../../kit/components/Input.svelte';
import '../../../kit/components/Switch.svelte';
import '../../../kit/components/Check.svelte';
import '../../../kit/components/Radio.svelte';
import '../../../kit/components/RadioGroup.svelte';
import '../../../kit/components/Select.svelte';
import '../../../kit/components/Tabs.svelte';
import '../../../kit/components/Modal.svelte';
import '../../../kit/components/Toast.svelte';
import '../../../kit/components/Tooltip.svelte';
import '../../../kit/components/Slider.svelte';
import '../../../kit/components/Table.svelte';
import '../../../kit/components/Tree.svelte';
import '../../../kit/components/FileDrop.svelte';
import '../../../kit/components/FocalPoint.svelte';
import '../../../kit/components/Upload.svelte';
import '../../../kit/components/CardBg.svelte';
import '../../../kit/components/CommandPalette.svelte';
import '../../../kit/components/TextFx.svelte';
import '../../../kit/components/Viz.svelte';
import '../../../kit/components/controls/Toggle.svelte';
import '../../../kit/components/controls/Segmented.svelte';
import '../../../kit/components/controls/ChipPicker.svelte';
import '../../../kit/components/controls/CardPicker.svelte';
import '../../../kit/components/controls/ModalDrill.svelte';
import '../../../kit/motion/Motion.svelte';
