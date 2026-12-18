// Page transitions: cross-document View Transitions where the engine has them (a cross-fade
// timed by --li-motion-page from the skin preset, else --li-motion-slow, capped at 600 ms;
// flavors restyle ::view-transition-* in their sheet).
// Engines without them ignore the rule: navigation is instant. Off or reduced: rule removed.
import { watchLevel } from '../kit/motion/level.js';
import { adopt, drop } from '../kit/motion/sheet.js';

export const CSS = '@view-transition{navigation:auto}' +
  '::view-transition-old(root),::view-transition-new(root){animation-duration:min(var(--li-motion-page,var(--li-motion-slow,420ms)),600ms)}';

export default function transition(el) {
  return watchLevel(el, (lvl) => (lvl === 'off' ? drop('transition') : adopt('transition', CSS)));
}
