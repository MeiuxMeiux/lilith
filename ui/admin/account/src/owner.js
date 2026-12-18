// Co-owner helpers for the account panel (lilithd people_owner.rs). Owner invites ride
// POST /admin/api/invites with role "owner" (live owner, fresh step-up, 24 h fixed, one
// use, redeemed only with a passkey). Removing another owner is delayed 24 h:
//   GET    /admin/api/users/{id}/owner-removal  -> { pending: {id, by, to_role, due_ms} | null }
//   POST   /admin/api/users/{id}/owner-removal  { to_role } -> 202 { pending } | 200 { done }
//   DELETE /admin/api/users/{id}/owner-removal  (the target or the starter)
import { DAY, reason as base } from './account.js';

export const OWNER = 'owner';
export const removalUrl = (id) => `/admin/api/users/${encodeURIComponent(id)}/owner-removal`;

export const OWNER_REASONS = {
  owner_invite: 'Only an owner can invite another owner.',
  owner_invite_cap: 'At most 3 owner invites a day. Try again tomorrow.',
  removal_pending: 'A removal for this owner is already waiting.',
  removal_not_due: 'The 24 hour wait is not over yet.',
  not_another_owner: 'That person is no longer an owner.',
  owner_removal_required: 'Another owner is removed with a 24 hour notice, not a role change.',
  last_owner: 'The last owner cannot be removed.',
};
const BY_STATUS = {
  invite: { 403: 'owner_invite', 429: 'owner_invite_cap' },
  start: { 409: 'removal_not_due', 403: 'forbidden' },
  cancel: { 403: 'forbidden', 404: 'unknown' },
};

/** Plain-language reason for a failed owner action (falls back to the account reasons). */
export function ownerReason(err, action) {
  const code = err?.code ?? BY_STATUS[action]?.[err?.status];
  return OWNER_REASONS[code] ?? base(err, action);
}

/** Owners first; otherwise the server's order (the sort is stable). */
export const ownersFirst = (users) =>
  [...users].sort((a, b) => Number(b.role === OWNER) - Number(a.role === OWNER));

/** An owner may also invite a co-owner: owner leads the offer, only for a live owner. */
export const inviteOffer = (roles, me, assignable) => {
  const rest = assignable(roles, me);
  return me?.role === OWNER && roles.some((r) => r.name === OWNER) ? [{ name: OWNER }, ...rest] : rest;
};

/** Owner invites have a fixed 24 h life on the server; send exactly that. */
export const OWNER_TTL = DAY;

export function owners(api) {
  return {
    removal: async (id) => (await api.get(removalUrl(id)))?.pending ?? null,
    start: (id, to_role = 'admin') => api.post(removalUrl(id), { to_role }),
    cancel: (id) => api.del(removalUrl(id)),
  };
}
