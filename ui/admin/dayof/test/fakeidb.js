// Minimal in-memory IndexedDB (test only): open/upgrade, object stores with get/getAll/put/
// delete, requests that succeed on a microtask. Databases outlive a "reload" (same factory).
const req = (fn) => {
  const r = { onsuccess: null, onerror: null, result: undefined, error: null };
  queueMicrotask(() => {
    try { r.result = fn(); r.onsuccess?.(); } catch (e) { r.error = e; r.onerror?.(); }
  });
  return r;
};

export function fakeIdb() {
  const dbs = new Map();
  return {
    dbs,
    open(name) {
      const r = { onsuccess: null, onerror: null, onupgradeneeded: null, result: null };
      queueMicrotask(() => {
        let fresh = false;
        if (!dbs.has(name)) (dbs.set(name, new Map()), (fresh = true));
        const stores = dbs.get(name);
        r.result = {
          createObjectStore: (s, o = {}) => stores.set(s, { keyPath: o.keyPath, rows: new Map() }),
          transaction: (s) => ({ objectStore: () => {
            const st = stores.get(s);
            return {
              get: (k) => req(() => st.rows.get(k)),
              getAll: () => req(() => [...st.rows.values()].map((v) => structuredClone(v))),
              put: (v, k) => req(() => st.rows.set(st.keyPath ? v[st.keyPath] : k, structuredClone(v))),
              delete: (k) => req(() => void st.rows.delete(k)),
            };
          } }),
        };
        if (fresh) r.onupgradeneeded?.();
        r.onsuccess?.();
      });
      return r;
    },
  };
}
