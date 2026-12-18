// Offline write queue for park Wi-Fi: every day-of write (headcount, check-in, incident) is put
// in IndexedDB first with an idempotency key and this device's client id, then sent in order.
// Sent or duplicate (2xx / 409) -> removed. No connection or 5xx -> kept, flush stops (order
// holds). Any other refusal (403, 422) -> removed and returned in `failed` so the screen says so.
// No IndexedDB (private mode) -> an in-memory store: still works, just not across a reload.
const DB = 'li-dayof';
const uuid = () => globalThis.crypto?.randomUUID?.() ?? `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`;
const done = (req) => new Promise((ok, no) => { req.onsuccess = () => ok(req.result); req.onerror = () => no(req.error); });

/** IndexedDB store: `q` (keyPath key) holds pending writes, `meta` holds the client id. */
export async function idbStore(idb = globalThis.indexedDB) {
  if (!idb) return memStore();
  const open = idb.open(DB, 1);
  open.onupgradeneeded = () => {
    open.result.createObjectStore('q', { keyPath: 'key' });
    open.result.createObjectStore('meta');
  };
  let db;
  try { db = await done(open); } catch { return memStore(); }
  const os = (name, mode = 'readonly') => db.transaction(name, mode).objectStore(name);
  return {
    all: async () => ((await done(os('q').getAll())) || []).sort((a, b) => a.seq - b.seq),
    put: (item) => done(os('q', 'readwrite').put(item)),
    del: (key) => done(os('q', 'readwrite').delete(key)),
    meta: (k) => done(os('meta').get(k)),
    setMeta: (k, v) => done(os('meta', 'readwrite').put(v, k)),
  };
}

export function memStore() {
  const q = new Map();
  const m = new Map();
  return {
    all: async () => [...q.values()].sort((a, b) => a.seq - b.seq),
    put: async (item) => void q.set(item.key, item),
    del: async (key) => void q.delete(key),
    meta: async (k) => m.get(k),
    setMeta: async (k, v) => void m.set(k, v),
  };
}

const offline = (e) => !e?.status || e.kind === 'network' || e.status >= 500;

/** queue(store, api) -> { add(op), flush(), size(), client }. One flush runs at a time. */
export async function queue(store, api) {
  let client = await store.meta('client');
  if (!client) await store.setMeta('client', (client = uuid()));
  let seq = Math.max(0, ...(await store.all()).map((i) => i.seq));
  let running = null;

  async function add({ path, body }) {
    const item = { key: uuid(), seq: ++seq, path, body: { ...body, key: '', client } };
    item.body.key = item.key;
    await store.put(item);
    return item;
  }

  async function drain() {
    const failed = [];
    let sent = 0;
    for (const item of await store.all()) {
      try {
        await api.post(item.path, item.body);
      } catch (e) {
        if (offline(e)) break;
        if (e.status !== 409) failed.push({ item, status: e.status, error: e.body?.error ?? '' });
      }
      await store.del(item.key);
      sent++;
    }
    return { sent, failed, left: (await store.all()).length };
  }

  const flush = () => (running ??= drain().finally(() => (running = null)));
  const size = async () => (await store.all()).length;
  return { add, flush, size, client };
}
