// SkinStore: the injected save/publish seam. The builder only ever calls these methods,
// so server wiring (U3-03 admin shell) can drop in later without touching the editor.
//
// interface SkinStore {
//   saveDraft(id: string, pack: Uint8Array): Promise<{ id, rev }>   // new revision, never overwrites
//   publish(id: string, rev: number): Promise<{ id, rev }>          // marks a saved revision live
//   load(id: string, rev?: number): Promise<Uint8Array | null>      // latest draft when rev omitted
//   list(): Promise<Array<{ id, revs: number, published: number | null }>>
// }

/** In-memory SkinStore: append-only revisions per skin id; nothing persists. */
export function memoryStore() {
  const skins = new Map();
  const get = (id) => skins.get(id) ?? skins.set(id, { revs: [], published: null }).get(id);
  return {
    async saveDraft(id, pack) {
      if (!(pack instanceof Uint8Array)) throw new TypeError('pack must be bytes');
      const s = get(id);
      s.revs.push(pack.slice());
      return { id, rev: s.revs.length };
    },
    async publish(id, rev) {
      const s = skins.get(id);
      if (!s || !s.revs[rev - 1]) throw new Error(`no draft ${id}@${rev}`);
      s.published = rev;
      return { id, rev };
    },
    async load(id, rev) {
      const s = skins.get(id);
      const r = s?.revs[(rev ?? s.revs.length) - 1];
      return r ? r.slice() : null;
    },
    async list() {
      return [...skins].map(([id, s]) => ({ id, revs: s.revs.length, published: s.published }));
    },
  };
}
