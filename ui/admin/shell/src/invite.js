// Invite redemption (OH-39): /admin/invite#<token>. The token travels only in the begin
// POST body; the finish saves the passkey and answers a signed-in session ({ok, csrf}).
// Passkey only. Routes: apps/lilithd wire/invite_redeem.rs.
import { ApiError } from './api.js';
import { ceremony, ERRORS, plainError } from './auth.js';

export const INVITE_URLS = {
  begin: '/admin/api/invites/redeem/begin',
  finish: '/admin/api/invites/redeem/finish',
};

export const INVITE_ERRORS = {
  no_invite: 'This page needs the whole invite link, including the part after #. Ask the person who invited you to send it again.',
  invite_unknown: 'This invite link is not valid. Ask the person who invited you for a new one.',
  invite_used: 'This invite was already used. Each invite works once. Ask for a new one if it was not you.',
  invite_expired: 'This invite has expired. Ask the person who invited you for a new one.',
  invite_refused: 'This invite can no longer be used: the person who sent it lost the right to. Ask for a new one.',
  bad_name: 'Enter your name (up to 128 characters).',
};

const BY_STATUS = { 404: 'invite_unknown', 409: 'invite_used', 410: 'invite_expired', 403: 'invite_refused' };

/** Any invite failure -> one plain sentence. */
export function inviteError(e) {
  if (e instanceof ApiError && e.kind !== 'network') {
    if (BY_STATUS[e.status]) return INVITE_ERRORS[BY_STATUS[e.status]];
    if (e.status === 400 && e.body?.error === 'bad_name') return INVITE_ERRORS.bad_name;
    if (e.status === 400) return ERRORS.passkey_refused;
  }
  return plainError(e);
}

/** Redeem: begin {token, name}, create the passkey, finish. Resolves the finish body. */
export const runInvite = (post, token, name, label, creds = globalThis.navigator?.credentials) =>
  ceremony(post, post(INVITE_URLS.begin, { token, name }), INVITE_URLS.finish, label, creds);
