//! The [`super::ROUTES`] table (split from perms.rs at its line cap).

pub const ROUTES: &str = "\
GET /healthz public:kernel liveness
GET /version public:kernel build info
GET /assets/{file} public:hashed static assets
GET /assets/islands/{*rest} public:island modules (versioned, same-origin)
GET /assets/season/{file} public:active season sheet (hashed, same-origin)
GET /assets/skin/{id}/{*file} public:shipped skin fonts listed by a product pack
GET /brand/{file} public:product icon files named in brand.toml [head]
GET /health public:liveness
GET /account public:portal home page (its entries load signed in)
POST /admin/api/auth/sign-in/begin public:passkey ceremony
POST /admin/api/auth/sign-in/finish public:passkey ceremony
POST /admin/api/auth/sign-out session:own session
POST /admin/api/auth/step-up/begin session:own session
POST /admin/api/auth/step-up/finish session:own session
POST /admin/api/auth/recovery/begin public:recovery code (rate limit)
POST /admin/api/auth/recovery/finish public:recovery code (rate limit)
POST /admin/api/auth/link/begin public:device link token (rate limit)
POST /admin/api/auth/link/finish public:device link token (rate limit)
POST /admin/api/setup/begin public:one-time setup or invite link
POST /admin/api/setup/finish public:one-time setup or invite link
GET /admin/api/nav session:own nav, panels filtered by can_on
PUT /admin/api/nav/landing session:own landing pin
GET /admin/api/panels/{id} session:panel filtered by can_on
GET /admin/api/account/devices session:own devices
PUT /admin/api/account/devices/{id} session:own devices
DELETE /admin/api/account/devices/{id} session:own devices (step-up)
POST /admin/api/account/devices/link session:own devices (step-up)
POST /admin/api/account/devices/add/begin session:own devices (step-up)
POST /admin/api/account/devices/add/finish session:own devices (step-up)
GET /admin/api/account/sessions session:own sessions
DELETE /admin/api/account/sessions/{id} session:own sessions
POST /admin/api/account/recovery session:own recovery codes (step-up)
GET /admin/api/account/ways-in session:own sign-in methods
GET /admin/api/account/portal session:own portal home entries (each perm checked live)
GET /admin/api/auth/sign-up/begin public:member sign-up form fields (404 when off)
POST /admin/api/auth/sign-up/begin public:member sign-up (Anansi, rate limit, 404 when off)
POST /admin/api/auth/sign-up/finish public:member sign-up passkey ceremony (404 when off)
GET /admin/api/account/profile session:own member profile
PUT /admin/api/account/profile session:own member profile
DELETE /admin/api/account session:own account, scrub queued (step-up)
GET /admin/api/settings/sign-up perm:settings.edit
PUT /admin/api/settings/sign-up perm:settings.edit
GET /admin/api/users perm:users.view
PUT /admin/api/users/{id}/role perm:users.manage
POST /admin/api/invites perm:users.invite
GET /admin/api/roles perm:roles.manage
POST /admin/api/roles perm:roles.manage
PUT /admin/api/roles/{name}/perms/{perm} perm:roles.manage
DELETE /admin/api/roles/{name}/perms/{perm} perm:roles.manage
POST /admin/api/fonts perm:settings.edit
GET /fonts/{file} public:uploaded font, served only with its fonts row
GET /admin/api/plugins perm:plugins.manage
PUT /admin/api/plugins/{id} perm:plugins.manage
POST /admin/api/plugins/{id}/toggle perm:plugins.manage
GET /admin/api/plugins/settings perm:plugins.manage
GET /admin/api/plugins/{id}/settings perm:plugins.manage
PUT /admin/api/plugins/{id}/settings perm:plugins.manage
GET /admin/api/packs perm:plugins.manage
POST /admin/api/packs perm:plugins.manage
DELETE /admin/api/packs/{id} perm:plugins.manage
GET /admin/api/skin/settings perm:settings.edit
PUT /admin/api/skin/settings perm:settings.edit
POST /admin/api/skin/derive perm:settings.edit
GET /admin/api/costs perm:settings.edit
GET /admin/api/status perm:settings.edit
GET /admin/api/budgets perm:settings.edit
PUT /admin/api/budgets/{scope} perm:settings.edit
GET /admin/api/held perm:anansi.moderate
POST /admin/api/held/{id}/release perm:anansi.moderate
POST /admin/api/held/{id}/discard-mark perm:anansi.moderate
GET /admin/api/vault/secrets perm:settings.edit
GET /admin/api/vault/secrets/{*name} perm:settings.edit
PUT /admin/api/vault/secrets/{*name} perm:settings.edit
DELETE /admin/api/vault/secrets/{*name} perm:settings.edit
POST /admin/api/vault/test/{*name} perm:settings.edit
POST /admin/api/vault/export session:live role owner, CSRF + step-up, no agent token (feature vault-export; 404 when off)
GET /admin public:shell page (no-space users get the denied page)
GET /admin/ public:shell page (no-space users get the denied page)
GET /admin/setup public:setup page
GET /admin/hearth public:Hearth wizard page (its API needs the per-boot token; 404s after an owner)
GET /admin/link public:device link page
GET /admin/add-device public:add device page
GET /admin/recover public:recovery page
GET /admin/assets/{file} public:shell assets
GET /admin/assets/chunks/{file} public:shell lazy panel chunks (hashed, same-origin)
GET /skin/choice public:visitor skin choice (cookie or own account)
PUT /skin/choice public:visitor skin choice (cookie or own account)
GET /skin/{file} public:site DIY stylesheet
GET /sitemap.xml public:site sitemap (listed content only)
GET /rss.xml public:site feed (published articles)
GET /llms.txt public:site page index for language models
GET /humans.txt public:site credits
GET /robots.txt public:crawler rules + sitemap pointer
GET /.well-known/security.txt public:security contact from settings (404 without one)
GET /admin/api/site/settings perm:settings.edit
PUT /admin/api/site/settings perm:settings.edit
POST /admin/api/site/settings/indexnow/rotate perm:settings.edit
GET /admin/api/search session:live perm per kind (content.view, community.moderate)
POST /admin/api/search/rebuild perm:settings.edit
GET /admin/api/seasons perm:settings.edit
PUT /admin/api/seasons perm:settings.edit
GET /admin/api/pages perm:content.edit
POST /admin/api/pages perm:content.edit
GET /admin/api/pages/{id} perm:content.edit
PUT /admin/api/pages/{id}/blocks perm:content.edit
PUT /admin/api/pages/{id}/meta perm:content.edit
POST /admin/api/pages/{id}/status perm:content.publish
GET /admin/api/pages/{id}/history perm:content.edit
POST /admin/api/pages/{id}/restore perm:content.edit
GET /admin/api/pages/{id}/preview perm:content.edit
GET /admin/api/pages/{id}/post perm:content.edit
PUT /admin/api/pages/{id}/post perm:content.edit
GET /admin/api/tickets session:live perm tickets.view (plugin; 404 when off)
GET /admin/api/tickets/{id} session:live perm tickets.view (plugin; 404 when off)
GET /admin/api/tickets/{id}/shots/{shot} session:live perm tickets.view (plugin; 404 when off)
POST /admin/api/tickets/{id}/comments session:live perm tickets.view (plugin; 404 when off)
POST /admin/api/tickets/{id}/status session:live perm tickets.triage (plugin; 404 when off)
POST /admin/api/tickets/{id}/hide session:live perm tickets.triage (plugin; 404 when off)
GET /admin/api/releases session:live perm releases.manage (plugin; 404 when off)
POST /admin/api/releases/publish session:live perm releases.manage, CSRF + step-up (plugin; 404 when off)
POST /admin/api/releases/point session:live perm releases.manage, CSRF + step-up (plugin; 404 when off)
POST /admin/api/releases/rollback session:live perm releases.manage, CSRF + step-up (plugin; 404 when off)
POST /admin/api/releases/codes session:live perm releases.manage, CSRF + step-up (plugin; 404 when off)
POST /admin/api/releases/codes/{fp}/revoke session:live perm releases.manage, CSRF (plugin; 404 when off)
POST /admin/api/genart/local session:live perm genart.use, CSRF (plugin; 404 when off)
POST /admin/api/genart/generate session:live perm genart.use, CSRF (plugin; 404 when off)
GET /dantalion/listen session:live perm dantalion.view (plugin; 404 when off)
GET /dantalion/media/{name} session:live perm dantalion.view (plugin; 404 when off)
GET /dantalion/listen.css public:Listen page layout (tokens only)
GET /vendor/kit/{name} public:kit bundle (hashed, same-origin)
GET /vendor/vizeiux/{*path} public:vendored Vizeiux lite (manifest-listed files only)
GET /build session:live perm settings.edit (404 to others while the price book is unapproved)
GET /build.css public:edition card layout (tokens only)
GET /downloads public:Hermes downloads page (says not open while the rollout switch is off)
GET /downloads/style.css public:downloads page layout (tokens only)
GET /downloads/release-keys.pub public:release public keys for checking a download (404 while switch off)
GET /downloads/{channel}/{file} public:signed manifest + sig, allowlisted names (404 while switch off)
GET /admin/api/downloads perm:settings.edit
PUT /admin/api/downloads perm:settings.edit
GET /admin/api/downloads/releases/{channel} perm:settings.edit
POST /admin/api/downloads/releases/{channel} perm:settings.edit
POST /admin/api/downloads/releases/{channel}/rollback perm:settings.edit
GET /admin/a2p session:live perm sms.manage (plugin; 404 when off)
POST /admin/a2p/approve session:live perm sms.manage, CSRF field + step-up (plugin; 404 when off)
POST /admin/a2p/run session:live perm sms.manage, CSRF field + step-up (plugin; 404 when off)
GET /admin/a2p/style.css public:A2P wizard layout (tokens only; 404 when sms off)
";
