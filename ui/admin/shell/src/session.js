// Admin session wiring: the CSRF-carrying client panels use, with a step-up prompt
// (li-step-up, appended to <body> by the shell) that asserts a passkey and retries once.
// `onError` sees every failed call (sign-in redirect, alert text) before it rethrows.
import { client } from './api.js';
import { assertPasskey } from './stepup.js';

export function session(getToken, setToken, onError) {
  const raw = client({ csrf: getToken, onCsrf: setToken });
  const prompt = document.createElement('li-step-up');
  prompt.run = () => assertPasskey(raw.post);
  const base = client({ csrf: getToken, onCsrf: setToken, stepUp: () => prompt.ask() });
  const fail = (e) => {
    onError(e);
    throw e;
  };
  const api = Object.fromEntries(Object.entries(base).map(([k, f]) => [k, (...a) => f(...a).catch(fail)]));
  return { api, prompt };
}
