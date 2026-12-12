// Read the real IndexedDB records independently of the game's library.
export function saves(send) {
  const run = async body => {
    const { result } = await send('Runtime.evaluate', { awaitPromise: true, returnByValue: true, expression: `
      (async () => {
        const get = request => new Promise((resolve, reject) => {
          request.onsuccess = () => resolve(request.result);
          request.onerror = () => reject(request.error);
        });
        const db = await get(indexedDB.open('roadwright'));
        const tx = db.transaction(['towns', 'meta', 'pending'], 'readwrite');
        const towns = tx.objectStore('towns');
        const meta = tx.objectStore('meta');
        try { ${body} } finally { db.close(); }
      })()` });
    if (result.exceptionDetails) throw Error(result.exceptionDetails.exception.description);
    return result.result.value;
  };
  const all = () => run(`
    const active = await get(meta.get('active'));
    const files = { 'roadwright.active': active };
    for (const save of await get(towns.getAll())) {
      const { map, camera, people, name, key } = save;
      let bytes = save.game;
      if (save.gzip) bytes = new Uint8Array(await new Response(new Response(bytes).body
        .pipeThrough(new DecompressionStream('gzip'))).arrayBuffer());
      files[key] = save.raw ?? JSON.stringify({ map, camera, people, name: name || undefined, game: bytes.toBase64() });
    }
    return files;`);
  const read = async (key = 'roadwright.town') => (await all())[key] ?? null;
  const clear = () => run("towns.clear(); meta.clear(); tx.objectStore('pending').clear()");
  return { run, read, all, clear };
}

export const full = `window.originalPut = IDBObjectStore.prototype.put;
  IDBObjectStore.prototype.put = function() { throw new DOMException('Full', 'QuotaExceededError'); }`;
export const restore = 'IDBObjectStore.prototype.put = window.originalPut';
