// En jeu : ecart d'or + probabilite de victoire, notifications (trinket, objet de support, full clear).
// Historique : tableau des scores complet de chaque partie (note /100, MVP / ACE, stats avancees).

// ---------------------------------------------------------------- ecart d'or et probabilite de victoire
let wpSamples = [], wpLastT = -1, lastWpHtml = '';
function teamOfName(game) {
  const m = {};
  (game.allPlayers || []).forEach((p) => { [p.riotIdGameName, p.summonerName, (p.summonerName || '').split('#')[0], p.championName].forEach((n) => { if (n) m[n] = p.team; }); });
  return m;
}
/** Estimation (pas une prediction exacte) : or en objets, tours, dragons, inhibiteurs, Baron et Ancien actifs. */
function winProb(game, myTeam, t) {
  const ps = game.allPlayers || [];
  const gold = (tm) => ps.filter((p) => p.team === tm).reduce((n, p) => n + itemValue(p), 0);
  const foe = myTeam === 'ORDER' ? 'CHAOS' : 'ORDER';
  const gd = gold(myTeam) - gold(foe);
  const ev = (game.events && game.events.Events) || [];
  const who = teamOfName(game);
  const ownerOf = (id) => (/_T1_/.test(id || '') ? 'ORDER' : /_T2_/.test(id || '') ? 'CHAOS' : '');
  let tw = 0, dr = 0, inh = 0, baron = 0, elder = 0;
  ev.forEach((e) => {
    const sign = (tm) => (tm === myTeam ? 1 : tm === foe ? -1 : 0);
    if (e.EventName === 'TurretKilled') tw -= sign(ownerOf(e.TurretKilled));
    else if (e.EventName === 'InhibKilled') { if (t - e.EventTime < 300) inh -= sign(ownerOf(e.InhibKilled)); }
    else if (e.EventName === 'DragonKill') { const s = sign(who[e.KillerName]); if (e.DragonType === 'Elder') { if (t - e.EventTime < 150) elder += s; } else dr += s; }
    else if (e.EventName === 'BaronKill') { if (t - e.EventTime < 180) baron += sign(who[e.KillerName]); }
  });
  const z = 0.32 * (gd / 1000) + 0.16 * tw + 0.2 * dr + 0.45 * inh + 0.85 * baron + 1.3 * elder;
  const p = Math.round(Math.min(97, Math.max(3, 100 / (1 + Math.exp(-z)))));
  return { gd, p };
}
function renderWinProb(game, myP, gt) {
  const el = document.getElementById('wp');
  const gm = (game && game.gameData && game.gameData.gameMode) || '';
  const two = game && new Set((game.allPlayers || []).map((p) => p.team)).size === 2;
  if (!el || !game || !myP || !two || !featOn('winprob') || /CHERRY|TUTORIAL/.test(gm)) { if (lastWpHtml) { el.innerHTML = ''; lastWpHtml = ''; } return; }
  if (gt < wpLastT - 5) wpSamples = []; // nouvelle partie
  wpLastT = gt;
  const { gd } = winProb(game, myP.team, gt);
  const last = wpSamples[wpSamples.length - 1];
  if (!last || gt - last[0] >= 10) { wpSamples.push([gt, gd]); if (wpSamples.length > 400) wpSamples.shift(); }
  // courbe de l'ecart d'or (au-dessus de la ligne : ton equipe devant)
  const W = 140, H = 30, n = wpSamples.length, mx = Math.max(1500, ...wpSamples.map((s) => Math.abs(s[1])));
  const pts = wpSamples.map((s, i) => `${n > 1 ? ((i / (n - 1)) * W).toFixed(1) : 0},${(H / 2 - (s[1] / mx) * (H / 2 - 2)).toFixed(1)}`).join(' ');
  const h = `<div class="wp"><div class="wp-g"><small>${t('Écart d\'or', 'Gold lead')}</small><b class="${gd >= 0 ? 'pos' : 'neg'}">${gd >= 0 ? '+' : '−'}${fmtK(Math.abs(gd))}</b></div>
    <svg class="wp-s" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none"><line x1="0" y1="${H / 2}" x2="${W}" y2="${H / 2}"/>${n > 1 ? `<polyline points="${pts}"/>` : ''}</svg></div>`; // pas d'estimation de victoire en jeu (regles Riot : rien qui oriente les decisions pendant la partie)
  if (h !== lastWpHtml) { el.innerHTML = h; lastWpHtml = h; }
}

// ---------------------------------------------------------------- notifications
const noteShown = new Set();
let noteGameT = -1;
function notes(game, myP, gt) {
  if (!featOn('notifs') || !myP) return;
  if (gt < noteGameT - 5) noteShown.clear(); // nouvelle partie
  noteGameT = gt;
  const gm = (game.gameData && game.gameData.gameMode) || '';
  if (!/CLASSIC|SWIFTPLAY|PRACTICETOOL/.test(gm)) return;
  const items = new Set((myP.items || []).map((i) => i.itemID));
  const lvl = myP.level || 1;
  const pos = (myP.position || '').toUpperCase();
  const once = (k, txt, cls) => { if (!noteShown.has(k)) { noteShown.add(k); pushAlert(txt, cls || ''); } };
  // trinket : jungle et support passent a l'Objectif optique tot, les autres vers le niveau 9
  if (items.has(3340) && ((pos === 'JUNGLE' || pos === 'UTILITY') ? lvl >= 6 : lvl >= 9)) once('trinket', t('Trinket : passe à l\'Objectif optique (balise rouge) pour nettoyer la vision adverse', 'Trinket: swap to Oracle Lens (red trinket) to clear enemy vision'));
  // objet de support : quete terminee, l'amelioration se choisit dans la boutique
  if (items.has(3867)) once('support', t('Objet de support prêt : choisis ton amélioration dans la boutique', 'Support item ready: pick your upgrade in the shop'));
  // jungle : heure du niveau 4 (fin du premier tour de jungle en general)
  if (pos === 'JUNGLE' && lvl >= 4 && gt < 420) once('clear', t(`Full clear : niveau 4 atteint à ${fmtMS(gt)}`, `Full clear: level 4 reached at ${fmtMS(gt)}`));
}

function plusOnGame(game, me, myP, t) {
  renderWinProb(game, myP, t);
  notes(game, myP, t);
}

// ---------------------------------------------------------------- tableau des scores (historique)
const POS_FR = { TOP: 'top', JUNGLE: 'jungle', MIDDLE: 'mid', BOTTOM: 'ADC', UTILITY: 'support' };
function scoreboardHtml(r) {
  const ps = r.players || [];
  if (!ps.length) return `<p class="muted">${t('Le tableau des scores est disponible pour les parties jouées depuis cette version.', 'The scoreboard is available for games played since this version.')}</p>`;
  const teams = [...new Set(ps.map((p) => p.team))];
  const maxDm = Math.max(1, ...ps.map((p) => p.dm || 0));
  const ranked = ps.slice().sort((a, b) => b.score - a.score);
  const place = (p) => ranked.indexOf(p) + 1;
  return teams.map((tm) => {
    const tp = ps.filter((p) => p.team === tm);
    const win = tp[0] && tp[0].win;
    const kills = tp.reduce((n, p) => n + (p.k || 0), 0);
    return `<div class="sb-team"><div class="sb-h ${win ? 'pos' : 'neg'}">${win ? t('Victoire', 'Victory') : t('Défaite', 'Defeat')} <small>${tm === 100 ? t('côté bleu', 'blue side') : tm === 200 ? t('côté rouge', 'red side') : ''} · ${kills} kills</small></div>
      ${tp.map((p) => `<div class="sb-r${p.puuid === r.me ? ' me' : ''}">
        <span class="sb-pl ${p.mvp ? 'mvp' : p.ace ? 'ace' : ''}">${p.mvp ? 'MVP' : p.ace ? 'ACE' : place(p) + t(place(p) === 1 ? 'er' : 'e', ['', 'st', 'nd', 'rd'][place(p)] || 'th')}</span>
        <span class="sb-c"><img src="${CDN}${ver}/img/champion/${esc(p.c)}.png" alt=""><i>${p.lvl || ''}</i></span>
        <span class="sb-n"><b>${esc(p.name || '?')}</b><small>${esc(POS_FR[p.pos] || '')}</small></span>
        <span class="sb-it">${(p.items || []).filter((x) => x).map((x) => `<img src="${CDN}${ver}/img/item/${x}.png" alt="">`).join('')}</span>
        <span class="sb-k"><b>${p.k}<s>/</s><r>${p.d}</r><s>/</s>${p.a}</b><small>${p.kp} % KP</small></span>
        <span class="sb-cs"><b>${(p.cs / Math.max(1, r.mins)).toFixed(1)}</b><small>CS/min</small></span>
        <span class="sb-dm"><i style="width:${Math.round((p.dm / maxDm) * 100)}%"></i><small>${t(`${fmtK(p.dm)} dégâts · ${fmtK(p.g)} or · vision ${p.v}`, `${fmtK(p.dm)} damage · ${fmtK(p.g)} gold · vision ${p.v}`)}</small></span>
        <span class="sb-s ${p.score >= 75 ? 'hi' : p.score < 40 ? 'lo' : ''}">${p.score}</span></div>`).join('')}</div>`;
  }).join('');
}
// clic sur une partie de l'historique : affiche ou cache son tableau des scores
let histRows = [];
document.getElementById('hist').addEventListener('click', (e) => {
  const row = e.target.closest('.hr[data-i]');
  if (!row) return;
  const nx = row.nextElementSibling;
  if (nx && nx.classList.contains('sb')) { nx.remove(); setTimeout(updateScrollbar, 0); return; }
  const x = histRows[Number(row.dataset.i)];
  if (!x || !x.res) return;
  row.insertAdjacentHTML('afterend', `<div class="sb">${scoreboardHtml(x.res)}</div>`);
  setTimeout(updateScrollbar, 0);
});
window.api.onHistoryUpdated(() => { if (featOn('history')) pushAlert(t('Tableau des scores de ta dernière partie prêt (Historique)', 'Scoreboard of your last game ready (History)'), ''); });
window.addEventListener('langchange', () => { lastWpHtml = ''; });
