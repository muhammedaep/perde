// YouTube sayfasına, sayfanın kendi betiklerinden ayrı bir dünyada eklenir.
// Oynatma sayfasında yalnız oynatıcı kalır ve pencereyi doldurur; diğer sayfalar olduğu gibi durur.
(() => {
  if (window.top !== window) return;
  // İletiler düz metindir: "tür değer değer".
  const post = (...m) => window.webkit?.messageHandlers?.perde?.postMessage(m.join(" "));
  if (!/(^|\.)youtube\.com$/.test(location.hostname)) { post("mode", 0); return; }
  // Betik, kök öğe daha oluşmadan çalışabilir; bu yüzden saklanmaz, her seferinde okunur.
  const root = () => document.documentElement;

  const css = new CSSStyleSheet();
  css.replaceSync(`
    html.perde, html.perde body { overflow: hidden !important; background: #000 !important; }
    html.perde .perde-yol { display: block !important; position: static !important; transform: none !important; filter: none !important; perspective: none !important; contain: none !important;
      container-type: normal !important; will-change: auto !important; clip-path: none !important; overflow: visible !important; opacity: 1 !important; margin: 0 !important; padding: 0 !important; min-width: 0 !important; }
    html.perde .perde-yol > :not(.perde-yol, #movie_player, #perde-cubuk) { display: none !important; }
    html.perde #movie_player { position: fixed !important; inset: 0 !important; width: 100vw !important; height: 100vh !important; border-radius: 0 !important; z-index: 1 !important; background: #000 !important; }
    html.perde #movie_player .html5-video-container { width: 100% !important; height: 100% !important; }
    html.perde #movie_player video { width: 100% !important; height: 100% !important; left: 0 !important; top: 0 !important; margin: 0 !important; object-fit: contain !important; transform: none !important; border-radius: 0 !important; }
    /* Pencere çekilirken yalnız video ölçeklenir; denetimler bırakınca yeniden yerleşir. */
    html.perde-cek #movie_player > :not(.html5-video-container) { visibility: hidden !important; }
    html.perde-cek #perde-cubuk { opacity: 0 !important; }
    #perde-cubuk { display: none; }
    html.perde #perde-cubuk { display: flex; position: fixed; z-index: 2; inset: 0 0 auto 0; gap: 6px; padding: 8px; opacity: 0; pointer-events: none; transition: opacity .15s; }
    html.perde.perde-ac #perde-cubuk { opacity: 1; }
    html.perde.perde-ac #perde-cubuk button { pointer-events: auto; }
    #perde-cubuk button { width: 28px; height: 28px; padding: 0; border: 0; border-radius: 50%; display: grid; place-items: center; color: #fff; background: rgba(0, 0, 0, .55); cursor: pointer; }
    #perde-cubuk button:hover { background: rgba(0, 0, 0, .8); }
    #perde-cubuk button[aria-pressed="true"] { background: #fff; color: #111; }
    #perde-cubuk button:first-child { margin-right: auto; }
    #perde-cubuk svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  `);
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, css];

  // YouTube innerHTML'i Trusted Types ile kapatır; düğmeler tek tek kurulur.
  const SVG = "http://www.w3.org/2000/svg";
  const button = (title, d, act) => {
    const b = document.createElement("button");
    b.type = "button"; b.title = title; b.setAttribute("aria-label", title);
    const s = document.createElementNS(SVG, "svg"); s.setAttribute("viewBox", "0 0 24 24");
    const p = document.createElementNS(SVG, "path"); p.setAttribute("d", d);
    s.append(p); b.append(s);
    b.addEventListener("click", (e) => { e.stopPropagation(); post(act); b.blur(); });
    return b;
  };
  const bar = document.createElement("div");
  bar.id = "perde-cubuk";
  const pin = button("Hep üstte (⌘T)", "M12 17v5M8 3h8l-1 7 3 4H6l3-4z", "pin");
  bar.append(button("Kapat (⌘W)", "M5 5l14 14M19 5L5 19", "close"), button("YouTube'a dön (⌘B)", "M4 5h16v14H4zM4 9h16", "browse"), pin);

  let on = false, path = [], video = null, sent = "";
  const watching = () => location.pathname === "/watch" && new URLSearchParams(location.search).has("v");

  // Reklamın oranı pencereyi oynatmasın; reklam bitince asıl videonunki gelir.
  const ratio = () => {
    const player = document.getElementById("movie_player");
    if (!on || !video?.videoWidth || player?.classList.contains("ad-showing")) return;
    const key = `${video.videoWidth}x${video.videoHeight}`;
    if (key === sent) return;
    sent = key;
    post("ratio", video.videoWidth, video.videoHeight);
  };
  const relayout = () => window.dispatchEvent(new Event("resize"));

  const enter = (player) => {
    const now = [];
    for (let e = player.parentElement; e && e !== root(); e = e.parentElement) now.push(e);
    if (now.length !== path.length || now.some((e, i) => e !== path[i] || !e.classList.contains("perde-yol"))) {
      path.forEach((e) => e.classList.remove("perde-yol"));
      now.forEach((e) => e.classList.add("perde-yol"));
      path = now;
    }
    if (bar.parentElement !== document.body) document.body.append(bar);
    if (!on) {
      on = true; sent = "";
      root().classList.add("perde");
      window.scrollTo(0, 0);
      post("mode", 1);
      relayout();
    }
    const v = player.querySelector("video");
    if (v && v !== video) {
      video = v;
      for (const n of ["loadedmetadata", "resize", "playing"]) v.addEventListener(n, ratio);
    }
    root().classList.toggle("perde-ac", !player.classList.contains("ytp-autohide"));
    ratio();
  };
  const leave = () => {
    if (!on) return;
    on = false; sent = "";
    path.forEach((e) => e.classList.remove("perde-yol"));
    path = [];
    root().classList.remove("perde", "perde-ac");
    post("mode", 0);
    relayout();
  };

  const sync = () => {
    // Shorts'un ayrı oynatıcısı var; aynı video normal sayfada açılınca tek yol yeter.
    const short = location.pathname.match(/^\/shorts\/([\w-]{11})/);
    if (short) { location.replace(`/watch?v=${short[1]}`); return; }
    const player = watching() && document.getElementById("movie_player");
    if (player && document.body) enter(player); else if (!watching()) leave();
  };
  let queued = false;
  const queue = () => { if (!queued) { queued = true; requestAnimationFrame(() => { queued = false; sync(); }); } };
  new MutationObserver(queue).observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ["class"] });
  for (const n of ["yt-navigate-finish", "yt-page-data-updated", "popstate"]) window.addEventListener(n, queue, true);
  setInterval(sync, 1000);
  sync();

  // Çekme sırasında sayfanın pahalı yeniden yerleşimi bekletilir.
  let live = false;
  window.addEventListener("resize", (e) => { if (live) e.stopImmediatePropagation(); }, true);
  // Görüntünün üstünden pencere taşınabilir; düğmelerin ve menülerin üstünden taşınamaz.
  window.addEventListener("mousedown", (e) => {
    const t = e.target instanceof Element ? e.target : null;
    const busy = t?.closest("button, a, input, textarea, [role=slider], [role=menu], [role=dialog], .ytp-chrome-bottom, .ytp-popup, .ytp-chrome-top-buttons, #perde-cubuk");
    if (on && e.button === 0 && t && !busy) post("drag");
  }, true);

  window.perde = {
    live(v) { live = v; root().classList.toggle("perde-cek", v); if (!v) relayout(); },
    pinned(v) { pin.setAttribute("aria-pressed", String(v)); },
  };
  post("ready");
  if (!watching() && !location.pathname.startsWith("/shorts/")) post("mode", 0);
})();
