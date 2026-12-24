// Pont entre l'interface et le moteur Rust (remplace preload.js d'Electron).
// Dans l'app (Tauri) : chaque fonction appelle une commande Rust ou ecoute un evenement.
// Dans un navigateur (futur site) : pas de moteur, l'interface tourne en mode demo avec les donnees publiques de Riot.
(function () {
  const T = window.__TAURI__;
  const ok = () => {};

  if (!T) {
    // ---- mode site : aucune donnee locale, demo uniquement ----
    const nil = () => Promise.resolve(null);
    const getJson = (u) => fetch(u).then((r) => r.json());
    async function ddragon() {
      try {
        const versions = await getJson('https://ddragon.leagueoflegends.com/api/versions.json');
        const base = `https://ddragon.leagueoflegends.com/cdn/${versions[0]}/data/en_US/`;
        const [runes, it, sm, ch] = await Promise.all(['runesReforged', 'item', 'summoner', 'champion'].map((f) => getJson(base + f + '.json')));
        const itemGold = {}, itemNames = {}, completeItems = [], spellCd = {}, champInfo = {};
        for (const [id, v] of Object.entries(it.data)) {
          itemGold[id] = v.gold && v.gold.total;
          const sr = v.maps && v.maps['11'], buy = v.gold && v.gold.purchasable;
          if (sr && !v.into && buy && v.gold.total >= 2000 && !(v.tags || []).some((t) => /Consumable|Trinket|Jungle/.test(t))) completeItems.push(Number(id));
          if (sr && buy) itemNames[v.name.toLowerCase()] = Number(id);
        }
        for (const [id, v] of Object.entries(sm.data)) spellCd[id] = Array.isArray(v.cooldown) ? v.cooldown[0] : null;
        for (const v of Object.values(ch.data)) champInfo[v.id.toLowerCase()] = { tags: v.tags, a: v.info.attack, m: v.info.magic, k: Number(v.key), n: v.id };
        return { version: versions[0], runes, itemGold, spellCd, completeItems, champInfo, itemNames };
      } catch (e) { return null; }
    }
    window.api = {
      web: true,
      isDemo: () => Promise.resolve(true), demoMode: () => Promise.resolve(/arena/.test(location.hash) ? 'arena' : 'normal'),
      ddragon, augments: () => Promise.resolve({}), collectStatus: nil, ladder: () => Promise.resolve([]), history: () => Promise.resolve([]), draft: nil, owned: () => Promise.resolve([]), importBuild: nil,
      onProfiles: ok, onHotSpell: ok, onPrefs: ok, onCollect: ok, onBuilds: ok, onScroll: ok, onTab: ok, onHudReset: ok, onRec: ok, onHotkey: ok, onGame: ok, onMode: ok, onShortcuts: ok,
      onLobby: ok, onLobbyState: ok, onHistoryUpdated: ok,
      setPrefs: ok, canScroll: ok, dragStart: ok, dragMove: ok, dragEnd: ok, lock: ok, capture: ok, toggleMove: ok, hide: ok, quit: ok,
      saveGame: ok, nextDisplay: ok, resetPos: ok, displayCount: () => Promise.resolve(1), retry: ok, clientLang: nil
    };
    return;
  }

  const invoke = T.core.invoke;
  const call = (cmd, args) => invoke(cmd, args).catch(() => null);
  const send = (cmd, args) => { invoke(cmd, args).catch(ok); };
  const pending = [];
  const on = (ev, cb) => { pending.push(T.event.listen(ev, (e) => cb(e.payload))); };

  window.api = {
    isDemo: () => call('is_demo'),
    demoMode: () => call('demo_mode'),
    ddragon: () => call('ddragon'),
    augments: () => call('augments'),
    collectStatus: () => call('collect_status'),
    ladder: () => call('ladder'),
    history: () => call('history'),
    draft: (a) => call('draft', a),
    owned: () => call('owned'),
    importBuild: (a) => call('import_build', a),
    onProfiles: (cb) => on('profiles', cb),
    onHotSpell: (cb) => on('hotspell', cb),
    onPrefs: (cb) => on('prefs', cb),
    setPrefs: (d) => send('set_prefs', { p: d }),
    onCollect: (cb) => on('collect', cb),
    onBuilds: (cb) => on('builds', cb),
    canScroll: (v) => send('can_scroll', { v: !!v }),
    onScroll: (cb) => on('scroll', cb),
    onTab: (cb) => on('tab', cb),
    onHudReset: (cb) => on('hud-reset', cb),
    onRec: (cb) => on('rec', cb),
    onHotkey: (cb) => on('hotkey', cb),
    onGame: (cb) => on('game', cb),
    onMode: (cb) => on('mode', cb),
    onShortcuts: (cb) => on('shortcuts', cb),
    dragStart: () => send('drag_start'),
    dragMove: (dx, dy) => send('drag_move', { dx, dy }),
    dragEnd: () => send('drag_end'),
    lock: () => send('lock'),
    capture: (v) => send('capture', { on: !!v }),
    toggleMove: () => send('toggle_move_cmd'),
    hide: () => send('hide'),
    onLobby: (cb) => on('lobby', cb),
    onLobbyState: (cb) => on('lobby-state', cb),
    saveGame: (d) => send('save_game', { s: d }),
    onHistoryUpdated: (cb) => on('history-updated', () => cb()),
    nextDisplay: () => send('next_display'),
    displayCount: () => call('display_count'),
    resetPos: () => send('reset_pos'),
    quit: () => send('quit_cmd'),
    // serveur ATMapp injoignable : nouvel essai tout de suite (profils, stats, classement)
    retry: () => send('retry_server'),
    clientLang: () => call('client_lang')
  };

  // Survol pendant que la souris traverse l'overlay : Windows n'envoie plus les mouvements a la fenetre,
  // donc le moteur Rust transmet la position et on rejoue les evenements (infobulles, icones de sorts, F6/F7).
  let hoverEl = null;
  const watched = new Map(); // element -> la souris etait dedans
  const mev = (type, x, y, bubbles, rel) => new MouseEvent(type, { bubbles, cancelable: true, clientX: x, clientY: y, relatedTarget: rel || null });
  function hover(p) {
    if (!watched.size) ['board', 'grip'].forEach((id) => { const el = document.getElementById(id); if (el) watched.set(el, false); });
    const dpr = window.devicePixelRatio || 1;
    const x = p ? p.x / dpr : -1, y = p ? p.y / dpr : -1;
    const el = p ? document.elementFromPoint(x, y) : null;
    if (el !== hoverEl) {
      if (hoverEl) hoverEl.dispatchEvent(mev('mouseout', x, y, true, el));
      if (el) el.dispatchEvent(mev('mouseover', x, y, true, hoverEl));
      hoverEl = el;
    }
    watched.forEach((was, w) => {
      const now = !!(el && w.contains(el));
      if (now !== was) { watched.set(w, now); w.dispatchEvent(mev(now ? 'mouseenter' : 'mouseleave', x, y, false)); }
    });
    if (el) el.dispatchEvent(mev('mousemove', x, y, true));
  }
  on('cursor', hover);

  // Overlay masque (Ctrl+X) : l'interface arrete de redessiner ; au retour, elle se remet a jour d'un coup
  on('visible', (v) => {
    window.__atmHidden = !v;
    if (v && typeof render === 'function' && typeof last !== 'undefined' && last) { lastBoardHtml = ''; lastFeedHtml = ''; lastAdviceHtml = ''; render(last); }
  });

  // Boutons, cases a cocher et listes : quand la souris passe dessus, l'overlay prend le clic (sans voler le focus a League),
  // puis le rend des qu'elle en sort. Le reste de l'overlay laisse passer la souris.
  const CTRL = 'button, input, label, select, textarea, a, [data-a], [data-f]';
  let capUi = false;
  const uiCap = (el) => {
    const want = !!(el && el.closest && el.closest(CTRL));
    if (want !== capUi) { capUi = want; send('capture', { on: want }); }
  };
  on('cursor', (p) => { if (!p) return uiCap(null); const d = window.devicePixelRatio || 1; uiCap(document.elementFromPoint(p.x / d, p.y / d)); });
  document.addEventListener('mousemove', (e) => { if (e.isTrusted) uiCap(e.target); });
  document.documentElement.addEventListener('mouseleave', () => uiCap(null));

  // Le moteur attend que l'interface ecoute avant d'envoyer reglages, raccourcis et mode
  // (DOMContentLoaded : apres renderer.js et extras.js, sans attendre les images du CDN)
  let sent = false;
  const ready = () => { if (!sent) { sent = true; send('ready'); } };
  document.addEventListener('DOMContentLoaded', () => { Promise.all(pending).then(ready, ready); });
  setTimeout(ready, 4000); // filet de securite : la fenetre s'affiche quoi qu'il arrive
})();
