/**
 * Serializes outline sends so two never overlap and the latest state always goes last.
 */
export function createPaperSender(
  send: () => Promise<void>,
  onError: (error: unknown) => void,
): () => Promise<boolean> {
  let inflight: Promise<boolean> | null = null;
  let stale = false;

  return function schedule(): Promise<boolean> {
    stale = true;
    inflight ??= (async () => {
      let ok = true;
      try {
        while (stale) {
          stale = false;
          await send();
        }
      } catch (error: unknown) {
        ok = false;
        onError(error);
      } finally {
        inflight = null;
      }
      return ok;
    })();
    return inflight;
  };
}

/**
 * Watches for `devicePixelRatio` changes. Another monitor may have a different scale without
 * changing CSS size, so `resize` alone misses it.
 */
export function watchScale(onChange: () => void): () => void {
  let active = true;
  let media: MediaQueryList | null = null;

  const handleChange = () => {
    if (!active) return;
    onChange();
    listen();
  };

  const listen = () => {
    if (!active || typeof window.matchMedia !== 'function') return;
    const query = `(resolution: ${String(window.devicePixelRatio)}dppx)`;
    const current = window.matchMedia(query);
    media = current;
    current.addEventListener('change', handleChange, { once: true });
  };

  listen();
  return () => {
    active = false;
    media?.removeEventListener('change', handleChange);
  };
}
