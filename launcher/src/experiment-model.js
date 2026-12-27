// Catalog entries are per game. Returning to Stable is local, even if a release
// has been withdrawn or the network is down.
export function experimentView({ active, choices }, tag) {
  const choice = choices.find((c) => c.tag === tag);
  const canSwitch = tag === '' ? !!active : !!choice && !choice.reason && tag !== active?.tag;
  return { choice, canSwitch };
}

// Share one in-flight check across Overview and Versions. A failed check can be
// retried immediately, and a manual refresh bypasses the cached result.
export function catalogReader(fetchCatalog, now = Date.now) {
  const cache = new Map();
  return (game, refresh = false) => {
    const old = cache.get(game);
    if (old && (!old.done || (!refresh && old.expires > now()))) return old.promise;
    const item = {};
    item.promise = Promise.resolve().then(() => fetchCatalog(game)).then((catalog) => {
      item.done = true;
      item.expires = now() + (catalog.error ? 30000 : 300000);
      return catalog;
    }, (error) => {
      cache.delete(game);
      throw error;
    });
    cache.set(game, item);
    return item.promise;
  };
}
