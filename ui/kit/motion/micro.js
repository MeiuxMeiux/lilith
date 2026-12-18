// Micro-interactions (motion map part 2) as constructable sheets, tokens only. STILL is the held
// frame and always applies; MOVE is added only while the motion level is not off (reduced
// motion or a visitor's off drops it). Driven by state the islands already set, never timers:
// mini bar + mix cards by data-state/--li-pos (widget events), booking by data-dir/data-state.
// Opacity and transform only (CLS 0); flavor CSS recolours or retimes through the tokens.
import { watchLevel } from './level.js';
import { adopt, drop } from './sheet.js';

const RING = 'box-shadow:0 0 0 2px var(--li-accent)';
export const STILL = {
  mixes: '.li-mixbar{--li-pos:0}.li-mixbar::before{content:"";position:absolute;inset:auto 0 0;height:2px;' +
    'background:var(--li-accent);transform-origin:0 50%;transform:scaleX(var(--li-pos))}' +
    '.li-mixbar-eq{display:inline-flex;gap:2px;align-items:end;height:1rem}' +
    '.li-mixbar-eq i{width:3px;height:100%;background:currentColor;transform:scaleY(.5);transform-origin:50% 100%}' +
    `.li-mix[data-state=playing] .li-mix-play,.li-mix-play:focus-visible{${RING}}`,
  booking: '.li-book-sent h2::before{content:"\\2713\\00a0";color:var(--li-accent)}',
};
export const MOVE = {
  mixes: '.li-mixbar::before{transition:transform var(--li-motion-fast,160ms) linear}' +
    '.li-mixbar[data-state=playing] .li-mixbar-eq i{animation:li-eq var(--li-motion-slow,420ms) ease-in-out infinite alternate}' +
    '.li-mixbar-eq i:nth-child(2){animation-delay:calc(var(--li-motion-slow,420ms)/-3)}' +
    '.li-mixbar-eq i:nth-child(3){animation-delay:calc(var(--li-motion-slow,420ms)/-1.5)}' +
    '@keyframes li-eq{from{transform:scaleY(.25)}to{transform:scaleY(1)}}' +
    '.li-mix-play{transition:box-shadow var(--li-motion-base,200ms) var(--li-ease-out,ease-out)}' +
    `.li-mix-play:hover{${RING}}`,
  booking: '.li-book-on .li-book-step:not([hidden]),.li-book-sent:not([hidden]){animation:li-step ' +
    'var(--li-motion-base,200ms) var(--li-ease-out,ease-out) both}' +
    '.li-book-on[data-dir=back] .li-book-step:not([hidden]){animation-name:li-step-back}' +
    '.li-book-on [id$=-why]{animation:li-fade var(--li-motion-base,200ms) both}' +
    '.li-book-on[data-state=sent] .li-book-sent h2::before{display:inline-block;animation:li-stamp var(--li-motion-slow,420ms) both}' +
    '@keyframes li-step{from{opacity:0;transform:translate3d(1rem,0,0)}}' +
    '@keyframes li-step-back{from{opacity:0;transform:translate3d(-1rem,0,0)}}' +
    '@keyframes li-fade{from{opacity:0}}@keyframes li-stamp{from{opacity:0;transform:scale(1.6)}}',
};

/** Adopt `kind`'s held frame now and its motion while the level allows; returns a stop fn. */
export default function micro(el, kind) {
  adopt(`micro-${kind}`, STILL[kind]);
  return watchLevel(el, (lvl) =>
    lvl === 'off' ? drop(`micro-move-${kind}`) : adopt(`micro-move-${kind}`, MOVE[kind]));
}
