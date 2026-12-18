// li-admin-fonts entry: registers the kit and the font panel's custom elements
// (li-admin-fonts, li-font-picker, li-font-upload). Server conversion is a later card.
import '../../../kit/src/index.js';
import '../components/Fonts.svelte';

export { ENDPOINT, metaErrors, upload } from './upload.js';
export { MAX_FONT, checkFont, sniff } from './sniff.js';
export { fontFace, pickFont, setFont } from './draft.js';
