// The client shell: Core status (core_info + /v1/health), passkey sign-in on the
// server (opened in the system browser via open_external, https only), and the update
// hook (update_status: honest "not configured" until a release key is set), and
// Save diagnostics (save_diagnostics: the native save dialog opens in Rust; a .tar).
(() => {
  const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
  const $ = (id) => document.getElementById(id);
  const KEY = 'lilith.server';

  async function core() {
    const out = $('core'), dot = $('core-dot');
    try {
      const info = await invoke('core_info');
      if (!info.url) throw new Error(info.error || 'no Core');
      const res = await fetch(info.url + '/v1/health');
      out.textContent = res.ok ? 'ready' : 'health ' + res.status;
      dot.dataset.state = res.ok ? 'ok' : 'bad';
    } catch (e) {
      out.textContent = 'unavailable: ' + e.message;
      dot.dataset.state = 'bad';
    }
  }

  // The server's admin sign-in page for a typed URL, or null when it is not https.
  function signInUrl(raw) {
    try {
      const u = new URL(String(raw).trim());
      if (u.protocol !== 'https:' || u.username || u.password) return null;
      return u.origin + '/admin/';
    } catch {
      return null;
    }
  }

  function signIn() {
    const field = $('server');
    const form = $('signin');
    field.value = localStorage.getItem(KEY) || '';
    form.addEventListener('submit', async (e) => {
      e.preventDefault();
      const url = signInUrl(field.value);
      if (!url) {
        field.error = 'Enter the https address of your Lilith server.';
        return;
      }
      field.error = '';
      localStorage.setItem(KEY, new URL(url).origin);
      try {
        await invoke('open_external', { url });
      } catch (err) {
        field.error = String(err);
      }
    });
  }

  async function update() {
    const out = $('update');
    out.textContent = 'Checking';
    try {
      const s = await invoke('update_status');
      out.textContent = s.configured
        ? 'Version ' + s.currentVersion + ': update checks are on.'
        : 'Version ' + s.currentVersion + ': updates are not configured (no release key yet).';
    } catch (e) {
      out.textContent = 'Update check unavailable: ' + e;
    }
  }

  // Plain words for a typed save error. The native dialog may offer "replace?", but the
  // save only ever writes a NEW file, so an existing target fails `exists`.
  const SAVE_ERRORS = {
    exists: 'A file with that name already exists. Nothing was replaced: save again and pick a new name.',
    denied: 'That folder is not writable. Save again and pick another folder.',
  };
  function saveError(e) {
    const code = (e && e.code) || 'error';
    return SAVE_ERRORS[code] || 'Not saved (' + code + '): ' + ((e && e.detail) || e);
  }

  // The command answers {saved, path} or rejects with {code, detail}.
  async function saveDiagnostics() {
    const out = $('diag'), btn = $('save-diag');
    btn.disabled = true;
    out.textContent = 'Choose where to save the .tar';
    try {
      const r = await invoke('save_diagnostics');
      out.textContent = r.saved ? 'Saved diagnostics .tar to ' + r.path : 'Cancelled: nothing saved.';
    } catch (e) {
      out.textContent = saveError(e);
    } finally {
      btn.disabled = false;
    }
  }

  core();
  signIn();
  update();
  $('recheck').addEventListener('click', update);
  $('save-diag').addEventListener('click', saveDiagnostics);
})();
