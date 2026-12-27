// Mengambil skrip yang didaftarkan sebagai teks (bukan berkas) dari ekstensinya, lalu menjalankannya.
(() => {
  if (globalThis.__genniumKode) return;
  Object.defineProperty(globalThis, '__genniumKode', { value: true });
  const at = (when, f) => {
    if (when === 'document_start' || document.readyState === 'complete') return f();
    if (when === 'document_end') return document.readyState === 'loading' ? document.addEventListener('DOMContentLoaded', f, { once: true }) : f();
    addEventListener('load', f, { once: true });
  };
  const p = chrome.runtime.connect({ name: 'gennium-skrip' });
  p.onMessage.addListener(m => {
    if (!m?.genniumSkrip) return;
    p.disconnect();
    for (const s of m.genniumSkrip) at(s.runAt, () => s.code.forEach(c => __genniumSkrip.run(s.main, c)));
  });
})();
