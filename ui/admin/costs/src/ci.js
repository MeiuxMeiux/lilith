// CI minutes come from a report the owner pastes (CI is manual and Linux only, so there is
// no live feed). Shape (one JSON object, up to 64 KB):
//   { "period": "2026-11", "minutes_used": 412, "minutes_included": 2000,
//     "runs": [{ "id": "r1", "minutes": 12 }] }        // runs optional
// Every problem throws an Error whose message says what to fix; nothing is guessed.
import { MONTH } from './forecast.js';

export const MAX_REPORT = 64 * 1024;
const whole = (v) => Number.isSafeInteger(v) && v >= 0;
const fail = (msg) => {
  throw new Error(msg);
};

/** Pasted text -> `{ period, used, included, runs }`, or throws a readable Error. */
export function parseCiReport(text) {
  const src = String(text ?? '').trim();
  if (!src) fail('Paste a CI report first: a JSON object with period, minutes_used and minutes_included.');
  if (src.length > MAX_REPORT) fail('That CI report is over 64 KB. Paste the summary object, not the full log.');
  let doc;
  try {
    doc = JSON.parse(src);
  } catch (e) {
    fail(`That CI report is not valid JSON (${String(e.message).replace(/^JSON\.parse: /, '')}). Check for a missing quote, comma or brace.`);
  }
  if (!doc || typeof doc !== 'object' || Array.isArray(doc)) fail('A CI report must be one JSON object, like {"period": "2026-11", "minutes_used": 0, "minutes_included": 2000}.');
  if (!MONTH.test(String(doc.period ?? ''))) fail('The CI report needs "period" as a month like "2026-11".');
  if (!whole(doc.minutes_used)) fail('The CI report needs "minutes_used" as a whole number of minutes, 0 or more.');
  if (!whole(doc.minutes_included)) fail('The CI report needs "minutes_included" as a whole number of minutes, 0 or more (0 if none are free).');
  let runs = [];
  if (doc.runs !== undefined) {
    if (!Array.isArray(doc.runs)) fail('"runs" in the CI report must be a list.');
    runs = doc.runs.map((r, i) => {
      if (!r || !whole(r.minutes)) fail(`Run ${i + 1} in the CI report needs "minutes" as a whole number.`);
      return { id: String(r.id ?? i + 1).slice(0, 64), minutes: r.minutes };
    });
    const sum = runs.reduce((a, r) => a + r.minutes, 0);
    if (sum !== doc.minutes_used) fail(`The CI report's runs add up to ${sum} minutes but "minutes_used" says ${doc.minutes_used}.`);
  }
  return { period: doc.period, used: doc.minutes_used, included: doc.minutes_included, runs };
}
