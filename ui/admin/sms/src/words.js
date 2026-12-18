// Micro-dollar amounts (ledger units) as text, and plain words for every wizard refusal.
import { needsStepUp } from './api.js';

const str = (v) => (typeof v === 'string' ? v : '');

/** `$1.25`; sub-cent amounts keep four decimals so a small price never reads $0.00. */
export function dollars(micros) {
  const m = Number.isSafeInteger(micros) && micros > 0 ? micros : 0;
  const fine = m > 0 && m < 10_000;
  const scale = fine ? 10_000 : 100; // integer math: no float rounding surprises
  const units = Math.round(m / (1_000_000 / scale));
  const frac = String(units % scale).padStart(fine ? 4 : 2, '0');
  return `$${Math.floor(units / scale).toLocaleString('en-US')}.${frac}`;
}

/** `$4.00 once + $2.00 a month`, `no charge` when both are zero. */
export function cost({ once, month }) {
  const parts = [once ? `${dollars(once)} once` : '', month ? `${dollars(month)} a month` : ''].filter(Boolean);
  return parts.length ? parts.join(' + ') : 'no charge';
}

export const KEEPER_LIVE = 'Live setup is keeper-only. This panel runs the fake provider only; the keeper runs live setup.';
export const NOT_WIRED = 'The setup provider is not wired on this server, so setup cannot run yet.';
export const STALE = 'The plan changed since it was loaded. The refreshed plan is shown: review it and approve again.';

/**
 * Plain words for a failed approve or run. `cap` is set for a spending-cap refusal: the
 * cost that was due. Caps change only in the owner's budget screen, never here.
 */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return { text: e.message };
  const b = e?.body ?? {};
  const code = str(b.error);
  if (needsStepUp(e)) return { text: 'This needs a fresh passkey confirmation, and it was not accepted. Nothing changed.' };
  if (e?.status === 403) return { text: 'Your role cannot manage SMS setup.' };
  if (code === 'keeper_only') return { text: b.reason === 'live' ? KEEPER_LIVE : NOT_WIRED };
  if (code === 'sms.stale_plan') return { text: STALE, stale: true };
  if (code === 'sms.not_approved') return { text: 'Approve the current plan before running setup.' };
  if (e?.status === 402 || code === 'sms.budget') {
    const due = Number.isSafeInteger(b.due_micros) ? b.due_micros : 0;
    return { text: `The sms:setup spending cap refused this run: ${dollars(due)} is due now. Nothing was applied.`, cap: due };
  }
  if (code === 'sms.setup_failed') {
    const n = Array.isArray(b.ran) ? b.ran.length : 0;
    return { text: `Step "${str(b.step)}" failed (${str(b.reason) || 'failed'}). ${n} step${n === 1 ? '' : 's'} before it applied; run again to resume.`, reload: true };
  }
  return { text: e?.message || 'SMS setup did not complete.' };
}
