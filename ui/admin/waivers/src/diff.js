// Line diff for two waiver versions (LCS; texts are a few hundred lines at most, capped at
// 2000 lines each so the table stays small). Rows: { op: ' ' | '+' | '-', text }.
export const CAP = 2000;
export function diff(a, b) {
  const x = String(a ?? '').split('\n').slice(0, CAP);
  const y = String(b ?? '').split('\n').slice(0, CAP);
  const m = x.length, n = y.length;
  const L = Array.from({ length: m + 1 }, () => new Uint16Array(n + 1));
  for (let i = m - 1; i >= 0; i--) for (let j = n - 1; j >= 0; j--) L[i][j] = x[i] === y[j] ? L[i + 1][j + 1] + 1 : Math.max(L[i + 1][j], L[i][j + 1]);
  const out = [];
  let i = 0, j = 0;
  while (i < m && j < n) {
    if (x[i] === y[j]) out.push({ op: ' ', text: x[i++] }), j++;
    else if (L[i + 1][j] >= L[i][j + 1]) out.push({ op: '-', text: x[i++] });
    else out.push({ op: '+', text: y[j++] });
  }
  while (i < m) out.push({ op: '-', text: x[i++] });
  while (j < n) out.push({ op: '+', text: y[j++] });
  return out;
}
export const changed = (rows) => rows.filter((r) => r.op !== ' ').length;
