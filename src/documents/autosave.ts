// A slow write must finish before a later edit, switch or close is acknowledged.
export function createAutosave(
  write: () => Promise<void>,
  onError: (cause: unknown) => void,
  changed: (dirty: boolean) => void,
  delay = 450,
) {
  let revision = 0,
    saved = 0,
    chain: Promise<void> = Promise.resolve(),
    timer: ReturnType<typeof setTimeout>;
  function flush() {
    clearTimeout(timer);
    chain = chain
      .catch(() => {})
      .then(async () => {
        while (saved !== revision) {
          const r = revision;
          await write();
          saved = r;
        }
        changed(false);
      });
    return chain;
  }
  function touch() {
    revision++;
    changed(true);
    clearTimeout(timer);
    timer = setTimeout(() => void flush().catch(onError), delay);
  }
  return { touch, flush, dispose: () => clearTimeout(timer) };
}
