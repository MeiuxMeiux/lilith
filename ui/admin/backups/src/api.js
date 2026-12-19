// Backups panel endpoints (BETA-E2E-02a, plugin mounted at /p/backups, owner only). Calls go
// through the shell's client `.api` (CSRF header on writes). Writes ask for a fresh passkey
// with 403 {"error":"step_up"}, so each write runs the injected `stepUp()` and retries once.
// GET  /status -> { key: {recipient,last4}|null, live, runs: [{id,status,size,error}],
//                   drills: [{id,status,path,error}] }
// POST /key {identity} -> {recipient,last4}; 400 not_an_age_identity
// POST /run   -> {id, object_key, size, sha256}; 409 no_key
// POST /drill -> {id, ok, run_id, path, error, live}; 409 no_key
// POST /target {folder|null} -> {kind: bucket|folder, path}; 400 bad_folder {detail}
//   (HEARTH-08: runs go to <folder>/lilith-backups; null = the built-in bucket)
export const BASE = '/p/backups';
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const int = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);

export function need(api) {
  if (!api?.get || !api?.post) throw new Error('The admin connection is not ready, so backups cannot load.');
  return api;
}

const key = (k) => (k && typeof k === 'object' ? { recipient: str(k.recipient), last4: str(k.last4) } : null);

const target = (t) => ({ kind: t?.kind === 'folder' ? 'folder' : 'bucket', path: str(t?.path) });

export async function status(api) {
  const d = await need(api).get(`${BASE}/status`);
  return {
    key: key(d?.key),
    live: str(d?.live),
    target: target(d?.target),
    runs: list(d?.runs).map((r) => ({ id: str(r?.id), status: str(r?.status), size: int(r?.size), error: str(r?.error) })),
    drills: list(d?.drills).map((r) => ({ id: str(r?.id), status: str(r?.status), path: str(r?.path), error: str(r?.error) })),
  };
}

export const needsStepUp = (e) => e?.status === 403 && e?.body?.error === 'step_up';

const cancelled = () => Object.assign(new Error('Passkey confirmation was cancelled, so nothing changed.'), { kind: 'step_up_cancelled' });

async function stepped(go, stepUp) {
  try {
    return await go();
  } catch (e) {
    if (!needsStepUp(e)) throw e;
    if (!(await stepUp())) throw cancelled();
    return go();
  }
}

export const saveKey = async (api, identity, stepUp) => key(await stepped(() => need(api).post(`${BASE}/key`, { identity }), stepUp));
export const setTarget = async (api, folder, stepUp) => target(await stepped(() => need(api).post(`${BASE}/target`, { folder }), stepUp));
export const run = (api, stepUp) => stepped(() => need(api).post(`${BASE}/run`, {}), stepUp);

export async function drill(api, stepUp) {
  const d = await stepped(() => need(api).post(`${BASE}/drill`, {}), stepUp);
  return { ok: d?.ok === true, path: str(d?.path), live: str(d?.live), error: str(d?.error) };
}

/** Plain words for a refusal. */
export function why(e) {
  const code = e?.body?.error;
  if (e?.kind === 'step_up_cancelled') return e.message;
  if (code === 'no_key') return 'Save the backup key first.';
  if (code === 'not_an_age_identity') return 'That is not an age identity (it starts with AGE-SECRET-KEY-1).';
  if (code === 'owner_only') return 'Only the owner can manage backups.';
  if (code === 'bad_folder') return `That folder cannot hold backups: ${str(e?.body?.detail) || 'check the path'}.`;
  if (code === 'run_failed') return 'The backup did not finish. Check the server log.';
  return e?.message || 'The request failed.';
}
