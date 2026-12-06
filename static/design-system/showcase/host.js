// Runs the Dodai showcase in the page: the server build answers `GET /view` and `POST /act`;
// here the same answers come from the WebAssembly module, by wrapping `fetch`.
(async () => {
  const dir = new URL('.', document.currentScript.src).href;
  const { instance } = await WebAssembly.instantiateStreaming(fetch(dir + 'showcase.wasm'));
  const x = instance.exports;
  const dec = new TextDecoder(), enc = new TextEncoder();
  const clock = () => x.set_clock(Date.now() / 1000, -new Date().getTimezoneOffset());
  const out = () => dec.decode(new Uint8Array(x.memory.buffer, x.out_ptr(), x.out_len()));
  const copy = () => dec.decode(new Uint8Array(x.memory.buffer, x.copy_ptr(), x.copy_len()));

  // Shader pictures were rendered beforehand (see gen): `chain` or `preset` names the file.
  const picture = (q) => {
    const p = new URLSearchParams(q);
    return dir + 'shaders/' + (p.get('preset') || p.get('chain').split(',')[0]) + '.jpg';
  };

  // A shader `<img>` becomes its looping video, in the HTML itself so a redraw does not flash.
  const shaders = (html) => html.replace(/<img src="\/shader\?[^>]*data-q="([^"]*)"([^>]*)>/g, (_, q, rest) => {
    const f = picture(q);
    return `<video src="${f.replace(".jpg", ".mp4")}" poster="${f}" autoplay loop muted playsinline data-q="${q}" ${rest}></video>`;
  });

  const real = window.fetch.bind(window);
  window.fetch = async (url, init) => {
    const u = String(url);
    if (u === '/view') { clock(); x.view(); return new Response(shaders(out()), { headers: { 'Content-Type': 'text/html' } }); }
    if (u.startsWith('/act')) {
      clock();
      const a = enc.encode(init.body), p = x.alloc(a.length);
      new Uint8Array(x.memory.buffer, p, a.length).set(a);
      x.act(p, a.length, u.includes('part=side') ? 1 : 0);
      x.dealloc(p, a.length);
      const c = copy();
      return new Response(shaders(out()), { headers: c ? { 'X-Copy': encodeURIComponent(c) } : {} });
    }
    return real(url, init);
  };


  // A redraw swaps the whole page: a playing video is kept and put back in the new page, so it
  // neither restarts nor flashes.
  const kept = new Map();
  const keep = new MutationObserver(() => {
    keep.disconnect();
    document.querySelectorAll("video[data-q]").forEach((v) => {
      const old = kept.get(v.dataset.q);
      if (old && old !== v) { v.replaceWith(old); old.play().catch(() => {}); } else kept.set(v.dataset.q, v);
    });
    keep.observe(document.body, { childList: true, subtree: true });
  });
  clock(); x.view();
  document.body.innerHTML = shaders(out());
  keep.observe(document.body, { childList: true, subtree: true });
  // The keyboard and overlay scripts of the topcoat page (Tabs, Menu, List, Tree, Escape, focus trap...).
  const keys = document.createElement('script');
  keys.textContent = dec.decode(new Uint8Array(x.memory.buffer, x.scripts_ptr(), x.scripts_len()));
  document.body.append(keys);
  const s = document.createElement('script');
  s.src = dir + 'app.js';
  document.body.append(s);
})();
