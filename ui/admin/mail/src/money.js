// Micro-dollar amounts (ledger units) as text, plus plain words for send failures.

/** `$1.25`; sub-cent amounts keep four decimals so a one-mail estimate never reads $0.00. */
export function dollars(micros) {
  const m = Number.isSafeInteger(micros) && micros > 0 ? micros : 0;
  const fine = m > 0 && m < 10_000;
  const scale = fine ? 10_000 : 100; // integer math: no float rounding surprises
  const units = Math.round(m / (1_000_000 / scale));
  const frac = String(units % scale).padStart(fine ? 4 : 2, '0');
  return `$${Math.floor(units / scale).toLocaleString('en-US')}.${frac}`;
}

/** Plain words for a failed send; `e` is the shell client's ApiError (kind, status). */
export function sendError(e, plan) {
  if (e?.kind === 'step_up_cancelled') return 'Passkey confirmation was cancelled, so nothing was sent.';
  if (e?.status === 409) return 'This broadcast was already queued.';
  if (e?.status === 403 && plan?.over) return 'Not sent: this broadcast is over the mail budget cap.';
  if (e?.status === 403) return 'Not sent: your role cannot send broadcasts.';
  return e?.message || 'The broadcast was not sent.';
}

/** A fresh idempotency key per draft, so a double click queues one mail. */
export const idem = () => globalThis.crypto?.randomUUID?.() ?? `${Date.now()}-${Math.random().toString(36).slice(2)}`;
