// Typewriter: reveals `text` one character per step. Pausable; the box is reserved
// by the caller (a hidden full-text ghost), so typing never shifts layout.
import { loop } from './gate.js';

export function typer(text, onChars, { cps = 28, onDone = () => {} } = {}) {
  let shown = 0;
  let carry = 0;
  const l = loop((dt) => {
    carry += (dt * cps) / 1000;
    const n = Math.floor(carry);
    if (!n) return;
    carry -= n;
    shown = Math.min(text.length, shown + n);
    onChars(shown);
    if (shown >= text.length) {
      l.stop();
      onDone();
    }
  });
  return {
    start: () => shown < text.length && l.start(),
    stop: () => l.stop(),
    finish: () => {
      l.stop();
      shown = text.length;
      onChars(shown);
      onDone();
    },
    get running() {
      return l.running;
    },
  };
}
