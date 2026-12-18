// Money from integer cents only: never parsed as a float, never divided in floating point.
// 123405 -> "$1,234.05", -250 -> "-$2.50"; a non-integer shows as a dash.

/** Format integer cents as dollars with thousands separators. */
export function money(cents, sign = '$') {
  if (!Number.isSafeInteger(cents)) return '—';
  const neg = cents < 0;
  const abs = neg ? -cents : cents;
  const minor = abs % 100;
  const whole = String((abs - minor) / 100).replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  return `${neg ? '-' : ''}${sign}${whole}.${String(minor).padStart(2, '0')}`;
}

/** Sum integer cents; any non-integer counts as 0. */
export const sum = (xs) => xs.reduce((a, c) => a + (Number.isSafeInteger(c) ? c : 0), 0);
