// Releases panel endpoints (BETA-REL-01b, lilithd --features releases). Calls go through
// the shell's client `.api`: CSRF header on every write, and a 401 StepUp runs the shell's
// passkey prompt and retries once (publish, point, rollback, mint need a 5-minute step-up).
// GET  /admin/api/releases -> { channels: {<ch>: {current, releases, history}}, codes }
// POST /publish {channel, version, notes, targets:[{os, arch, path}]} -> {id, version}
// POST /point {channel, id} | /rollback {channel} -> {id, version}
// POST /codes {label} -> {code, fingerprint} (the code is shown once, never kept)
// POST /codes/{fp}/revoke -> {revoked}
export const BASE = '/admin/api/releases';
export const OSES = ['linux', 'windows', 'macos'];
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const int = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);

export function need(api) {
  if (!api?.get || !api?.post) throw new Error('The admin connection is not ready, so releases cannot load.');
  return api;
}

const artifact = (a) => ({ os: str(a?.os), arch: str(a?.arch), file: str(a?.file_name), size: int(a?.size), sha256: str(a?.sha256) });
const release = (r) =>
  r && typeof r === 'object'
    ? { id: int(r.id), version: str(r.version), notes: str(r.notes), at: int(r.created_at), artifacts: list(r.artifacts).map(artifact) }
    : null;

function channel(name, c) {
  const releases = list(c?.releases).map(release).filter(Boolean);
  const ver = (id) => releases.find((r) => r.id === id)?.version ?? `#${id}`;
  const history = list(c?.history).map((h) => ({ id: int(h?.id), version: ver(int(h?.id)), why: str(h?.why), by: str(h?.by) }));
  return { name, current: release(c?.current), releases, history };
}

export async function load(api) {
  const d = await need(api).get(BASE);
  const chans = d?.channels && typeof d.channels === 'object' ? d.channels : {};
  return {
    channels: Object.keys(chans).sort().map((n) => channel(n, chans[n])),
    codes: list(d?.codes).map((c) => ({ label: str(c?.label), fp: str(c?.fingerprint), revoked: c?.revoked === true })),
  };
}

export const publish = (api, b) => need(api).post(`${BASE}/publish`, b);
export const point = (api, ch, id) => need(api).post(`${BASE}/point`, { channel: ch, id });
export const rollback = (api, ch) => need(api).post(`${BASE}/rollback`, { channel: ch });
export const mint = (api, label) => need(api).post(`${BASE}/codes`, { label });
export const revoke = (api, fp) => need(api).post(`${BASE}/codes/${encodeURIComponent(fp)}/revoke`, {});

/** Human size: bytes, KiB, MiB, GiB. */
export function size(n) {
  const u = ['B', 'KiB', 'MiB', 'GiB'];
  let i = 0;
  let v = n;
  while (v >= 1024 && i < u.length - 1) (v /= 1024), (i += 1);
  return i ? `${v.toFixed(1)} ${u[i]}` : `${v} B`;
}

const WORDS = {
  releases_off: 'The releases plugin is off. Turn it on in Plugins first.',
  forbidden: 'Your role cannot manage releases.',
  exists: 'That version is already published on this channel.',
  no_release: 'There is no earlier release to go back to.',
  version: 'The version must look like v1.2.3.',
  channel: 'Pick a channel.',
  path: 'A target path must name a regular file inside the releases inbox.',
  os: 'Pick a system for every target.',
  arch: 'Every target needs an architecture (letters, digits, dot, dash).',
  size: 'A target file is empty or too large.',
  notes: 'The notes are too long.',
  label: 'The code needs a short label.',
  artifacts: 'Add between one and sixteen targets, one per system and architecture.',
  file_name: 'A target file name may use letters, digits, dot, dash and underscore.',
  fingerprint: 'That code fingerprint is not valid.',
};

/** Plain words for a refusal (typed shell errors keep their own message). */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  const code = str(e?.body?.error);
  return WORDS[code] || (code ? `Refused: ${code}.` : e?.message || 'The request failed.');
}
