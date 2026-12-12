// Diagnostic : erreurs et etat de l'overlay ecrits dans donnees/atmapp.log
(function () {
  const send = (m) => { try { window.__TAURI__.core.invoke('js_log', { m: String(m).slice(0, 600) }); } catch (_) { /* hors appli */ } };
  window.addEventListener('error', (e) => send(`${e.message} @${(e.filename || '').split('/').pop()}:${e.lineno}`));
  window.addEventListener('unhandledrejection', (e) => send('promesse : ' + (e.reason && e.reason.message || e.reason)));
  const etat = (why) => {
    const w = [...document.querySelectorAll('.hw')].map((e) => { const r = e.getBoundingClientRect(), cs = getComputedStyle(e); return `${e.id}:${cs.display === 'none' ? 'cache' : Math.round(r.left) + ',' + Math.round(r.top) + ' ' + Math.round(r.width) + 'x' + Math.round(r.height)}${e.innerHTML.trim() ? '' : '(vide)'}`; });
    const p = document.getElementById('panel'), pcs = p ? getComputedStyle(p) : null;
    send(`${why} : ${innerWidth}x${innerHeight}, body « ${document.body.className} », panel « ${p ? p.className : '?'} » display=${pcs && pcs.display} opacity=${pcs && pcs.opacity} visibility=${pcs && pcs.visibility} | ${w.join(' ; ')}`);
  };
  let games = 0;
  try {
    window.__TAURI__.event.listen('game', (e) => { games++; const g = e.payload; const r = g && g.gameData ? `mode ${g.gameData.gameMode}, ${Math.round(g.gameData.gameTime)} s, ${(g.allPlayers || []).length} joueurs` : 'aucune partie (vide)'; if (games === 1) send('premieres donnees de partie recues : ' + r); if (games === 8) etat('etat apres 8 mises a jour (' + r + ')'); });
    window.__TAURI__.event.listen('visible', (e) => send('evenement visible = ' + e.payload));
    window.__TAURI__.event.listen('mode', (e) => send('evenement mode = ' + JSON.stringify(e.payload)));
  } catch (_) { /* hors appli */ }
  window.addEventListener('load', () => { setTimeout(() => etat('overlay charge'), 1500); setTimeout(() => etat('etat a 30 s (' + games + ' mises a jour)'), 30000); });
})();
