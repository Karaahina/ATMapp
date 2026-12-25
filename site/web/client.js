// ATM, version « appli » (façon DPM) : barre latérale, tableau de bord de ton compte, détail complet d'une partie
// (tableau des scores, loadout, toutes les stats, runes), classements, réglages des overlays.
// Fonctionne dans la fenêtre d'ATM App (lien avec l'overlay et le client League) et dans un navigateur.

// ---------------------------------------------------------------- lien avec ATM App (Tauri)
const tauriInvoke = (() => {
  const t = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  const i = window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke;
  return t || (i ? (c, a) => i(c, a) : null);
})();
const inApp = !!tauriInvoke;
// visiteur du site en ligne (pas l'appli Windows, pas localhost) : on cache ce qui ne marche que sur ton PC
const publicSite = !inApp && !/^(127\.|localhost$|\[::1\])/.test(location.hostname);
if (publicSite) {
  document.documentElement.classList.add('public');
  // en ligne, « Partie en direct » ouvre la recherche par pseudo (pas le client League du PC)
  const lv = document.querySelector('.a-nav a[data-nav="live"]'); if (lv) lv.setAttribute('href', '/live');
  const st = document.querySelector('.a-nav a[data-nav="settings"]'); if (st && st.lastChild) st.lastChild.textContent = TX('Mon compte', 'My account');
}
// page d'une fonction qui ne tourne que dans l'appli Windows
const APP_ONLY = EN ? {
  overlays: ['In-game overlays', 'Overlays will show on top of League while you play.'],
  recordings: ['Recordings', 'Your games will be recorded on your PC, and the videos stay there.'],
  champselect: ['Champ select', 'The champ select helper will read your League client directly.'],
  collections: ['Collections', 'Your skins and wards will be read from your League client.'],
  live: ['My game (this PC)', 'Your game will be read straight from the League client. For now, look it up by Riot ID.'],
} : {
  overlays: ['Overlays en jeu', 'Les overlays s\'afficheront par-dessus League pendant tes parties.'],
  recordings: ['Enregistrements', 'L\'enregistrement de tes parties se fera sur ton PC, les vidéos resteront chez toi.'],
  champselect: ['Sélection des champions', 'L\'aide à la sélection lira directement ton client League.'],
  collections: ['Collections', 'Tes skins et balises seront lus depuis ton client League.'],
  live: ['Ma partie (ce PC)', 'Ta partie sera lue directement depuis le client League. En attendant, cherche-la avec ton pseudo.'],
};
function appOnly(page) {
  const [h, p] = APP_ONLY[page] || [TX('Appli Windows', 'Windows app'), ''];
  document.title = h + ' | ATMapp';
  view.innerHTML = `<article class="a-page">${hx('Lux', 'tool', `<h1 tabindex="-1">${h}</h1><div class="answer"><p>${p}</p><p>${TX('<b>Appli ATMapp pour Windows : bientôt disponible.</b> En attendant, le site te donne les profils, la tierlist, les builds, les matchups et la partie en direct de n\'importe quel joueur.', '<b>ATMapp Windows app: coming soon.</b> Meanwhile, the site gives you profiles, the tier list, builds, matchups and the live game of any player.')}</p></div>
    <p class="pn-go">${page === 'live' ? `<a class="a-btn primary" href="/live">${TX('Chercher une partie', 'Find a game')}</a> ` : ''}<a class="a-btn${page === 'live' ? '' : ' primary'}" href="/tierlist">Tier list & builds</a> <a class="a-btn" href="/search">${TX('Chercher un joueur', 'Find a player')}</a></p>`)}</article>`;
}

try { window.__TAURI__.event.listen('game-start', () => { go('/live/local'); }); } catch (e) { /* hors appli */ }
// Réglages : enregistrés par le serveur intégré dans donnees/config.json (ATM App les relit et les passe à l'overlay).
async function prefsLoad() {
  try { const r = await fetch('/api/prefs', { cache: 'no-store' }); if (r.ok) return (await r.json()).features || {}; } catch (e) { /* hors appli */ }
  const p = await appCall('overlay_prefs'); return (p && p.features) || {};
}
async function prefsSave(obj) {
  try { const r = await fetch('/api/prefs', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ features: obj }) }); return r.ok && !!(await r.json()).ok; } catch (e) { return false; }
}
async function appCall(cmd, args) {
  if (cmd === 'set_feature' && args && args.key) prefsSave({ [args.key]: !!args.on });
  else if (cmd === 'set_feature_value' && args && args.key) prefsSave({ [args.key]: args.value });
  if (!tauriInvoke) return null;
  const my = NAV;
  try { const res = await tauriInvoke(cmd, args || {}); if (my !== NAV && cmd !== 'js_log') return STALE(); return res; } catch (e) {
    appErr = `${cmd} : ${e && e.message ? e.message : e}`;
    try { tauriInvoke('js_log', { m: 'Fenetre ATM, erreur ' + appErr }); } catch (_) { /* ignore */ }
    return null;
  }
}
let appErr = '';

// ---------------------------------------------------------------- ton compte
const ME_KEY = 'atm-me';
let DASH_N = 20; // parties du tableau de bord (« Charger plus » : +20, jusqu'a 100)
function meGet() { try { return JSON.parse(localStorage.getItem(ME_KEY) || 'null'); } catch (e) { return null; } }
function meSet(m) { try { localStorage.setItem(ME_KEY, JSON.stringify(m)); } catch (e) { /* ignore */ } drawAccount(); }
async function meFromClient() {
  const m = await appCall('me');
  if (m && m.name && m.tag) {
    const old = meGet();
    if (!old || old.name !== m.name || old.tag !== m.tag || old.auto === false) meSet(Object.assign({}, m, { auto: true }));
    return true;
  }
  return false;
}
function drawAccount() {
  const el = $('#acct');
  if (!el) return;
  const m = meGet();
  if (!m) { el.innerHTML = `<a class="acct-empty" href="/settings">${TX('Relier ton compte', 'Link your account')}</a>`; return; }
  el.innerHTML = `<a class="acct" href="/p/${m.region}/${idPath(m.name + '#' + m.tag)}"><span class="av">${avatar(m.icon, m.name)}<em>${REG[m.region] || ''}</em></span>
    <span><b>${esc(m.name)}</b><small>#${esc(m.tag)}</small>${m.rank ? `<i>${esc(m.rank)}</i>` : ''}</span></a>`;
  const sub = $('#nav-me');
  if (sub) { sub.hidden = false; sub.href = `/p/${m.region}/${idPath(m.name + '#' + m.tag)}`; sub.innerHTML = `<span class="av">${avatar(m.icon, m.name)}</span>${esc(m.name)}<small>#${esc(m.tag)}</small>`; }
}

// ---------------------------------------------------------------- noms du jeu (objets, runes, sorts)
let DDN = null;
async function ddNames() { if (!DDN) { try { DDN = await api('/api/dd', true); } catch (e) { DDN = { items: {}, runes: {}, spells: {}, champs: {} }; } } return DDN; }
const spellImg = (k) => (DDN && DDN.spells[k] ? `<img src="${img('spell', DDN.spells[k])}" alt="">` : '<span class="ph"></span>');
const itemImg = (id, t) => (id ? tipImg(`<img src="${img('item', id)}" alt="${esc((DDN && DDN.items[id]) || '')}" loading="lazy">`, `${(DDN && DDN.items[id]) || ''}${t != null ? ' · ' + t : ''}`) : '<span class="ph"></span>');
const runeImg = (id, cls = '') => (id ? tipImg(`<img class="${cls}" src="${img('rune', id)}" alt="${esc((DDN && DDN.runes[id]) || '')}" loading="lazy">`, (DDN && DDN.runes[id]) || '') : '');
const SHARD_FR = EN
  ? { 5008: 'Adaptive Force', 5005: 'Attack Speed', 5007: 'Ability Haste', 5010: 'Move Speed', 5001: 'Health Scaling', 5011: 'Health', 5013: 'Tenacity and Slow Resist', 5002: 'Armor', 5003: 'Magic Resist' }
  : { 5008: 'Force adaptative', 5005: 'Vitesse d\'attaque', 5007: 'Accélération', 5010: 'Vitesse de déplacement', 5001: 'PV évolutifs', 5011: 'PV', 5013: 'Ténacité', 5002: 'Armure', 5003: 'Résistance magique' };
// « Solo/Duo », « Flex », « ARAM », « Arena… » servent aussi de cles de filtre (app.js qOf / QTAB) : identiques dans les deux langues
const QUEUE_FR = EN
  ? { 420: 'Solo/Duo', 440: 'Flex', 400: 'Normal Draft', 430: 'Normal', 480: 'Swiftplay', 490: 'Swiftplay', 450: 'ARAM', 1700: 'Arena', 1710: 'Arena', 1740: 'Arena', 1750: 'Arena Bravery', 2400: 'ARAM Mayhem', 1900: 'URF', 900: 'ARURF', 700: 'Clash', 710: 'Event' }
  : { 420: 'Solo/Duo', 440: 'Flex', 400: 'Normale', 430: 'Normale', 480: 'Partie rapide', 490: 'Partie rapide', 450: 'ARAM', 1700: 'Arena', 1710: 'Arena', 1740: 'Arena', 1750: 'Arena Bravoure', 2400: 'ARAM Mayhem', 1900: 'URF', 900: 'ARURF', 700: 'Clash', 710: 'Événement' };
// 1er / 2e (1re pour une place) ; anglais : 1st, 2nd, 3rd, 4th
const ord = (n, fem) => (EN ? n + ({ 1: 'st', 2: 'nd', 3: 'rd' }[n] || 'th') : n + (n === 1 ? (fem ? 're' : 'er') : 'e'));
const mmss = (s) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, '0')}`;
const kfmt = (n) => (n >= 1000 ? `${nf(n / 1000, 1)}k` : nf(n));
// grand anneau de note (en-tete de partie) : meme echelle que les petits (app.js scClass)
const ring = (score, cls = '') => `<span class="ring ${scClass(score)} ${cls}" style="--p:${score}"><b>${score}</b></span>`;
const placeTag = (p) => (p.mvp ? '<span class="plc mvp">MVP</span>' : p.ace ? '<span class="plc ace">ACE</span>' : `<span class="plc">${ord(p.place)}</span>`);

// ---------------------------------------------------------------- tableau de bord
// Mini-courbe d'une stat : un point par partie, de la plus ancienne (gauche) a la plus recente (droite).
// Pointilles = ta moyenne ; points marques = ta meilleure et ta pire partie. Survol : le detail de la partie.
const SPK = [];
function spark(vals, good = true, meta = null) {
  const idx = vals.map((x, i) => (x == null ? -1 : i)).filter((i) => i >= 0);
  if (idx.length < 2) return '';
  const v = idx.map((i) => vals[i]);
  const W = 120, H = 34, mn = Math.min(...v), mx = Math.max(...v), r = mx - mn || 1;
  const X = (k) => (k / (v.length - 1)) * W, Y = (x) => H - 3 - ((x - mn) / r) * (H - 6);
  const pts = v.map((x, k) => `${X(k).toFixed(1)},${Y(x).toFixed(1)}`).join(' ');
  const avg = v.reduce((p, q) => p + q, 0) / v.length;
  const hi = v.indexOf(mx), lo = v.indexOf(mn);
  const id = SPK.length; SPK.push(Object.assign({ idx, v }, meta || {}));
  return `<svg class="spk ${good ? 'up' : 'down'}" data-spk="${id}" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-hidden="true">
    <line class="avg" x1="0" x2="${W}" y1="${Y(avg).toFixed(1)}" y2="${Y(avg).toFixed(1)}"/>
    <polyline points="${pts}"/>
    <circle class="key hi" cx="${X(hi).toFixed(1)}" cy="${Y(mx).toFixed(1)}" r="2.2"/><circle class="key lo" cx="${X(lo).toFixed(1)}" cy="${Y(mn).toFixed(1)}" r="2.2"/>
    <line class="cur" x1="-9" x2="-9" y1="0" y2="${H}"/><circle class="cur" cx="-9" cy="-9" r="2.6"/></svg>`;
}
// survol des courbes : point le plus proche, ligne verticale et bulle avec la partie
document.addEventListener('mousemove', (e) => {
  const svg = e.target.closest && e.target.closest('svg.spk[data-spk]');
  let tip = document.getElementById('spkTip');
  if (!svg) { if (tip) tip.hidden = true; document.querySelectorAll('svg.spk.on').forEach((x) => x.classList.remove('on')); return; }
  const m = SPK[Number(svg.dataset.spk)]; if (!m) return;
  const rc = svg.getBoundingClientRect();
  const k = Math.max(0, Math.min(m.v.length - 1, Math.round(((e.clientX - rc.left) / rc.width) * (m.v.length - 1))));
  const W = 120, H = 34, mn = Math.min(...m.v), mx = Math.max(...m.v), r = mx - mn || 1;
  const x = (k / (m.v.length - 1)) * W, y = H - 3 - ((m.v[k] - mn) / r) * (H - 6);
  svg.classList.add('on');
  svg.querySelector('line.cur').setAttribute('x1', x); svg.querySelector('line.cur').setAttribute('x2', x);
  const c = svg.querySelector('circle.cur'); c.setAttribute('cx', x); c.setAttribute('cy', y);
  if (!tip) { tip = document.createElement('div'); tip.id = 'spkTip'; tip.className = 'spk-tip'; document.body.appendChild(tip); }
  const g = m.games && m.games[m.idx[k]];
  const tag = m.v[k] === mx ? `<span class="kt hi">${TX('Ta meilleure', 'Your best')}</span>` : m.v[k] === mn ? `<span class="kt lo">${TX('Ta pire', 'Your worst')}</span>` : '';
  const avg = m.v.reduce((p, q) => p + q, 0) / m.v.length;
  const avgS = m.fmt ? m.fmt(avg) : nf(avg, 1);
  tip.innerHTML = `<b>${m.fmt ? m.fmt(m.v[k]) : nf(m.v[k], 1)}</b> ${esc(m.lab || '')} ${tag}
    ${g ? `<div class="kg">${champImg(g.champ)}<span>${esc(g.champ_name || g.champ)} · <span class="${g.win ? 'win-t' : 'loss-t'}">${g.win ? TX('Victoire', 'Victory') : TX('Défaite', 'Defeat')}</span><br><small>${new Date(g.ts).toLocaleDateString(LOC, { day: 'numeric', month: 'short' })} · ${g.k}/${g.d}/${g.a} · ${esc(QUEUE_FR[g.queue] || TX('Partie', 'Game'))}</small></span></div>` : ''}
    <small class="muted">${TX(`Moyenne : ${avgS} · partie ${k + 1} sur ${m.v.length}`, `Average: ${avgS} · game ${k + 1} of ${m.v.length}`)}</small>`;
  tip.hidden = false;
  const tw = tip.offsetWidth, th = tip.offsetHeight;
  tip.style.left = Math.min(window.innerWidth - tw - 8, Math.max(8, e.clientX - tw / 2)) + 'px';
  tip.style.top = Math.max(8, rc.top - th - 10) + 'px';
});
const STAT_TILES = [
  ['KDA', (g) => (g.k + g.a) / Math.max(1, g.d), 2],
  [TX('Score ATMapp', 'ATMapp score'), (g) => g.score, 1],
  ['KP', (g) => g.kp, 0, TX('\u00a0%', '%')],
  ['CS/min', (g) => g.csm, 1],
  [TX('Dégâts/min', 'Damage/min'), (g) => g.dmg / g.mins, 0],
  [TX('Or à 15 min', 'Gold @15'), (g) => g.gd15, 0, '', true],
];
// « Performance par champion » sur TOUT l'historique : le serveur telecharge toutes les parties en arriere-plan
// (une seule fois, gardees sur ce PC) ; on rafraichit le panneau toutes les 8 s tant que ca charge.
let histTimer = 0;
const champRows = (list, nm) => list.map((c) => `<tr><th scope="row"><span class="a-nm">${portrait(c.champ, 28)}<span>${nm(c)}</span></span></th><td class="n a-g">${nf(c.g)}</td><td class="n">${wrB(c.w, c.g)}</td><td class="n" data-pri="2">${kdaR(c.k, c.d, c.a)}</td></tr>`);
const champHead = [['Champion'], [TX('Parties', 'Games'), H_N], [TX('Victoires', 'Win rate'), H_N], ['KDA', H_N2]];
async function dashHistory(m) {
  clearTimeout(histTimer);
  if (!$('#dchamps')) return;
  let h;
  try { h = await api(`/api/history?region=${m.region}&id=${encodeURIComponent(m.name + '#' + m.tag)}`); } catch (e) { const st = $('#dchamps .a-panel-s'); if (st) st.textContent = TX('Historique complet indisponible : ', 'Full history unavailable: ') + e.message; return; }
  const el = $('#dchamps'); if (!el) return;
  const nm = (c) => esc((DDN.champs[c.champ] || {}).n || c.champ);
  if (h.games > 0) {
    el.querySelector('.a-panel-b').innerHTML = aTbl(TX('Tes champions', 'Your champions'), champHead, champRows(h.champs.slice(0, 7), nm));
    const f = el.querySelector('.a-panel-f');
    if (f) f.remove();
    const all = TX('Tous tes champions', 'All your champions');
    if (h.champs.length > 7) el.insertAdjacentHTML('beforeend', `<footer class="a-panel-f"><details><summary>${all} (${h.champs.length})</summary>${aTbl(all, champHead, champRows(h.champs, nm))}</details></footer>`);
  }
  const st = el.querySelector('.a-panel-s');
  const since = h.since ? new Date(h.since).toLocaleDateString(LOC) : '';
  if (st) st.textContent = h.running
    ? TX(`Lecture de tout ton historique : ${nf(h.loaded)}${h.total ? ' sur ' + nf(h.total) : ''} parties (la première fois seulement, environ une partie par seconde)`,
      `Reading your full history: ${nf(h.loaded)}${h.total ? ' of ' + nf(h.total) : ''} games (first time only, about one game per second)`)
    : TX(`${nf(h.games)} parties sur la Faille${since ? ' depuis le ' + since : ''} · Solo/Duo, Flex, normales, rapides et Clash`,
      `${nf(h.games)} Summoner's Rift games${since ? ' since ' + since : ''} · Solo/Duo, Flex, Normal, Swiftplay and Clash`) + (h.error ? ' · ' + h.error : '');
  if (h.running) histTimer = setTimeout(() => dashHistory(m), 8000);
}

// Objectif de la semaine : UN point a travailler (celui que tu rates le plus sur tes 20 dernieres parties),
// fixe du lundi au dimanche, avec une jauge partie par partie.
function weekGoal(d) {
  const games = (d.games || []).filter((g) => g.lane !== false);
  if (games.length < 5) return '';
  const tg = (d.report && d.report.targets) || {};
  const role = (d.report && d.report.role) || '';
  const sup = role === 'UTILITY';
  const early = Math.max(1, Math.round(tg.early || 1));
  const GOALS = [
    { k: 'early', t: TX('Moins de morts avant 14 min', 'Fewer deaths before 14 min'), ok: (g) => g.early != null && g.early <= early, tip: TX(`Au plus ${early} mort avant 14 min par partie. Repère le jungler adverse avant chaque échange.`, `At most ${early} death${early > 1 ? 's' : ''} before 14 min per game. Track the enemy jungler before every trade.`) },
    { k: 'vision', t: TX('Plus de vision', 'More vision'), ok: (g) => g.vpm >= (tg.vpm || (sup ? 1.8 : 0.8)), tip: TX(`Au moins ${nf(tg.vpm || (sup ? 1.8 : 0.8), 1)} de score de vision par minute. Une balise de contrôle à chaque retour.`, `At least ${nf(tg.vpm || (sup ? 1.8 : 0.8), 1)} vision score per minute. Buy a control ward every back.`) },
    { k: 'farm', t: TX('Plus de sbires', 'More CS'), ok: (g) => g.csm >= (tg.csm || 7), tip: TX(`Au moins ${nf(tg.csm || 7, 1)} sbires par minute. Reprends la vague la plus proche entre deux actions.`, `At least ${nf(tg.csm || 7, 1)} CS per minute. Catch the nearest wave between plays.`), skip: sup },
    { k: 'kp', t: TX('Plus de participation', 'More kill participation'), ok: (g) => g.kp >= (tg.kp || 50), tip: TX(`Au moins ${Math.round(tg.kp || 50)}\u00a0% de participation aux kills. Arrive 20 s avant chaque dragon ou héraut.`, `At least ${Math.round(tg.kp || 50)}% kill participation. Show up 20 s before every dragon or Herald.`) },
    { k: 'deaths', t: TX('Moins de morts', 'Fewer deaths'), ok: (g) => g.d <= 5, tip: TX('Au plus 5 morts par partie. En fin de partie, ne va pas seul sur un côté sans vision.', 'At most 5 deaths per game. Late game, don\'t walk into a side lane alone without vision.') },
  ].filter((x) => !x.skip);
  // semaine en cours (lundi 0 h)
  const now = new Date(), monday = new Date(now); monday.setHours(0, 0, 0, 0); monday.setDate(monday.getDate() - ((monday.getDay() + 6) % 7));
  const wk = monday.toISOString().slice(0, 10);
  let saved = {}; try { saved = JSON.parse(localStorage.getItem('atm-goal') || '{}'); } catch (e) { /* ignore */ }
  let goal = saved.week === wk && GOALS.find((x) => x.k === saved.k);
  if (!goal) {
    const last = games.slice(0, 20);
    goal = GOALS.map((x) => ({ x, rate: last.filter(x.ok).length / last.length })).sort((a, b) => a.rate - b.rate)[0].x;
    try { localStorage.setItem('atm-goal', JSON.stringify({ week: wk, k: goal.k })); } catch (e) { /* ignore */ }
  }
  const week = games.filter((g) => g.ts >= monday.getTime()).reverse();
  const okN = week.filter(goal.ok).length;
  const gauge = week.length ? `<div class="a-form a-goal" role="img" aria-label="${TX(`${okN} parties réussies sur ${week.length} cette semaine, la plus récente à droite`, `${okN} of ${week.length} games hit this week, latest on the right`)}">${week.map((g) => `<i class="${goal.ok(g) ? 'w' : 'l'}"></i>`).join('')}</div>` : '';
  return `<section class="a-panel" aria-labelledby="p-goal"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-goal">${TX('Objectif de la semaine : ', 'Goal of the week: ')}${goal.t}</h2><p class="a-panel-s">${week.length ? TX(`${okN} sur ${plur(week.length, 'partie')} depuis lundi`, `${okN} of ${plur(week.length, 'game')} since Monday`) : TX('aucune partie depuis lundi', 'no games since Monday')}</p></div>${gauge}</header>
    <div class="a-panel-b"><p class="a-verdict-s">${goal.tip}</p></div></section>`;
}
async function dashboard() {
  const m = meGet();
  if (!m) return welcome();
  document.title = TX('Tableau de bord | ATMapp', 'Dashboard | ATMapp');
  view.innerHTML = skelPanel(m.name, TX(`Chargement de tes ${DASH_N} dernières parties${DASH_N > 20 ? ' (la première fois, environ une seconde par partie)' : ''}.`, `Loading your last ${DASH_N} games${DASH_N > 20 ? ' (first time, about one second per game)' : ''}.`), 8);
  let d;
  try { d = await api(`/api/profile?region=${m.region}&id=${encodeURIComponent(m.name + '#' + m.tag)}&mode=sr&count=${DASH_N}`); } catch (e) { problem(TX('Tableau de bord indisponible', 'Dashboard unavailable'), e.message, false); return; }
  await ddNames();
  const solo = d.ranks.find((r) => r.queue === 'Solo/Duo');
  meSet(Object.assign({}, m, { icon: d.icon, rank: solo ? rankShort(solo.tier, solo.div) : '' }));
  const games = d.games.slice(); // plus recente en premier
  const chrono = games.slice().reverse();
  const tiles = STAT_TILES.map(([lab, fn, dec, unit = '', signed]) => {
    const vals = chrono.map((g) => { const v = fn(g); return v == null || isNaN(v) ? null : v; });
    const ok = vals.filter((x) => x != null);
    if (!ok.length) return '';
    const avgAll = ok.reduce((a, b) => a + b, 0) / ok.length;
    const last = ok.slice(-5), avgLast = last.reduce((a, b) => a + b, 0) / last.length;
    const delta = avgLast - avgAll;
    const good = delta >= 0;
    const fmt = (x) => (signed ? sg(x, dec) : nf(x, dec)) + unit;
    return `<li><small>${lab}</small><b class="num">${fmt(avgAll)} <span class="a-delta${good ? '' : ' down'}">${good ? '▲' : '▼'} ${sg(delta, dec)}</span></b>${spark(vals, good, { games: chrono, lab, fmt })}</li>`;
  }).join('');
  const byChamp = {};
  games.forEach((g) => { const c = (byChamp[g.champ] = byChamp[g.champ] || { champ: g.champ, name: g.champ_name, g: 0, w: 0, k: 0, d: 0, a: 0 }); c.g++; c.w += g.win ? 1 : 0; c.k += g.k; c.d += g.d; c.a += g.a; });
  const topC = Object.values(byChamp).sort((a, b) => b.g - a.g);
  const reg = d.region;
  const links = [
    publicSite ? [`/live/${m.region}/${idPath(m.name + '#' + m.tag)}`, TX('Ma partie en direct', 'My live game'), TX('si tu es en jeu en ce moment', 'if you\'re in a game right now')] : ['/live/local', TX('Ma partie en direct', 'My live game'), TX('lue depuis le client League de ce PC', 'read from the League client on this PC')],
    ['/tierlist', TX('Tier list et builds', 'Tier list and builds'), status.version ? `patch ${esc(patchLbl(status.version))}` : ''],
    publicSite ? ['/matchups', 'Matchups', TX('conseils et build contre un champion', 'tips and build against a champion')] : ['/overlays', 'Overlays', TX("ce qui s'affiche en jeu", 'what shows in game')],
  ];
  const ng = plur(games.length, TX('partie', 'game'));
  const yc = TX('Tes champions', 'Your champions');
  view.innerHTML = `<header class="a-ph">
      <div class="a-ph-av"><img src="${img('profileicon', d.icon)}" alt="" width="64" height="64"><span class="num">${nf(d.level)}</span></div>
      <div class="a-ph-id"><h1 tabindex="-1">${esc(d.name)} <small>#${esc(d.tag)}</small></h1><p>${REG[reg] || reg} · ${TX(`${ng} sur la Faille (classées et normales)`, `${ng} on Summoner's Rift (ranked and normal)`)}</p></div>
      <div class="a-ph-act"><button class="a-btn primary" id="dfresh" type="button">${TX('Actualiser', 'Update')}</button><a class="a-btn" href="/p/${reg}/${idPath(d.name + '#' + d.tag)}">${TX('Profil complet', 'Full profile')}</a></div></header>
    <div class="a-pgrid"><aside class="a-pside">${rankPanel(d.ranks, d.lph, d)}
      <section class="a-panel" aria-labelledby="p-go"><header class="a-panel-h"><h2 class="a-panel-t" id="p-go">${TX('Raccourcis', 'Shortcuts')}</h2></header><div class="a-panel-b"><ul class="a-list">${links.map(([h, t, s]) => `<li><a href="${h}"><b>${t}</b></a><small>${s}</small></li>`).join('')}</ul></div></section>
      ${rolesPanel(games)}</aside>
    <div class="a-pmain">
      ${tiles ? `<section class="a-panel" aria-labelledby="p-trend"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-trend">${TX('Ta moyenne et ta tendance', 'Your average and trend')}</h2><p class="a-panel-s">${TX(`moyenne sur ${ng} · flèche : tes 5 dernières comparées à cette moyenne · courbe : une partie par point, la plus récente à droite`, `average over ${ng} · arrow: your last 5 vs that average · line: one game per point, latest on the right`)}</p></div></header><div class="a-panel-b"><ul class="a-ptiles a-trend">${tiles}</ul></div></section>` : ''}
      ${weekGoal(d)}
      <section class="a-panel" id="dchamps" aria-labelledby="p-dch"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-dch">${yc}</h2><p class="a-panel-s">${TX(`sur ${ng} · lecture de tout ton historique`, `over ${ng} · reading your full history`)}</p></div></header><div class="a-panel-b">${aTbl(yc, champHead, champRows(topC.slice(0, 7), (c) => esc(c.name)))}</div></section>
      <section class="a-panel" aria-labelledby="p-games"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-games">${TX('Dernières parties', 'Recent games')}</h2><p class="a-panel-s">${ng}</p></div></header>
        <ol class="a-matches">${games.map((g) => matchRow(g, d, reg)).join('')}</ol>
        <footer class="a-panel-f">${DASH_N < 100 ? `<button class="a-btn" id="dmore" type="button">${TX('Charger 20 parties de plus', 'Load 20 more games')}</button>` : `<p>${TX('Les 100 dernières parties sont affichées.', 'Showing your last 100 games.')}</p>`}</footer></section>
    </div></div>`;
  rankWire(view, d);
  dashHistory(m);
  const more = $('#dmore');
  if (more) more.addEventListener('click', () => { DASH_N = Math.min(100, DASH_N + 20); dashboard(); });
  $('#dfresh').addEventListener('click', async (e) => { e.target.disabled = true; e.target.textContent = TX('Recherche…', 'Updating…'); try { await api(`/api/profile?region=${m.region}&id=${encodeURIComponent(m.name + '#' + m.tag)}&mode=sr&fresh=1&count=${DASH_N}`); } catch (err) { /* ignore */ } dashboard(); });
  // detail des 3 dernieres parties prepare en arriere-plan : le clic s'ouvre tout de suite
  games.slice(0, 3).forEach((g) => prefetchGame(reg, g.id));
}
function welcome() {
  document.title = TX('ATMapp : stats, builds et overlay League of Legends', 'ATMapp: League of Legends stats, builds and overlay');
  view.innerHTML = `<header class="a-ph a-ph-tool"><div class="a-ph-id"><h1 tabindex="-1">${TX('Ton tableau de bord', 'Your dashboard')}</h1><p>${inApp ? TX('Lance le client League pour relier ton compte, ou écris ton Riot ID.', 'Open the League client to link your account, or type your Riot ID.') : TX('Écris ton Riot ID pour ouvrir ton tableau de bord.', 'Type your Riot ID to open your dashboard.')}</p></div></header>
    <form class="a-pform" id="meForm" autocomplete="off"><label class="sr-only" for="meReg">${TX('Serveur', 'Server')}</label><select class="a-select" id="meReg" name="region">${regionOptions()}</select>
      <label class="sr-only" for="meId">${TX('Ton Riot ID', 'Your Riot ID')}</label><input class="a-input" id="meId" name="id" placeholder="${TX('Ton Riot ID : Pseudo#TAG', 'Your Riot ID: Name#TAG')}"><button class="a-btn primary" type="submit">${TX('C\'est moi', 'That\'s me')}</button></form>`;
  const f = $('#meForm');
  attachSuggest(f.id, (p, reg) => { meSet({ name: p.name, tag: p.tag, region: reg, icon: p.icon, auto: false }); dashboard(); });
  f.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(f); if (!id) return; const [n, t] = id.split('#'); meSet({ name: n.trim(), tag: t.trim(), region: f.region.value, auto: false }); dashboard(); });
}

// ---------------------------------------------------------------- détail d'une partie
const gameCache = {};
function prefetchGame(reg, id) { if (!gameCache[id]) gameCache[id] = api(`/api/match/${id}?region=${reg}`).catch((e) => { delete gameCache[id]; throw e; }); return gameCache[id]; }
const rankCache = {};
// Coach : trois phrases sur la partie, comme le dirait un coach (lane, ce qui a pese, un conseil).
function coachNote(g, me) {
  if (!me || g.players.length !== 10) return '';
  const sup = me.pos === 'UTILITY', jg = me.pos === 'JUNGLE';
  const opp = me.lane && me.lane.opp ? esc((DDN.champs[me.lane.opp] || {}).n || me.lane.opp) : null;
  const cspm = me.cs / g.mins, vpm = me.vision / g.mins;
  const out = [];
  // 1) la lane
  const gd = me.lane ? me.lane.gd15 : null;
  const s = (n) => (n > 1 ? 's' : '');
  if (gd != null && opp) {
    if (gd >= 500) out.push(TX(`Lane gagnée contre ${opp} : <b>+${nf(gd)} or</b> à 15 min${me.lane.csd15 > 8 ? `, et ${me.lane.csd15} sbires d'avance` : ''}.`, `Won lane against ${opp}: <b>+${nf(gd)} gold</b> at 15 min${me.lane.csd15 > 8 ? `, and ${me.lane.csd15} CS ahead` : ''}.`));
    else if (gd <= -500) out.push(TX(`Lane perdue contre ${opp} : <b>${nf(gd)} or</b> à 15 min${me.lane.csd15 < -8 ? `, et ${-me.lane.csd15} sbires de retard` : ''}.`, `Lost lane against ${opp}: <b>${nf(gd)} gold</b> at 15 min${me.lane.csd15 < -8 ? `, and ${-me.lane.csd15} CS behind` : ''}.`));
    else out.push(TX(`Lane équilibrée contre ${opp} (${gd > 0 ? '+' : ''}${nf(gd)} or à 15 min).`, `Even lane against ${opp} (${gd > 0 ? '+' : ''}${nf(gd)} gold at 15 min).`));
  }
  // 2) ce qui a le plus pese
  const deaths = me.d, kp = me.kp || 0, dsh = me.dshare || 0;
  if (deaths >= 8) out.push(TX(`<b>${deaths} morts</b> dans la partie, c'est ce qui a le plus pesé.`, `<b>${deaths} deaths</b> this game, and that's what hurt most.`));
  else if (!sup && dsh >= 28) out.push(TX(`<b>${dsh}\u00a0% des dégâts</b> de l'équipe${deaths <= 3 ? `, pour ${deaths} mort${s(deaths)}` : ''}.`, `<b>${dsh}% of the team's damage</b>${deaths <= 3 ? ` with ${deaths} death${deaths === 1 ? '' : 's'}` : ''}.`));
  else if (kp < 40 && !me.win) out.push(TX(`<b>${kp}\u00a0% de participation</b> aux kills : la plupart des combats se sont joués sans lui.`, `<b>${kp}% kill participation</b>: most fights happened without them.`));
  else if (kp >= 65) out.push(TX(`<b>${kp}\u00a0% de participation</b> aux kills de l'équipe.`, `<b>${kp}% kill participation</b> for the team.`));
  else if (deaths <= 3) out.push(TX(`${deaths} mort${s(deaths)} seulement dans la partie.`, `Only ${deaths} death${deaths === 1 ? '' : 's'} all game.`));
  // 3) un conseil concret pour la prochaine
  let tip;
  if (!sup && !jg && cspm < 6) tip = TX(`Farm : <b>${nf(cspm, 1)} sbires/min</b>. Après chaque combat, repasser par la vague la plus proche.`, `Farm: <b>${nf(cspm, 1)} CS/min</b>. After every fight, swing by the nearest wave.`);
  else if (vpm < (sup ? 1.6 : 0.6)) tip = TX(`Vision : <b>${nf(vpm, 2)}/min</b> et ${me.ctrl} balise${s(me.ctrl)} de contrôle. Une par retour change la carte.`, `Vision: <b>${nf(vpm, 2)}/min</b> and ${me.ctrl} control ward${me.ctrl === 1 ? '' : 's'}. One per back changes the map.`);
  else if (deaths >= 6) tip = TX(`Avant d'avancer sans vision, compter les ennemis visibles. S'il en manque deux, rester derrière sa vague.`, `Before walking forward without vision, count the enemies you can see. If two are missing, stay behind your wave.`);
  else if (gd != null && gd >= 500 && !me.win) tip = TX(`Avec cette avance, une tour, un dragon ou le héraut valaient plus que des kills.`, `With that lead, a tower, a dragon or Herald was worth more than kills.`);
  else tip = me.win ? '' : TX('L\'onglet « Par joueur » détaille la phase de lane, les achats et la vision.', 'The "By player" tab breaks down laning, purchases and vision.');
  if (tip) out.push(tip);
  return `<section class="a-gsum" aria-labelledby="g-sum"><h2 id="g-sum">${TX('Résumé', 'Summary')}</h2>${out.map((x) => `<p>${x}</p>`).join('')}</section>`;
}
async function gamePage(reg, id, puuid, tab) {
  document.title = TX('Partie | ATMapp', 'Game | ATMapp');
  if (!gameCache[id]) view.innerHTML = skelPanel(TX('Partie', 'Game'), TX('Chargement du détail : tableau des scores, achats, compétences.', 'Loading the details: scoreboard, purchases, skills.'), 10);
  let g;
  try { [g] = await Promise.all([prefetchGame(reg, id), ddNames()]); } catch (e) { problem(TX('Partie indisponible', 'Game unavailable'), e.message, false); return; }
  const me = g.players.find((p) => p.puuid === puuid) || g.players[0];
  const base = `/game/${reg}/${id}/${puuid}`;
  const TABS = [['scores', TX('Tableau des scores', 'Scoreboard')], ['loadout', TX('Par joueur', 'By player')], ['details', TX('Détails', 'Details')], ['runes', 'Runes']];
  tab = TABS.some((t) => t[0] === tab) ? tab : 'scores';
  // partie annulee (remake, regle du serveur : detail::is_remake) : ni note, ni resume, ni resultat
  const rmk = !!g.remake;
  const res = rmk ? TX('Partie annulée (remake)', 'Remake') : me.win ? TX('Victoire', 'Victory') : TX('Défaite', 'Defeat');
  view.innerHTML = `<header class="a-gh ${rmk ? 'rmk' : me.win ? 'win' : 'loss'}">
      <div class="a-gh-id"><span class="a-m-pt">${portrait(me.champ, 56)}<i>${me.lvl}</i></span><span class="a-m-sp">${spellI(me.spells[0])}${runeI(me.runes.perks[0])}${spellI(me.spells[1])}${runeI(me.runes.sub)}</span>
        <div><h1 tabindex="-1">${esc(me.name)} <small>#${esc(me.tag || '')}</small></h1><p>${esc((DDN.champs[me.champ] || {}).n || me.champ)} · ${esc(QUEUE_FR[g.queue] || TX('Partie', 'Game'))} · ${mmss(g.dur)} · ${ago(g.ts)}</p></div></div>
      <div class="a-gh-res">${me.score ? ring(me.score, 'a-ring' + (me.mvp ? ' mvp' : '')) : ''}<b>${res}</b>${me.mvp ? '<span class="a-chip accent">MVP</span>' : me.ace ? '<span class="a-chip">ACE</span>' : ''}</div>
      <ul class="a-gh-f">
        <li><b>${kdaH(me.k, me.d, me.a)}</b><small>${nf((me.k + me.a) / Math.max(1, me.d), 2)} KDA</small></li>
        <li><b class="num">${P(me.kp)}</b><small>${TX('Participation', 'Kill participation')}</small></li>
        <li><b class="num">${nf(me.cs / g.mins, 1)}</b><small>${TX(`CS/min · ${me.cs} au total`, `CS/min · ${me.cs} total`)}</small></li>
        <li><b class="num">${kfmt(me.dmg)}</b><small>${TX(`Dégâts · ${P(me.dshare)} de l'équipe`, `Damage · ${P(me.dshare)} of team`)}</small></li>
        <li><b class="num">${me.vision}</b><small>${TX('Score de vision', 'Vision score')}</small></li></ul>
    </header>
    ${rmk ? '' : coachNote(g, me)}
    <nav class="a-tabs a-ptabs" aria-label="${TX('Vues de la partie', 'Game views')}">${TABS.map(([k, l]) => `<a href="${base}/${k}"${k === tab ? ' aria-current="page"' : ''}>${l}</a>`).join('')}</nav>
    <section id="gtab" class="a-gtab"></section>`;
  const t = $('#gtab');
  if (tab === 'scores') gScores(t, g, me, reg);
  else if (tab === 'loadout') gLoadout(t, g, me);
  else if (tab === 'details') gDetails(t, g, me);
  else gRunes(t, g, me);
}
const OBJ_ICONS = EN
  ? [['tower', 'Towers', 'tower'], ['dragon', 'Dragons', 'dragon'], ['baron', 'Barons', 'baron'], ['herald', 'Heralds', 'herald'], ['grubs', 'Voidgrubs', 'voidgrub'], ['inhib', 'Inhibitors', 'inhibitor']]
  : [['tower', 'Tours', 'tour'], ['dragon', 'Dragons', 'dragon'], ['baron', 'Barons', 'baron'], ['herald', 'Hérauts', 'héraut'], ['grubs', 'Larves', 'larve'], ['inhib', 'Inhibiteurs', 'inhibiteur']];
const scoreChip = (p) => (p.score ? `<span class="a-m-sc">${scoreRing(p.score, p.mvp ? 'mvp' : '')}${p.mvp ? '<small>MVP</small>' : p.ace ? '<small>ACE</small>' : `<small class="a-g">${ord(p.place)}</small>`}</span>` : '<span class="a-m-sc"></span>');
function gScores(t, g, me, reg) {
  const maxDm = Math.max(1, ...g.players.map((p) => p.dmg));
  const prow = (p) => `<li class="a-sb-r${p.puuid === me.puuid ? ' me' : ''}">
      <span class="a-m-pt">${portrait(p.champ, 32)}<i>${p.lvl}</i></span>
      <span class="a-m-sp">${spellI(p.spells[0])}${runeI(p.runes.perks[0])}${spellI(p.spells[1])}${runeI(p.runes.sub)}</span>
      <span class="a-sb-n"><a href="/p/${reg}/${idPath(p.name + '#' + (p.tag || ''))}">${esc(p.name)}</a><small class="rk" data-pu="${esc(p.puuid)}">${esc(ROLE_FR[p.pos] || '')}</small></span>
      <span class="a-m-it" aria-label="${TX('Objets', 'Items')}">${[0, 1, 2, 3, 4, 5, 6].map((i) => itemI(p.items[i])).join('')}</span>
      <span class="a-sb-k">${kdaH(p.k, p.d, p.a)}<small>${nf((p.k + p.a) / Math.max(1, p.d), 2)} KDA · ${P(p.kp)}</small></span>
      <span class="a-sb-cs"><b class="num">${nf(p.cs / g.mins, 1)}</b><small>${p.cs} CS</small></span>
      <span class="a-sb-dm"><small class="num">${kfmt(p.dmg)} · ${nf(p.dmg / g.mins)}/min</small><i style="--v:${Math.round((p.dmg / maxDm) * 100)}"></i></span>
      ${scoreChip(p)}</li>`;
  const objs = (tm) => `<span class="a-sb-o">${OBJ_ICONS.map(([k, , one]) => `<span aria-label="${tm[k] || 0} ${one}${(tm[k] || 0) > 1 || (EN && !tm[k]) ? 's' : ''}"><i class="oi ${k}" aria-hidden="true"></i>${tm[k] || 0}</span>`).join('')}</span>`;
  const team = (tm) => {
    const ps = g.players.filter((p) => p.team === tm.id);
    return `<section class="a-panel a-sb${g.remake ? ' rmk' : ''}" aria-label="${tm.id === 100 ? TX('Équipe bleue', 'Blue team') : TX('Équipe rouge', 'Red team')}"><header class="a-sb-h ${g.remake ? 'rmk' : tm.win ? 'win' : 'loss'}"><b>${g.remake ? 'Remake' : tm.win ? TX('Victoire', 'Victory') : TX('Défaite', 'Defeat')}</b><span>${tm.id === 100 ? TX('côté bleu', 'blue side') : TX('côté rouge', 'red side')}</span>
        ${objs(tm)}
        <span class="a-sb-bans" aria-label="${TX('Champions bannis', 'Bans')}">${(tm.bans || []).map((k) => { const c = Object.entries(DDN.champs).find(([, v]) => v.k === k); return c ? portrait(c[0], 20) : ''; }).join('')}</span>
        <span class="a-sb-tk">${kdaH(tm.kills, tm.deaths, tm.assists)}<small>${kfmt(tm.gold)} ${TX('or', 'gold')}</small></span></header>
      <ul class="a-sb-l">${ps.map(prow).join('')}</ul></section>`;
  };
  if (g.players.length > 10) {
    // Arena : duos classes de la 1re a la 8e place
    const subs = [...new Set(g.players.map((p) => p.sub))].sort((a, b) => (g.players.find((p) => p.sub === a).placement || 9) - (g.players.find((p) => p.sub === b).placement || 9));
    t.innerHTML = subs.map((sb) => { const ps = g.players.filter((p) => p.sub === sb); const pl = ps[0].placement;
      return `<section class="a-panel a-sb"><header class="a-sb-h ${pl <= 4 ? 'win' : 'loss'}"><b>${ord(pl, true)} place</b><span class="a-sb-tk">${kdaH(ps.reduce((n, p) => n + p.k, 0), ps.reduce((n, p) => n + p.d, 0), ps.reduce((n, p) => n + p.a, 0))}</span></header><ul class="a-sb-l">${ps.map(prow).join('')}</ul></section>`; }).join('');
  } else {
    const teams = g.teams.length ? g.teams.slice().sort((a) => (a.id === me.team ? -1 : 1)) : [{ id: 100 }, { id: 200 }];
    t.innerHTML = teams.map(team).join('') + `<p class="a-sb-leg">${OBJ_ICONS.map(([k, l]) => `<span><i class="oi ${k}" aria-hidden="true"></i>${l}</span>`).join('')}</p>`;
  }
  // rangs des 10 joueurs (une requete chacun, en arriere-plan)
  const pus = g.players.map((p) => p.puuid).filter((p) => p && !(p in rankCache));
  const fill = () => t.querySelectorAll('.rk[data-pu]').forEach((el) => { const r = rankCache[el.dataset.pu]; if (r && r.tier) el.innerHTML = `${rankImg(r.tier)} ${esc(rankShort(r.tier, r.div))}`; });
  fill();
  if (pus.length) api(`/api/ranks?region=${reg}&puuids=${pus.join(',')}`).then((r) => { Object.assign(rankCache, r); fill(); }).catch(() => {});
}
// onglets « Par joueur », « Détails », « Runes » : memes panneaux que le reste du site (a-panel, a-ptiles, a-tbl)
const ptile = (lab, val, cls = '') => `<li><small>${lab}</small><b class="num ${cls}">${val}</b></li>`;
const upDown = (x) => (x > 0 ? 'up' : x < 0 ? 'down' : '');
function gLoadout(t, g, me0) {
  let sel = me0.puuid;
  const draw = () => {
    const p = g.players.find((x) => x.puuid === sel) || me0;
    const nm = esc((DDN.champs[p.champ] || {}).n || p.champ);
    const maxC = Math.max(1, ...p.casts);
    // achats regroupes par minute
    const groups = [];
    (p.build || []).forEach(([it, s]) => { const m = Math.floor(s / 60); const last = groups[groups.length - 1]; if (last && last.m === m) last.items.push(it); else groups.push({ m, items: [it] }); });
    const skills = (p.skills || []).map((s) => 'QWER'[s - 1] || '').join('');
    const pings = Object.entries(p.pings || {}).filter(([, n]) => n > 0).sort((a, b) => b[1] - a[1]);
    const l = p.lane;
    const pick = (tm, lab) => `<div class="a-seg a-gwho" role="group" aria-label="${lab}">${g.players.filter((x) => x.team === tm).map((x) => `<button type="button" data-pu="${esc(x.puuid)}" aria-pressed="${x.puuid === sel}">${portrait(x.champ, 24)}<span>${esc(x.name)}</span></button>`).join('')}</div>`;
    // titres « X de Ahri » / « Ahri's X »
    const of = (fr, en) => (EN ? `${nm}'s ${en}` : `${fr} ${de(nm)}`);
    const lane = l ? aPanel('g-lane', of('Phase de lane', 'laning phase'), TX(`contre ${esc((DDN.champs[l.opp] || {}).n || l.opp || '')}, à 15 min`, `vs ${esc((DDN.champs[l.opp] || {}).n || l.opp || '')}, at 15 min`), `<ul class="a-ptiles">${[
      l.csd15 != null ? ptile(TX('Écart de sbires', 'CS diff'), sg(l.csd15), upDown(l.csd15)) : '',
      l.gd15 != null ? ptile(TX("Écart d'or", 'Gold diff'), sg(l.gd15), upDown(l.gd15)) : '',
      l.xpd15 != null ? ptile(TX("Écart d'XP", 'XP diff'), sg(l.xpd15), upDown(l.xpd15)) : '',
      l.lvl2First != null ? ptile(`${TX('Premier niveau 2', 'First to level 2')}${p.lvl2 ? ` (${mmss(p.lvl2)})` : ''}`, l.lvl2First ? TX('Oui', 'Yes') : TX('Non', 'No'), l.lvl2First ? 'up' : 'down') : '',
    ].join('')}</ul>`, '', 'h3') : '';
    const vision = aPanel('g-vis', of('Vision', 'vision'), '', `<ul class="a-ptiles">${ptile(TX('Balises posées', 'Wards placed'), p.wards)}${ptile(TX('Balises détruites', 'Wards destroyed'), p.wardsKilled)}${ptile(TX('Balises de contrôle', 'Control wards'), p.ctrl)}${ptile(TX('Vision par minute', 'Vision per minute'), nf(p.vision / g.mins, 2))}</ul>`, '', 'h3');
    const pace = aPanel('g-pace', of('Rythme', 'pace'), TX('par minute de jeu', 'per minute of game time'), `<ul class="a-ptiles">${ptile(TX('Sbires', 'CS'), nf(p.cs / g.mins, 1))}${ptile(TX('Dégâts', 'Damage'), nf(p.dmg / g.mins))}${ptile(TX('Or', 'Gold'), nf(p.gold / g.mins))}${ptile('Solo kills', p.solo)}</ul>`, '', 'h3');
    const castT = TX(`Sorts lancés par ${nm}`, `${nm}'s ability casts`);
    const casts = aPanel('g-casts', castT, '', aTbl(castT, [[TX('Sort', 'Spell')], [TX('Lancers', 'Casts'), H_N]], [
      ...p.casts.map((n, i) => `<tr><th scope="row"><kbd class="a-key">${'QWER'[i]}</kbd></th><td class="n"><span class="a-cell"><span class="num">${nf(n)}</span><i class="a-bar" style="--v:${Math.round((n / maxC) * 100)}" aria-hidden="true"></i></span></td></tr>`),
      ...p.spells.map((s, i) => `<tr><th scope="row"><span class="a-nm"><span class="a-ics">${spellI(s)}</span><span>${esc(SPELL_FR[(DDN.spells[s] || '')] || TX('Sort d\'invocateur', 'Summoner spell'))}</span></span></th><td class="n num">${nf(p.scasts[i])}</td></tr>`),
    ]), '', 'h3');
    const pg = pings.length ? aPanel('g-pings', of('Pings', 'pings'), '', aTbl(of('Pings', 'pings'), [['Ping'], [TX('Nombre', 'Count'), H_N]], pings.map(([k, n]) => `<tr><th scope="row">${esc(k)}</th><td class="n num">${nf(n)}</td></tr>`)), '', 'h3') : '';
    const buy = groups.length ? aPanel('g-buy', of('Ordre d\'achat', 'build path'), TX('objets regroupés par minute', 'items grouped by minute'), `<ol class="a-bo">${groups.map((gr) => `<li><span class="a-ics">${gr.items.map((it) => itemImg(it)).join('')}</span><small>${gr.m === 0 ? TX('Départ', 'Start') : gr.m + ' min'}</small></li>`).join('')}</ol>`, '', 'h3') : '';
    const sk = skills ? aPanel('g-skills', of('Ordre des compétences', 'skill order'), '', lvlGrid(skills), '', 'h3') : '';
    t.innerHTML = `<div class="a-controls a-gpick">${pick(100, TX('Équipe bleue', 'Blue team'))}${pick(200, TX('Équipe rouge', 'Red team'))}</div>
      <div class="a-panels">${lane}${vision}${pace}</div>
      <div class="a-panels">${casts}${pg}</div>${buy}${sk}`;
    t.querySelectorAll('.a-gwho button').forEach((b) => b.addEventListener('click', () => { sel = b.dataset.pu; draw(); }));
  };
  draw();
}
const DETAIL_ROWS = [
  ['Combat', [['Kills', 'k', 'max'], [TX('Morts', 'Deaths'), 'd', 'min'], [TX('Assistances', 'Assists'), 'a', 'max'], ['Solo kills', 'solo', 'max'], [TX('Participation (%)', 'Kill participation (%)'), 'kp', 'max']]],
  [TX('Dégâts', 'Damage'), [[TX('Aux champions', 'To champions'), 'dmg', 'max', kfmt], [TX('Aux objectifs', 'To objectives'), 'dmgObj', 'max', kfmt], [TX('Subis', 'Taken'), 'taken', 'max', kfmt], [TX('Soins', 'Healing'), 'heal', 'max', kfmt], [TX('Part des dégâts (%)', 'Damage share (%)'), 'dshare', 'max'], [TX('Contrôle (s)', 'Crowd control (s)'), 'cc', 'max']]],
  ['Vision', [[TX('Score de vision', 'Vision score'), 'vision', 'max'], [TX('Balises posées', 'Wards placed'), 'wards', 'max'], [TX('Balises détruites', 'Wards destroyed'), 'wardsKilled', 'max'], [TX('Balises de contrôle', 'Control wards'), 'ctrl', 'max']]],
  [TX('Revenus', 'Income'), [[TX('Or gagné', 'Gold earned'), 'gold', 'max', kfmt], [TX('Sbires', 'Minions'), 'minions', 'max'], [TX('Monstres', 'Monsters'), 'jungle', 'max'], ['Total CS', 'cs', 'max'], [TX('Plaques de tour', 'Tower plates'), 'plates', 'max'], [TX('Part de l\'or (%)', 'Gold share (%)'), 'gshare', 'max']]],
  [TX('Phase de lane', 'Laning phase'), [[TX('Or à 15 min (écart)', 'Gold diff @15'), (p) => (p.lane ? p.lane.gd15 : null), 'max', sg], [TX('XP à 15 min (écart)', 'XP diff @15'), (p) => (p.lane ? p.lane.xpd15 : null), 'max', sg], [TX('CS à 15 min (écart)', 'CS diff @15'), (p) => (p.lane ? p.lane.csd15 : null), 'max', sg], [TX('CS à 10 min', 'CS @10'), 'cs10', 'max']]],
  [TX('Par minute', 'Per minute'), [['CS/min', (p, g) => p.cs / g.mins, 'max', (x) => nf(x, 1)], [TX('Or/min', 'Gold/min'), (p, g) => p.gold / g.mins, 'max', (x) => nf(x)], [TX('Dégâts/min', 'Damage/min'), (p, g) => p.dmg / g.mins, 'max', (x) => nf(x)], ['Vision/min', (p, g) => p.vision / g.mins, 'max', (x) => nf(x, 2)]]],
  [TX('Note', 'Rating'), [[TX('Score ATMapp /100', 'ATMapp score /100'), 'score', 'max'], ['Place', 'place', 'min']]],
];
function gDetails(t, g, me) {
  const ps = g.teams.length ? [...g.players.filter((p) => p.team === 100), ...g.players.filter((p) => p.team === 200)] : g.players;
  const body = DETAIL_ROWS.map(([sec, list]) => `<tbody>${list.map(([lab, k, best, fmt], i) => {
    const vals = ps.map((p) => (typeof k === 'function' ? k(p, g) : p[k]));
    const ok = vals.filter((v) => v != null);
    const b = ok.length ? (best === 'max' ? Math.max(...ok) : Math.min(...ok)) : null;
    return `<tr>${i === 0 ? `<th scope="rowgroup" rowspan="${list.length}" class="a-dt-sec">${sec}</th>` : ''}<th scope="row" class="a-dt-lab">${lab}</th>${vals.map((v, j) => `<td class="n${v === b ? ' best' : ''}${ps[j].puuid === me.puuid ? ' me' : ''}">${v == null ? '' : fmt ? fmt(v) : nf(v, v % 1 ? 1 : 0)}</td>`).join('')}</tr>`;
  }).join('')}</tbody>`).join('');
  const head = `<thead><tr><th scope="col"></th><th scope="col">Stat</th>${ps.map((p) => `<th scope="col" class="n${p.puuid === me.puuid ? ' me' : ''}">${portrait(p.champ, 24)}<small>${esc(p.name)}</small></th>`).join('')}</tr></thead>`;
  const fs = TX('Chercher une stat', 'Find a stat');
  t.innerHTML = `<section class="a-panel" aria-labelledby="g-dt-t"><header class="a-panel-h"><div><h2 class="a-panel-t" id="g-dt-t">${TX('Les 10 joueurs, stat par stat', 'All 10 players, stat by stat')}</h2><p class="a-panel-s">${TX('équipe bleue puis rouge · la meilleure valeur de chaque ligne en gras', 'blue team then red · best value in each row in bold')}</p></div>
      <div class="a-panel-c"><label class="sr-only" for="dtq">${fs}</label><input class="a-input" id="dtq" type="search" placeholder="${fs}"></div></header>
    <div class="a-panel-b a-dt-w"><table class="a-tbl a-dt"><caption>${TX('Stats des 10 joueurs de la partie', 'Stats for all 10 players in the game')}</caption>${head}${body}</table></div></section>`;
  $('#dtq').addEventListener('input', (e) => { const q = e.target.value.toLowerCase(); t.querySelectorAll('.a-dt tbody tr').forEach((tr) => { const l = tr.querySelector('.a-dt-lab'); tr.hidden = !!q && !(l && l.textContent.toLowerCase().includes(q)); }); });
}
function gRunes(t, g, me) {
  const row = (p) => `<tr${p.puuid === me.puuid ? ' class="me"' : ''}><th scope="row"><span class="a-nm">${portrait(p.champ, 28)}<span>${esc(p.name)}<small class="a-g"> ${esc((DDN.runes[p.runes.perks[0]]) || '')}</small></span></span></th>
    <td><span class="a-ics a-rp">${runeImg(p.runes.perks[0], 'ks')}${p.runes.perks.slice(1, 4).map((x) => runeImg(x)).join('')}</span></td>
    <td><span class="a-ics a-rp">${runeImg(p.runes.sub, 'st')}${p.runes.perks.slice(4, 6).map((x) => runeImg(x)).join('')}</span></td>
    <td data-pri="2" class="a-g">${(p.runes.shards || []).map((x) => esc(SHARD_FR[x] || x)).join(', ')}</td></tr>`;
  const teams = g.teams.length ? [[100, TX('Runes de l\'équipe bleue', 'Blue team runes')], [200, TX('Runes de l\'équipe rouge', 'Red team runes')]] : [[null, TX('Runes des joueurs', 'Player runes')]];
  t.innerHTML = teams.map(([tm, title], i) => { const ps = g.players.filter((p) => tm == null || p.team === tm); return aPanel(`g-rp${i}`, title, '', aTbl(title, [[TX('Joueur', 'Player')], [TX('Arbre principal', 'Primary tree')], [TX('Arbre secondaire', 'Secondary tree')], [TX('Fragments', 'Shards'), ' data-pri="2"']], ps.map(row))); }).join('');
}

// ---------------------------------------------------------------- classements
async function ladderPage(reg, queue, retried) {
  reg = REG[reg] ? reg : region;
  queue = queue === 'flex' ? 'flex' : 'solo';
  document.title = TX('Classement LoL : meilleurs joueurs | ATMapp', 'LoL leaderboard: top players | ATMapp');
  const qn = queue === 'solo' ? 'Solo/Duo' : 'Flex';
  const my = NAV; await ddNames(); if (my !== NAV) return;
  view.innerHTML = `<article class="seo">${hx('Yone', '', `<h1 tabindex="-1">${TX(`Classement ${REG[reg]}\u00a0: Challenger et Grand maître`, `${REG[reg]} leaderboard: Challenger and Grandmaster`)}</h1><div class="answer"><p>${TX(`Les 100 meilleurs joueurs ${qn} du serveur, relus par Riot toutes les 30 minutes.`, `The server's top 100 ${qn} players, refreshed from Riot every 30 minutes.`)}</p></div>
    <nav class="ld-nav" aria-label="${TX('Serveur et file', 'Server and queue')}"><label class="sr-only" for="lreg">${TX('Serveur', 'Server')}</label><select class="a-select" id="lreg">${Object.keys(REG).map((r) => `<option value="${r}"${r === reg ? ' selected' : ''}>${REG[r]}</option>`).join('')}</select><span class="a-seg">${['solo', 'flex'].map((q) => `<a href="/ladder/${reg}/${q}"${q === queue ? ' aria-current="page"' : ''}>${q === 'solo' ? 'Solo/Duo' : 'Flex'}</a>`).join('')}</span></nav>`)}
    <div id="lad">${skelPanel('', '', 12)}</div></article>`;
  $('#lreg').addEventListener('change', (e) => go(`/ladder/${e.target.value}/${queue}`));
  let d;
  try { d = await api(`/api/ladder?region=${reg}&queue=${queue}`); } catch (e) { $('#lad').innerHTML = `<section class="nf" role="alert"><h2>${TX('Classement indisponible', 'Leaderboard unavailable')}</h2><p>${esc(e.message)}</p></section>`; return; }
  const me = typeof meGet === 'function' ? meGet() : null;
  const isMe = (r) => me && r.name && me.name === r.name && me.tag === r.tag;
  const V = TX('V', 'W'), D = TX('D', 'L');
  // meme podium et memes lignes que /ladder (Rust home::podium)
  const wr = (r) => (r.w + r.l ? (r.w * 100) / (r.w + r.l) : 0), cl = (r) => wrClass(wr(r), r.w + r.l), wl = (r) => `${nf(r.w)} ${V} / ${nf(r.l)} ${D}`;
  const av = (r, px) => (r.icon != null ? `<img class="pl-av" src="${img('profileicon', r.icon)}" alt="" width="${px}" height="${px}" loading="lazy">` : `<span class="pl-av" style="width:${px}px;height:${px}px"></span>`);
  const nm = (r) => (r.name ? `<a href="/p/${reg}/${idPath(r.name + '#' + r.tag)}">${esc(r.name)}</a>` : TX('Riot ID non résolu', 'Riot ID not resolved')) + (isMe(r) ? ` <span class="a-chip accent">${TX('toi', 'you')}</span>` : '');
  const tag = (r) => (r.tag ? `<small>#${esc(r.tag)}</small>` : '<small></small>');
  const lp = (r) => `<span class="pl-lp num"><img src="/ranks/mini/${r.tier}.svg" alt="" width="24" height="22">${nf(r.lp)} LP</span>`;
  const pod = `<ol class="pod">${d.rows.slice(0, 3).map((r, i) => `<li class="p${i + 1}"><span class="pl-k">#${i + 1}</span>${av(r, 72)}<b class="pl-n">${nm(r)}</b>${tag(r)}${lp(r)}<small class="num">${wl(r)} · <b class="${cl(r)}">${pctTxt(wr(r))}</b></small></li>`).join('')}</ol>`;
  $('#lad').innerHTML = `<section class="a-panel hb ld" aria-labelledby="p-lad"><header class="hb-h"><h2 id="p-lad">${qn} <em>${REG[reg]}</em></h2><p class="hb-s">${plur(d.rows.length, TX('joueur', 'player'))} · ${TX('Challenger et Grand maître', 'Challenger and Grandmaster')}</p></header>${pod}
    <table class="a-tbl pl-t"><caption>${TX(`Classement ${qn} ${REG[reg]}`, `${REG[reg]} ${qn} leaderboard`)}</caption><thead><tr><th scope="col" class="n a-rk">#</th><th scope="col">${TX('Joueur', 'Player')}</th><th scope="col">LP</th><th scope="col">${TX('Victoires, défaites et winrate', 'Wins, losses and win rate')}</th><th scope="col" data-pri="2">${TX('Rang', 'Rank')}</th></tr></thead><tbody>
    ${d.rows.slice(3).map((r, i) => `<tr${isMe(r) ? ' class="me"' : ''}><td class="n a-rk">${i + 4}</td><th scope="row"><span class="pl">${av(r, 40)}<span><b>${nm(r)}</b>${tag(r)}</span></span></th><td>${lp(r)}</td><td class="pl-w"><span class="num"><b class="${cl(r)}">${pctTxt(wr(r))}</b><small>${wl(r)}</small></span><i class="pl-b ${cl(r)}" style="--w:${wr(r).toFixed(1)}%" aria-hidden="true"></i></td><td data-pri="2">${esc(TIER[r.tier] || r.tier)}</td></tr>`).join('')}</tbody></table></section>
    <p class="fresh">${TX('Les Riot ID viennent de l\'annuaire d\'ATMapp ; ceux des 25 premiers sont demandés à Riot (la clé limite le nombre de requêtes).', 'Riot IDs come from the ATMapp directory. For the top 25 we ask Riot directly (the API key limits how many requests we can make).')}</p>`;
  // 1re visite d'un serveur : les noms du top 25 arrivent en arriere-plan, on relit le classement une fois
  const here = location.pathname;
  if (!retried && d.rows.slice(0, 25).some((r) => !r.name)) setTimeout(() => { if (location.pathname === here) ladderPage(reg, queue, true); }, 60000);
}
// ---------------------------------------------------------------- regarder (parties en cours du haut du classement)
// Refonte /watch (maquette validee par Edwin, 2026-12-15) : styles dans refonte-watch.css (classes .rw-*).
// Bibliotheque de videos de Challengers : toutes les videos des chaines de donnees/chaines-youtube.txt
let rwVidTotal = null;
const rwKpiVid = () => (rwVidTotal ? `<li id="rw-kv"><span>${TX('Vidéos dans la bibliothèque', 'Videos in the library')}</span><b class="num">${nf(rwVidTotal)}</b></li>` : '');
// carte compacte : art du champion en haut, champion et adversaire, puis serveur, rang, poste et patch ; clic = lecteur YouTube (bindVideos)
function rwVidCard(v) {
  const cn = (id) => (DDN && DDN.champs[id] ? DDN.champs[id].n : id);
  const k = v.champ && DDN && DDN.champs[v.champ] ? DDN.champs[v.champ].k : 0;
  const art = k ? `/api/skin/tile/${k}/${k}000` : `https://i.ytimg.com/vi/${esc(v.id)}/mqdefault.jpg`;
  const meta = [[REG[v.reg] || (v.reg || '').toUpperCase(), v.tier ? TIER[v.tier] || v.tier : ''].filter(Boolean).join(' '), ROLE_FR[v.role] || '', v.patch ? `patch ${v.patch}` : ''].filter(Boolean).join(' · ');
  const who = v.champ ? `<b>${esc(cn(v.champ))}</b>${v.vs ? `<small>${TX('contre', 'vs')} ${esc(cn(v.vs))} ${portrait(v.vs, 24)}</small>` : ''}` : `<b>${esc(v.title)}</b>`;
  return `<button class="vid wt-v" type="button" data-yt="${esc(v.id)}" title="${esc(v.title)}"><img src="${art}" alt="" loading="lazy"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4l13 8-13 8z"/></svg><span>${who}${meta ? `<small>${esc(meta)}</small>` : ''}</span></button>`;
}
async function vidHub(q) {
  const el = $('#vhub'); if (!el) return;
  let r; try { r = await api(`/api/videos?limit=12${q ? '&champ=' + encodeURIComponent(q) : ''}`); } catch (e) { return; }
  if (!$('#vhub')) return;
  // bibliotheque vide : pas de section (elle se remplit seule depuis les chaines choisies)
  if (!r.total) { el.innerHTML = ''; return; }
  if (!q) { rwVidTotal = r.total; const k = $('#rw-kpi'); if (k && !$('#rw-kv')) k.insertAdjacentHTML('beforeend', rwKpiVid()); }
  const champs = Object.entries(DDN ? DDN.champs : {}).sort((a, b) => a[1].n.localeCompare(b[1].n));
  const cn = q && DDN && DDN.champs[q] ? DDN.champs[q].n : q;
  el.innerHTML = `<section class="band" style="--h:328" aria-labelledby="vh-t"><header class="band-h"><div><h2 id="vh-t">${TX(`Vidéos de Challengers${q ? ' sur ' + esc(cn) : ''}`, `Challenger videos${q ? ' on ' + esc(cn) : ''}`)}</h2><p>${TX(`${plur(r.total, 'vidéo')} dans la bibliothèque${r.running ? ' · mise à jour en cours' : ''}`, `${plur(r.total, 'video')} in the library${r.running ? ' · updating' : ''}`)}</p></div>
      <div class="wt-c"><label class="sr-only" for="vq">Champion</label><select class="a-select" id="vq"><option value="">${TX('Les plus récentes', 'Most recent')}</option>${champs.map(([id, c]) => `<option value="${esc(id)}"${id === q ? ' selected' : ''}>${esc(c.n)}</option>`).join('')}</select>
      ${inApp ? `<button class="a-btn" id="vre" type="button">${TX('Mettre à jour', 'Update')}</button>` : ''}</div></header>
    ${r.videos.length ? `<div class="wt-vs">${r.videos.map(rwVidCard).join('')}</div>` : `<p>${TX(`Aucune vidéo de ${esc(cn)} dans la bibliothèque.`, `No ${esc(cn)} videos in the library.`)}</p>`}</section>`;
  bindVideos(el);
  $('#vq').addEventListener('change', (e) => vidHub(e.target.value));
  const re = $('#vre'); if (re) re.addEventListener('click', async () => { re.disabled = true; re.textContent = TX('Mise à jour…', 'Updating…'); await api('/api/videos/refresh'); setTimeout(() => vidHub(q), 8000); });
}
// duree d'une partie : bornee a 0 (horloge Riot en avance ou partie pas encore chargee), « moins d'1 min » sous 60 s
const rwDur = (g) => {
  const s = Math.max(0, g.start ? (Date.now() - g.start) / 1000 : g.length || 0);
  return s < 60 ? TX('moins d\'1 min', 'under 1 min') : `${Math.floor(s / 60)} min`;
};
async function watchPage(reg) {
  reg = REG[reg] ? reg : region;
  document.title = TX('Regarder | ATMapp', 'Watch | ATMapp');
  const my = NAV; await ddNames(); if (my !== NAV) return;
  view.innerHTML = `<article class="seo wt">${hx('Ashe', '', `<h1 tabindex="-1">${TX(`Parties en cours du top ${REG[reg]}`, `Live games from the ${REG[reg]} top`)}</h1><div class="answer"><p>${TX('Les parties en cours des 20 meilleurs joueurs du serveur, puis des 30 suivants sur demande. Plus bas : la bibliothèque de vidéos de Challengers.', 'Games in progress for the server\'s top 20 players, then the next 30 on request. Further down: the Challenger video library.')}</p></div>
      <div class="wt-c"><label class="sr-only" for="wreg">${TX('Serveur', 'Server')}</label><select class="a-select" id="wreg" data-dd="region">${Object.keys(REG).map((r) => `<option value="${r}"${r === reg ? ' selected' : ''}>${REG[r]}</option>`).join('')}</select>
      <button class="a-btn" id="wre" type="button">${TX('Actualiser', 'Refresh')}</button></div>`)}
    <div id="wl">${skelPanel(TX('Parties en cours', 'Live games'), TX('Recherche des parties en cours.', 'Looking for live games.'), 4)}</div><div id="vhub"></div></article>`;
  $('#wreg').addEventListener('change', (e) => go(`/watch/${e.target.value}`));
  $('#wre').addEventListener('click', () => watchPage(reg));
  // les videos se posent quand le bloc des parties a sa hauteur finale : rien ne saute dans l'ecran
  apiWarm('/api/videos?limit=12');
  await watchGames(reg);
  if ($('#vhub')) vidHub('');
}
async function watchGames(reg) {
  const msg = (title, text) => `<section class="nf" role="status"><h2>${title}</h2><p>${text}</p></section>`;
  let d;
  try { d = await api(`/api/watch?region=${reg}`); } catch (e) { $('#wl').innerHTML = msg(TX('Parties indisponibles', 'Games unavailable'), esc(e.message)); return; }
  // aucun joueur lu : le classement du serveur n'a pas repondu (pas « 0 partie en cours »), les videos restent dessous
  if (!d.checked && !d.games.length) { $('#wl').innerHTML = msg(TX('Parties en cours indisponibles', 'Live games unavailable'), TX(`Riot n'a pas envoyé le classement ${REG[reg]}. Réessaie dans quelques minutes.`, `Riot didn't send the ${REG[reg]} ladder. Try again in a few minutes.`)); return; }
  // joueur masque (nom vide) : jamais de nom ni de LP qui permettrait de le retrouver (regles Riot)
  // variante B (choix d'Edwin) : les 10 portraits de l'ecran de chargement, bleus au-dessus, rouges en dessous
  const cn = (id) => (DDN && DDN.champs[id] ? DDN.champs[id].n : id);
  // Arena et autres modes sans 2 equipes de 5 : une seule grille, sans VS
  const is5v5 = (g) => g.participants.filter((p) => p.team === 100).length === 5 && g.participants.filter((p) => p.team === 200).length === 5;
  const side = (g, t) => `<ol class="rw-ls ${t === 100 ? 'blue' : t === 200 ? 'red' : 'all'}"${t ? ` aria-label="${t === 100 ? TX('Équipe bleue', 'Blue team') : TX('Équipe rouge', 'Red team')}"` : ''}>${g.participants.filter((p) => t == null || p.team === t).map((p) => `<li${p.champ ? ` style="--rw-ld:url('/api/loading/${encodeURIComponent(p.champ)}')"` : ''}><span>${p.name ? `<b>${esc(p.name)}</b>` : `<i>${TX('Joueur masqué', 'Hidden player')}</i>`}<small>${esc(cn(p.champ || ''))}</small>${p.name && p.top ? `<small class="rw-chal num"><img src="/ranks/mini/${esc(p.top.tier)}.svg" alt="${esc(TIER[p.top.tier] || '')}" width="18" height="16">${nf(p.top.lp)} LP</small>` : ''}</span></li>`).join('')}</ol>`;
  const row = (g) => {
    const star = g.participants.find((p) => p.top && p.name) || g.participants.find((p) => p.name) || g.participants[0];
    return `<li class="wt-g"><div class="rw-gi"><b class="num">${rwDur(g)}</b><small>${esc(QUEUE_FR[g.queue] || g.mode || '')}</small>${g.avgLp ? `<small class="num">${TX(`${nf(g.avgLp)} LP en moyenne`, `${nf(g.avgLp)} LP average`)}</small>` : ''}<small>${TX(`${plur(g.known, 'joueur')} du top`, `${plur(g.known, 'top player')}`)}</small>
        <div class="rw-ga">${inApp ? `<button class="a-btn primary" type="button" data-pu="${esc(star.puuid)}" data-n="${esc(star.name + '#' + star.tag)}">${TX('Regarder', 'Spectate')}</button>` : ''}<a class="a-btn" href="/live/${reg}/${idPath(star.name + '#' + star.tag)}">${TX('Détails', 'Details')}</a></div></div>
        ${is5v5(g) ? `<div class="wt-t">${side(g, 100)}<span aria-hidden="true">VS</span>${side(g, 200)}</div>` : side(g, null)}</li>`;
  };
  // 20 premiers joueurs, puis « Voir plus » : les 30 suivants ne sont demandes qu'au clic (serveur : basse priorite, 5 min)
  let games = d.games.slice(), checked = d.checked;
  const draw = (more) => {
    const lps = games.map((g) => g.avgLp).filter(Boolean);
    const avg = lps.length ? Math.round(lps.reduce((a, b) => a + b, 0) / lps.length) : 0;
    $('#wl').innerHTML = `<ul class="fx" id="rw-kpi"><li><span>${TX('Parties en cours', 'Live games')}</span><b class="num">${nf(games.length)}</b></li><li><span>${TX('Joueurs suivis', 'Players tracked')}</span><b class="num">${nf(checked)}</b></li>${avg ? `<li><span>${TX('LP moyen', 'Average LP')}</span><b class="num">${nf(avg)}</b></li>` : ''}${rwKpiVid()}</ul>
    <section class="nf" aria-labelledby="wl-t"><h2 id="wl-t">${games.length ? TX(`${plur(games.length, 'partie')} en cours parmi le top ${checked} ${REG[reg]}`, `${plur(games.length, 'live game')} among the ${REG[reg]} top ${checked}`) : TX('Aucune partie en cours', 'No live games')}</h2>
    <p>${games.length ? TX('Les joueurs qui masquent leur nom restent masqués.', 'Players who hide their name stay hidden.') : TX(`Aucun des ${checked} premiers joueurs ${REG[reg]} n'est en partie en ce moment.`, `None of the top ${checked} ${REG[reg]} players are in a game right now.`)}</p>
    ${games.length ? `<ol class="rw-games">${games.map(row).join('')}</ol>` : ''}
    ${more ? `<button class="a-btn rw-more" id="wmore" type="button">${TX('Voir plus (joueurs 21 à 50)', 'Show more (players 21 to 50)')}</button>` : ''}</section>`;
    bindSpec();
    const mb = $('#wmore');
    if (mb) mb.addEventListener('click', async () => {
      mb.disabled = true; mb.textContent = TX('Recherche…', 'Searching…');
      let m;
      try { m = await api(`/api/watch?region=${reg}&more=1`); } catch (e) { mb.disabled = false; mb.textContent = e.message; return; }
      const ids = new Set(games.map((g) => g.id));
      games = games.concat(m.games.filter((g) => !ids.has(g.id)));
      checked += m.checked;
      draw(false);
    });
    // aucun des 20 premiers en partie : on cherche tout de suite parmi les 30 suivants plutot qu'une page vide
    if (mb && !games.length) mb.click();
  };
  const bindSpec = () => view.querySelectorAll('[data-pu]').forEach((b) => b.addEventListener('click', async () => {
    b.disabled = true; b.textContent = TX('Lancement…', 'Launching…');
    const ok = await appCall('spectate', { puuid: b.dataset.pu, name: b.dataset.n });
    b.textContent = ok ? TX('Lancé dans League', 'Opened in League') : TX('Client League fermé ?', 'League client closed?'); b.disabled = false;
  }));
  draw(d.more);
}

// ---------------------------------------------------------------- equipes et joueurs pros
const PRO_REG = { EUW: 'euw1', EUNE: 'eun1', NA: 'na1', KR: 'kr', BR: 'br1', LAN: 'la1', LAS: 'la2', OCE: 'oc1', TR: 'tr1', JP: 'jp1', VN: 'vn2', TW: 'tw2' };
const ROLE_OF = { Top: 'TOP', Jungle: 'JUNGLE', Mid: 'MIDDLE', Bot: 'BOTTOM', Support: 'UTILITY' };
let prosCache = null;
async function prosPage(league) {
  document.title = 'Pros | ATMapp';
  const my = NAV; await ddNames(); if (my !== NAV) return;
  view.innerHTML = `<article class="seo">${hx('Azir', '', `<h1 tabindex="-1">${TX('Équipes pros', 'Pro teams')}</h1><div class="answer"><p>${TX('Effectifs de l\'année et comptes classés des joueurs (source : Leaguepedia).', 'This year\'s rosters and the players\' ranked accounts (source: Leaguepedia).')}</p></div>`)}<div id="pros">${skelPanel(TX('Chargement des équipes', 'Loading teams'), TX('La première fois : quelques secondes.', 'Takes a few seconds the first time.'), 10)}</div></article>`;
  let d;
  try { d = prosCache || (prosCache = await api('/api/pros')); } catch (e) { $('#pros').innerHTML = `<section class="nf"><p>${esc(e.message)}</p></section>`; return; }
  const lgs = (d.leagues || []).filter((l) => l.teams && l.teams.length);
  if (!lgs.length) { $('#pros').innerHTML = `<section class="nf">${TX('<h2>Liste indisponible</h2><p>Leaguepedia n\'a pas répondu. Réessaie dans un moment.</p>', '<h2>List unavailable</h2><p>Leaguepedia didn\'t respond. Try again in a moment.</p>')}</section>`; return; }
  const cur = lgs.find((l) => l.key === league) || lgs[0];
  const acc = (a) => { const reg = PRO_REG[a.region]; const label = `${esc(a.name)}${a.tag ? '#' + esc(a.tag) : ''} (${esc(a.region)})`; return `<small>${reg && a.tag ? `<a href="/p/${reg}/${idPath(a.name + '#' + a.tag)}">${label}</a>` : label}</small>`; };
  // meme tableau que la page du serveur (seo/hubs.rs pros), avec les comptes de chaque joueur
  const pl = (p) => `<span class="tm-p">${p.photo ? `<img class="rf-ph" src="${esc(p.photo)}" alt="" width="36" height="36" loading="lazy">` : ''}<span title="${esc([(p.real || '').replace(/&nbsp;/g, ' ').replace(/&amp;/g, '&'), p.country].filter(Boolean).join(' · '))}"><b>${esc(p.id)}</b>${(p.accounts || []).slice(0, 3).map(acc).join('')}</span></span>`;
  $('#pros').innerHTML = `<div class="a-controls wt-c"><nav class="a-seg" aria-label="${TX('Ligues', 'Leagues')}">${lgs.map((l) => `<a href="/pros/${l.key}"${l === cur ? ' aria-current="page"' : ''}>${l.key}</a>`).join('')}</nav>
    <input class="a-input" id="pq" type="search" placeholder="${TX('Chercher une équipe ou un joueur', 'Find a team or player')}" aria-label="${TX('Chercher une équipe ou un joueur', 'Find a team or player')}"></div>
    <table class="a-tbl tm"><caption>${esc(cur.name || cur.key)}</caption><thead><tr><th scope="col">${TX('Équipe', 'Team')}</th>${Object.entries(ROLE_OF).map(([r, k]) => `<th scope="col">${roleSvg(k)}${r}</th>`).join('')}<th scope="col">Staff</th></tr></thead><tbody>
    ${cur.teams.map((t) => `<tr data-q="${esc([t.name, ...t.players.map((p) => `${p.id} ${p.real || ''}`)].join(' ').toLowerCase())}"><th scope="row"><span class="tm-n">${t.logo ? `<img src="${esc(t.logo)}" alt="" width="44" height="44" loading="lazy" onerror="this.remove()">` : ''}<span><b>${esc(t.name)}</b><small>${esc(t.short || '')}</small></span></span></th>${Object.keys(ROLE_OF).map((r) => `<td data-r="${r}">${t.players.filter((p) => p.role === r).map(pl).join('')}</td>`).join('')}<td data-r="Staff" class="tm-s">${t.players.filter((p) => !ROLE_OF[p.role]).map((p) => esc(p.id)).join(', ')}</td></tr>`).join('')}</tbody></table>
    <p class="fresh">${d.updated ? TX(`Mis à jour ${ago(d.updated * 1000)}. `, `Updated ${ago(d.updated * 1000)}. `) : ''}${TX('Les comptes viennent de Leaguepedia et peuvent dater.', 'Accounts come from Leaguepedia and may be out of date.')}</p>`;
  $('#pq').addEventListener('input', (e) => {
    const q = e.target.value.trim().toLowerCase();
    view.querySelectorAll('.tm tr[data-q]').forEach((t) => { t.hidden = !!q && !t.dataset.q.includes(q); });
  });
}

// ---------------------------------------------------------------- analyse d'une video (chronologie officielle Riot)
async function recAnalyse(cur, vid) {
  const box = $('#ra');
  const me = meGet();
  const h2 = `<h2>${TX('Analyse de la partie', 'Game analysis')}</h2>`;
  if (!me) { box.innerHTML = h2 + `<p class="muted">${TX('Relie ton compte (Réglages) : ATMapp retrouve ta partie sur les serveurs Riot et l\'analyse minute par minute.', 'Link your account (Settings): ATMapp finds your game on Riot\'s servers and breaks it down minute by minute.')}</p>`; return; }
  const len = Number.isFinite(vid.duration) ? vid.duration : 0;
  const end = cur.mtime, start = Math.round(end - len * 1000);
  let a;
  try { a = await api(`/api/rec-analyse?region=${me.region}&id=${encodeURIComponent(me.name + '#' + me.tag)}&start=${start}&end=${end}`); } catch (e) { box.innerHTML = `${h2}<p class="muted">${esc(e.message)}</p>`; return; }
  if (!a) { box.innerHTML = h2 + `<p class="muted">${TX('Partie introuvable.', 'Game not found.')}</p>`; return; }
  const off = a.offset || 0, dur = a.dur || 1;
  const seek = (t) => { vid.currentTime = Math.max(0, t + off - 8); vid.play(); vid.scrollIntoView({ behavior: 'smooth', block: 'center' }); };
  const sign = (n) => (n > 0 ? '+' : '') + nf(n);
  const opp = a.opp ? esc(a.opp.name) : TX('ton vis-à-vis', 'your lane opponent');
  const vs = TX(`contre ${opp}`, `vs ${opp}`);
  // ---- chiffres
  const tiles = [['KDA', `${a.k} / ${a.d} / ${a.a}`, TX(`${nf(a.kp)}\u00a0% de participation`, `${nf(a.kp)}% kill participation`)], [TX('CS à 10 min', 'CS @10'), nf(a.cs10), TX(`${nf(a.cs)} au total`, `${nf(a.cs)} total`)],
    [TX('Or à 10 min', 'Gold @10'), sign(a.gd10), vs], [TX('Or à 15 min', 'Gold @15'), sign(a.gd15), vs], [TX('Dégâts', 'Damage'), nf(a.dmg), TX(`${nf(a.gold)} or gagnés`, `${nf(a.gold)} gold earned`)], ['Vision', nf(a.vision), TX(`${nf(a.wards)} balises posées`, `${nf(a.wards)} wards placed`)]]
    .map(([l, v, s2]) => `<div class="ra-t"><small>${l}</small><b>${v}</b><em>${s2}</em></div>`).join('');
  // ---- frise : kills, morts, objectifs, objets
  const pct = (t) => Math.min(100, t / dur * 100).toFixed(2);
  const killT = (k) => (k.mine ? TX(`Kill sur ${esc(k.victim)}`, `Killed ${esc(k.victim)}`) : TX(`Assistance sur ${esc(k.victim)}`, `Assist on ${esc(k.victim)}`));
  const marks = [
    ...a.kills.map((k) => `<button type="button" class="rm kill" style="left:${pct(k.t)}%" data-s="${k.t}" title="${mmss(k.t)} · ${killT(k)}"></button>`),
    ...a.deaths.map((d) => `<button type="button" class="rm death" style="left:${pct(d.t)}%" data-s="${d.t}" title="${mmss(d.t)} · ${TX(`Mort contre ${esc(d.killer)}`, `Killed by ${esc(d.killer)}`)} (${esc(d.zone)})"></button>`),
    ...a.objs.filter((o) => !/^(Tour|Tower)/.test(o.label) || o.me).map((o) => `<button type="button" class="rm obj ${o.ours ? 'us' : 'them'}" style="left:${pct(o.t)}%" data-s="${o.t}" title="${mmss(o.t)} · ${esc(o.label)} ${o.ours ? TX('pour ton équipe', 'for your team') : TX('pour l\'équipe adverse', 'for the enemy team')}"></button>`),
  ].join('');
  const itemsRow = a.items.map((it) => `<button type="button" class="ri" style="left:${pct(it.t)}%" data-s="${it.t}" title="${mmss(it.t)} · ${esc(it.name)}"><img src="${img('item', it.id)}" alt=""></button>`).join('');
  const ticks = Array.from({ length: Math.floor(dur / 300) + 1 }, (_, n) => `<span style="left:${pct(n * 300)}%">${n * 5}'</span>`).join('');
  const frise = `<div class="ra-fr"><div class="ra-its">${itemsRow}</div><div class="ra-line">${marks}</div><div class="ra-ticks">${ticks}</div>
    <p class="legend">${TX('<i class="lg kill"></i>kills et assistances <i class="lg death"></i>morts <i class="lg us"></i>objectifs pris <i class="lg them"></i>objectifs perdus · clique pour revoir le moment', '<i class="lg kill"></i>kills and assists <i class="lg death"></i>deaths <i class="lg us"></i>objectives taken <i class="lg them"></i>objectives lost · click to replay the moment')}</p></div>`;
  // ---- carte : morts et kills
  const S = 300, P = (v) => (v / 14870 * S).toFixed(1), Q = (v) => (S - v / 14870 * S).toFixed(1);
  const map = `<svg class="ra-map" viewBox="0 0 ${S} ${S}" role="img" aria-label="${TX('Carte des kills et des morts', 'Map of kills and deaths')}">
    <rect width="${S}" height="${S}" rx="10" class="bg"/>
    <path d="M18 282 L18 18 L282 18" class="lane"/><path d="M18 282 L282 282 L282 18" class="lane"/><path d="M30 270 L270 30" class="lane"/>
    <path d="M30 30 L270 270" class="river"/>
    <circle cx="22" cy="278" r="16" class="base us"/><circle cx="278" cy="22" r="16" class="base them"/>
    ${a.kills.map((k) => k.x || k.y ? `<circle cx="${P(k.x)}" cy="${Q(k.y)}" r="5" class="pk" data-s="${k.t}"><title>${mmss(k.t)} · ${killT(k)}</title></circle>` : '').join('')}
    ${a.deaths.map((d, n) => `<g class="pd" data-s="${d.t}" transform="translate(${P(d.x)} ${Q(d.y)})"><path d="M-6 -6 L6 6 M6 -6 L-6 6"/><text y="-9" text-anchor="middle">${n + 1}</text><title>${mmss(d.t)} · ${TX(`mort n°${n + 1} contre ${esc(d.killer)}`, `death #${n + 1}, killed by ${esc(d.killer)}`)}</title></g>`).join('')}
  </svg>`;
  // ---- conseils
  const tips = a.tips.length ? `<ul class="ra-tips">${a.tips.slice(0, 7).map((t) => `<li class="${t.kind}">${esc(t.text)}</li>`).join('')}</ul>` : `<p class="muted">${TX('Rien de marquant à corriger dans cette partie.', 'Nothing major to fix in this game.')}</p>`;
  // ---- courbe d'or contre le vis-a-vis
  const cv = a.curve.filter((c) => c.min > 0);
  let gold = '';
  if (cv.length > 2 && a.opp) {
    const W = 560, H = 160, pd = 26, gds = cv.map((c) => c.gold - c.oGold), mx = Math.max(500, ...gds.map(Math.abs)) * 1.1;
    const x = (n) => pd + n * (W - 2 * pd) / (cv.length - 1), y = (v) => H / 2 - v / mx * (H / 2 - 14);
    gold = `<svg class="mu-curve" viewBox="0 0 ${W} ${H}" role="img" aria-label="${TX(`Écart d'or avec ${opp}`, `Gold difference vs ${opp}`)}"><rect width="${W}" height="${H / 2}" class="ah"/><rect y="${H / 2}" width="${W}" height="${H / 2}" class="bh"/>
      <line x1="${pd}" x2="${W - pd}" y1="${H / 2}" y2="${H / 2}" class="zero"/><text x="6" y="13" class="lbl">${TX('Tu es devant', 'You\'re ahead')}</text><text x="6" y="${H - 5}" class="lbl">${TX(`${opp} devant`, `${opp} ahead`)}</text>
      <polyline class="ln" points="${gds.map((g, n) => `${x(n).toFixed(1)},${y(g).toFixed(1)}`).join(' ')}"/>
      ${gds.map((g, n) => (n + 1) % 5 === 0 ? `<g><circle cx="${x(n)}" cy="${y(g)}" r="4" class="${g >= 0 ? 'pa' : 'pb'}"/><text x="${x(n)}" y="${y(g) + (g >= 0 ? -8 : 16)}" class="val" text-anchor="middle">${sign(g)}</text><text x="${x(n)}" y="${H / 2 + 13}" class="min" text-anchor="middle">${n + 1}'</text></g>` : '').join('')}</svg>`;
  }
  // ---- morts une par une
  const deaths = a.deaths.length ? `<div class="ra-ds">${a.deaths.map((d, n) => `<button type="button" class="ra-d" data-s="${d.t}"><b>${n + 1}</b><span class="tm">${mmss(d.t)}</span>${champImg(d.killerImg)}
      <span><b>${esc(d.zone)}</b><small>${EN
        ? `${d.enemies >= 3 ? `alone vs ${d.enemies}` : d.enemies === 2 ? '2 on you' : '1v1'}${d.allies ? `, ${d.allies} ${d.allies > 1 ? 'allies' : 'ally'} nearby` : ', no allies nearby'}${d.unspent >= 1300 ? ` · ${nf(d.unspent)} gold unspent` : ''}${d.shutdown ? ` · ${nf(d.shutdown)} gold shutdown given up` : ''}`
        : `${d.enemies >= 3 ? `seul contre ${d.enemies}` : d.enemies === 2 ? '2 contre toi' : 'en 1 contre 1'}${d.allies ? `, ${d.allies} allié${d.allies > 1 ? 's' : ''} proche${d.allies > 1 ? 's' : ''}` : ', aucun allié proche'}${d.unspent >= 1300 ? ` · ${nf(d.unspent)} or non dépensés` : ''}${d.shutdown ? ` · prime de ${nf(d.shutdown)} or perdue` : ''}`}</small></span>
      <em class="${d.gd >= 0 ? 'win-t' : 'loss-t'}">${sign(d.gd)} ${TX('or', 'gold')}</em><i>${TX('Revoir ›', 'Replay ›')}</i></button>`).join('')}</div>` : `<p class="muted">${TX('Aucune mort : bien joué.', 'No deaths. Well played.')}</p>`;
  const lv = a.levels.map((l) => TX(`Niveau ${l.lvl} à ${mmss(l.t)}`, `Level ${l.lvl} at ${mmss(l.t)}`)).join(' · ');
  box.innerHTML = `<div class="ra-h">${champImg(a.champImg)}<div><h2>${esc(a.champ)}${a.opp ? ` <small>${TX('contre', 'vs')} ${esc(a.opp.name)}</small>` : ''}</h2>
      <small class="${a.win ? 'win-t' : 'loss-t'}">${a.win ? TX('Victoire', 'Victory') : TX('Défaite', 'Defeat')}</small><small> · ${mmss(a.dur)} · ${TX('données officielles Riot, synchronisées avec la vidéo', 'official Riot data, synced with the video')}</small></div></div>
    <div class="ra-tiles">${tiles}</div>${frise}
    <div class="ra-two"><div><h3>${TX('Conseils pour cette partie', 'Tips for this game')}</h3>${tips}</div><div><h3>${TX('Où ça s\'est passé', 'Where it happened')}</h3>${map}<p class="legend">${TX('<i class="lg kill"></i>kills <i class="lg death"></i>morts (numérotées)', '<i class="lg kill"></i>kills <i class="lg death"></i>deaths (numbered)')}</p></div></div>
    ${gold ? `<h3>${TX(`Écart d'or avec ${opp}, minute par minute`, `Gold difference vs ${opp}, minute by minute`)}</h3>${gold}` : ''}
    <h3>${TX('Tes morts, une par une', 'Your deaths, one by one')}</h3>${deaths}
    <div class="ra-foot"><span><b>${TX('Ordre des compétences', 'Skill order')}</b> <code>${esc(a.skills)}</code></span>${lv ? `<span><b>${TX('Paliers', 'Level-ups')}</b> ${lv}</span>` : ''}</div>`;
  box.querySelectorAll('[data-s]').forEach((b) => b.addEventListener('click', () => seek(Number(b.dataset.s))));
}

// ---------------------------------------------------------------- enregistrements (videos des parties + moments forts)
const MODE_FR = EN
  ? { CLASSIC: 'Summoner\'s Rift', ARAM: 'ARAM', CHERRY: 'Arena', SWIFTPLAY: 'Swiftplay', URF: 'URF', KIWI: 'ARAM Mayhem' }
  : { CLASSIC: 'Faille de l\'invocateur', ARAM: 'ARAM', CHERRY: 'Arena', SWIFTPLAY: 'Partie rapide', URF: 'URF', KIWI: 'ARAM Mayhem' };
const MARK_FR = { kill: 'Kill', death: TX('Mort', 'Death'), assist: 'Assist', multi: 'Multi-kill', obj: TX('Objectif', 'Objective') };
async function recordingsPage(sel) {
  document.title = TX('Enregistrements | ATMapp', 'Recordings | ATMapp');
  const info = inApp ? await appCall('rec_info') : null;
  const p = inApp ? await appCall('overlay_prefs') : null;
  const on = !!(p && p.features && p.features.record === true);
  const recLab = (x) => (x ? TX('Enregistrement automatique activé', 'Auto-recording on') : TX('Enregistrement désactivé', 'Recording off'));
  view.innerHTML = `<div class="page-h"><h1>${TX('Enregistrements', 'Recordings')}</h1>
    ${inApp ? `<label class="rec-sw"><input type="checkbox" class="sw" id="recOn"${on ? ' checked' : ''}><span>${recLab(on)}</span></label>
      <div class="acts"><button class="btn ghost" id="recDir" type="button">${TX('Ouvrir le dossier', 'Open folder')}</button></div>` : ''}</div>
    ${inApp && info && !info.ffmpeg ? `<p class="note-app">${TX('Pour enregistrer, ATMapp utilise FFmpeg (gratuit). Lance <b>installer-ffmpeg.bat</b> dans le dossier ATMapp, puis relance ATMapp.', 'ATMapp records with FFmpeg (free). Run <b>installer-ffmpeg.bat</b> in the ATMapp folder, then restart ATMapp.')}</p>` : ''}
    ${inApp ? `<p class="muted">${TX('Tes parties sont filmées en arrière-plan par la carte graphique (presque rien pour le processeur). Tout reste sur ton PC, dans Vidéos\\ATMapp.', 'Your games are recorded in the background by your graphics card (almost no CPU cost). Everything stays on your PC, in Videos\\ATMapp.')}</p>` : ''}
    <div id="recs"><div class="loading"><div class="bar"><i></i></div></div></div>`;
  const ro = $('#recOn');
  if (ro) ro.addEventListener('change', async () => { await appCall('set_feature', { key: 'record', on: ro.checked }); ro.nextElementSibling.textContent = recLab(ro.checked); });
  const rd = $('#recDir');
  if (rd) rd.addEventListener('click', () => appCall('rec_open_dir'));
  let d;
  try { d = await api('/api/recordings'); } catch (e) { $('#recs').innerHTML = `<div class="problem"><p>${esc(e.message)}</p></div>`; return; }
  if (!d.items.length) { $('#recs').innerHTML = `<div class="rec-empty card2"><b>${TX('Aucune partie enregistrée', 'No recorded games')}</b><small>${on ? TX('Ta prochaine partie sera enregistrée automatiquement.', 'Your next game will be recorded automatically.') : TX('Active l\'enregistrement, et ta prochaine partie sera filmée en arrière-plan.', 'Turn recording on and your next game will be recorded in the background.')}</small></div>`; return; }
  const cur = d.items.find((x) => x.file === sel) || d.items[0];
  const m = cur.meta || {};
  const len = m.length || 0;
  const marks = (m.marks || []);
  $('#recs').innerHTML = `<div class="rec-g"><div class="card2 rec-p"><video id="vid" src="/rec/${encodeURIComponent(cur.file)}" controls preload="metadata"></video>
      <div class="rec-tl">${len ? marks.map((k) => `<button type="button" class="mk ${k.kind}" style="left:${Math.min(100, k.t / len * 100)}%" data-t="${k.t}" title="${esc(k.label)} · ${mmss(k.t)}"></button>`).join('') : ''}</div>
      <div class="rec-h"><b>${esc(m.champ || TX('Partie', 'Game'))}</b>${m.result ? `<span class="${m.result === 'Win' ? 'win-t' : 'loss-t'}">${m.result === 'Win' ? TX('Victoire', 'Victory') : TX('Défaite', 'Defeat')}</span>` : ''}<small>${esc(MODE_FR[m.mode] || m.mode || '')} · ${new Date(cur.mtime).toLocaleString(LOC)} · ${(cur.size / 1e6).toFixed(0)} ${TX('Mo', 'MB')}</small>
        ${inApp ? `<button class="btn ghost" id="recDel" type="button">${TX('Supprimer', 'Delete')}</button>` : ''}</div>
      <div class="rec-ms">${marks.length ? marks.map((k) => `<button type="button" class="mrow ${k.kind}" data-t="${k.t}"><i></i><b>${mmss(k.t)}</b>${esc(k.label)}</button>`).join('') : `<small class="muted">${TX('Pas de moments forts pour cette vidéo.', 'No highlights for this video.')}</small>`}</div></div>
    <div class="card2 rec-l">${d.items.map((x) => { const mm = x.meta || {}; return `<a class="rl${x === cur ? ' on' : ''}" href="/recordings/${encodeURIComponent(x.file)}">${mm.champ ? champImg(mm.champ) : '<span class="ph"></span>'}<div><b>${esc(mm.champ || x.file)}</b><small>${new Date(x.mtime).toLocaleString(LOC, { dateStyle: 'short', timeStyle: 'short' })}${mm.length ? ' · ' + mmss(mm.length) : ''}</small></div>${mm.result ? `<em class="${mm.result === 'Win' ? 'win-t' : 'loss-t'}">${mm.result === 'Win' ? TX('V', 'W') : TX('D', 'L')}</em>` : ''}</a>`; }).join('')}</div></div>`;
  const vid = $('#vid');
  view.querySelectorAll('[data-t]').forEach((b) => b.addEventListener('click', () => { vid.currentTime = Math.max(0, Number(b.dataset.t) - 5); vid.play(); }));
  $('#recs').insertAdjacentHTML('beforeend', `<section class="card2 ra" id="ra"><h2>${TX('Analyse de la partie', 'Game analysis')}</h2><div class="loading"><div class="bar"><i></i></div></div></section>`);
  const runAnalyse = () => recAnalyse(cur, vid);
  if (vid.readyState >= 1) runAnalyse(); else vid.addEventListener('loadedmetadata', runAnalyse, { once: true });
  const del = $('#recDel');
  if (del) del.addEventListener('click', async () => {
    if (del.dataset.sure !== '1') { del.dataset.sure = '1'; del.textContent = TX('Confirmer la suppression', 'Confirm delete'); return; }
    vid.removeAttribute('src'); vid.load();
    await appCall('rec_delete', { name: cur.file });
    go('/recordings');
  });
}

// ---------------------------------------------------------------- collections (skins et balises, lues dans le client)
async function collectionsPage(tab) {
  document.title = 'Collections | ATMapp';
  tab = tab === 'wards' ? 'wards' : 'skins';
  const my = NAV; await ddNames(); if (my !== NAV) return;
  view.innerHTML = `<article class="seo cl">${hx('Lux', '', `<h1 tabindex="-1">Collections</h1><div class="answer" id="colN"></div>
    <div class="wt-c"><nav class="a-seg" aria-label="Collections">${[['skins', 'Skins'], ['wards', TX('Balises', 'Wards')]].map(([k, l]) => `<a href="/collections/${k}"${k === tab ? ' aria-current="page"' : ''}>${l}</a>`).join('')}</nav><button class="a-btn" id="pfGo" type="button">${TX('Tout télécharger', 'Download all')}</button><span id="pfSt" role="status"></span></div>`)}
    <div id="col">${skelPanel('', TX('Lecture de ta collection dans le client League…', 'Reading your collection from the League client…'), 6)}</div></article>`;
  // « Tout télécharger » : icônes des champions, vignettes et splash arts de tous les skins, toutes les balises
  const pfShow = async (start) => {
    let p; try { p = await api('/api/prefetch' + (start ? '?start=1' : '')); } catch (e) { return; }
    const st = $('#pfSt'), b = $('#pfGo'); if (!st) return;
    b.disabled = p.running;
    const pc = Math.round(p.done / Math.max(1, p.total) * 100);
    st.textContent = p.running ? TX(`Téléchargement : ${nf(p.done)} / ${nf(p.total)} images (${pc}\u00a0%)`, `Downloading: ${nf(p.done)} / ${nf(p.total)} images (${pc}%)`) : p.total ? TX(`Terminé : ${nf(p.total)} images sur ce PC`, `Done: ${nf(p.total)} images on this PC`) : '';
    if (p.running) setTimeout(() => { if ($('#pfSt')) pfShow(false); }, 2000);
  };
  $('#pfGo').addEventListener('click', () => pfShow(true));
  pfShow(false);
  if (!inApp) { $('#col').innerHTML = `<p>${TX('Ta collection se lit dans le client League : ouvre cette page depuis ATMapp.', 'Your collection is read from the League client, so open this page from ATMapp.')}</p>`; return; }
  const c = await appCall('collection');
  if (!c) { $('#col').innerHTML = `<div class="nf">${TX('<h2>Client League introuvable</h2><p>Lance le client League puis actualise.</p>', '<h2>League client not found</h2><p>Open the League client, then refresh.</p>')}${appErr ? `<p class="muted">${TX('Détail : ', 'Details: ')}${esc(appErr)}</p>` : ''}</div>`; return; }
  // part de la collection possedee : une phrase et une barre dans le bandeau
  const count = (n, all, txt) => { $('#colN').innerHTML = `<p>${txt}</p><i class="cl-b" style="--w:${(n / Math.max(1, all) * 100).toFixed(1)}%" aria-hidden="true"></i>`; };
  if (tab === 'wards') {
    const own = c.wards.filter((w) => w.owned).length;
    count(own, c.wards.length, TX(`${own} balises sur ${c.wards.length}.`, `${own} of ${c.wards.length} wards.`));
    $('#col').innerHTML = `<div class="wards">${c.wards.map((w) => `<div class="ward${w.owned ? '' : ' no'}"><img src="/api/ward/${w.id}.png" alt="" loading="lazy" onerror="this.style.visibility='hidden'"><small>${esc(w.name)}</small></div>`).join('')}</div>`;
    return;
  }
  const all = c.champs.flatMap((ch) => ch.skins.map((k) => Object.assign({ champ: ch.name, cid: ch.id, alias: ch.alias }, k)));
  const own = all.filter((k) => k.owned).length;
  const draw = (filter, q) => {
    const list = all.filter((k) => (filter === 'all' || (filter === 'own') === k.owned) && (!q || (k.name + ' ' + k.champ).toLowerCase().includes(q)));
    shown = list.slice(0, 400);
    $('#skins').innerHTML = shown.map((k, i) => `<button type="button" class="skin${k.owned ? '' : ' no'}" data-i="${i}" title="${TX('Voir le splash art', 'View splash art')}"><img src="/api/skin/tile/${k.cid}/${k.id}.jpg" alt="" loading="lazy"><small>${esc(k.name)}</small></button>`).join('') + (list.length > 400 ? `<p class="muted">${TX(`… et ${list.length - 400} autres (affine la recherche).`, `… and ${list.length - 400} more (narrow your search).`)}</p>` : '');
  };
  // aperçu en grand : splash art du skin (Community Dragon), flèches pour passer au suivant, Échap pour fermer
  let shown = [];
  const open = (i) => {
    const k = shown[i]; if (!k) return;
    let box = $('#splashBox');
    if (!box) { box = document.createElement('div'); box.id = 'splashBox'; box.className = 'splash-box'; box.setAttribute('role', 'dialog'); box.setAttribute('aria-modal', 'true'); document.body.appendChild(box); }
    box.dataset.i = i;
    box.innerHTML = `<figure><img src="/api/skin/splash/${k.cid}/${k.id}.jpg" alt="${TX(`Splash art de ${esc(k.name)}`, `${esc(k.name)} splash art`)}">
      <figcaption><b>${esc(k.name)}</b><span>${esc(k.champ)}${k.rarity && k.rarity !== 'kNoRarity' ? ' · ' + esc(String(k.rarity).replace(/^k/, '')) : ''}</span>
        <em class="${k.owned ? 'own' : 'miss'}">${k.owned ? TX('Possédé', 'Owned') : TX('Pas encore possédé', 'Not owned')}</em></figcaption></figure>
      <button type="button" class="sb-x" aria-label="${TX('Fermer', 'Close')}">×</button>
      ${i > 0 ? `<button type="button" class="sb-p" aria-label="${TX('Skin précédent', 'Previous skin')}">‹</button>` : ''}${i < shown.length - 1 ? `<button type="button" class="sb-n" aria-label="${TX('Skin suivant', 'Next skin')}">›</button>` : ''}`;
    box.querySelector('.sb-x').onclick = close;
    const pv = box.querySelector('.sb-p'), nx = box.querySelector('.sb-n');
    if (pv) pv.onclick = (e) => { e.stopPropagation(); open(i - 1); };
    if (nx) nx.onclick = (e) => { e.stopPropagation(); open(i + 1); };
    box.onclick = (e) => { if (e.target === box) close(); };
    box.querySelector('.sb-x').focus();
  };
  const close = () => { const b = $('#splashBox'); if (b) b.remove(); };
  const onKey = (e) => {
    const b = $('#splashBox'); if (!b) return;
    if (e.key === 'Escape') close();
    else if (e.key === 'ArrowRight') open(Number(b.dataset.i) + 1);
    else if (e.key === 'ArrowLeft') open(Number(b.dataset.i) - 1);
  };
  document.removeEventListener('keydown', window.__skinKey || (() => {}));
  window.__skinKey = onKey; document.addEventListener('keydown', onKey);
  window.addEventListener('atm-nav', close, { once: true });
  const opc = Math.round(own / Math.max(1, all.length) * 100);
  count(own, all.length, TX(`<b>${own}</b> skins possédés sur ${all.length} (${opc}\u00a0%)`, `<b>${own}</b> of ${all.length} skins owned (${opc}%)`));
  $('#col').innerHTML = `<div class="a-controls"><div class="a-seg" id="cf" role="group">${[['own', TX('Possédés', 'Owned')], ['no', TX('Manquants', 'Missing')], ['all', TX('Tous', 'All')]].map(([k, l], i) => `<button type="button" data-f="${k}" aria-pressed="${!i}">${l}</button>`).join('')}</div>
    <input class="a-input" id="cq" type="search" placeholder="${TX('Chercher un skin ou un champion', 'Find a skin or champion')}" aria-label="${TX('Chercher un skin ou un champion', 'Find a skin or champion')}"></div><div class="skins" id="skins"></div>`;
  let f = 'own';
  draw(f, '');
  view.querySelectorAll('#cf button').forEach((a) => a.addEventListener('click', () => { f = a.dataset.f; view.querySelectorAll('#cf button').forEach((x) => x.setAttribute('aria-pressed', x === a)); draw(f, $('#cq').value.trim().toLowerCase()); }));
  $('#cq').addEventListener('input', (e) => draw(f, e.target.value.trim().toLowerCase()));
  $('#skins').addEventListener('click', (e) => { const b = e.target.closest('.skin'); if (b) open(Number(b.dataset.i)); });
}

// ---------------------------------------------------------------- overlays et réglages (dans ATM App)
const OVERLAYS = EN ? [
  ['In game', [
    ['timers', 'Objectives', 'Voidgrubs, dragon, Herald, Baron and inhibitors: time until they respawn.'],
    ['buffs', 'Objective buffs', 'Who has Baron or Elder, the time left, and who died (and lost the buff).'],
    ['winprob', 'Gold difference', 'The gold gap between teams (item value) and its graph.'],
    ['lanes', 'Gold difference by lane', 'Hold Tab: each champion\'s gold against their lane opponent, plus both team totals.'],
    ['bench', 'Benchmarking', 'Your CS, gold, kill participation and vision per minute against your role\'s benchmarks and your lane opponent.'],
    ['skillup', 'Skill level-up', 'When you have a point to spend: the skill to level, based on the most played order.'],
  ]],
  ['Notifications', [
    ['reminders', 'Objective reminders', 'An alert 30 s before voidgrubs (7:00), every dragon, Herald and Baron.'],
    ['suggest', 'Item suggestion (Alt+I)', 'The next item in your build and how much gold you still need.'],
    ['buy', 'You can buy', 'Your current gold against the next item in your build: the alert fires when you can afford it.'],
    ['notifs', 'Trinket, support, jungle', 'Swap to the red trinket, upgrade your support item, and your full clear time in the jungle.'],
  ]],
  ['Champ select', [
    ['loading', 'Loading screen', 'While loading: rank, recent form and best champions for all 10 players.'],
    ['lobby', 'Your team\'s ranks', 'Rank and recent games for allies whose name is visible (your party). In Solo/Duo the others stay anonymous, so we show their champion, AD or AP, and its role in the comp.'],
    ['autoimport', 'Auto import', 'Runes, spells and items written to the client as soon as your champion is locked in.'],
  ]],
  ['After the game', [
    ['history', 'History and scoreboard', 'Every game kept on this PC, with the /100 rating for all 10 players, MVP and ACE.'],
  ]],
] : [
  ['En jeu', [
    ['timers', 'Objectifs', 'Larves, dragon, héraut, Baron et inhibiteurs : le temps avant leur réapparition.'],
    ['buffs', 'Buffs d\'objectifs', 'Qui a le Nashor ou l\'Ancien, le temps restant, et qui est mort (le buff se perd).'],
    ['winprob', 'Écart d\'or', 'L\'écart d\'or entre les équipes (valeur des objets) et sa courbe.'],
    ['lanes', 'Différence d\'or par voie', 'Tiens Tab : l\'or de chaque champion face à son vis-à-vis, et le total des deux équipes.'],
    ['bench', 'Benchmarking', 'Tes CS, or, participation et vision par minute face aux repères de ton rôle et à ton vis-à-vis.'],
    ['skillup', 'Montée de compétence', 'Quand tu as un point à dépenser : la compétence à monter, selon l\'ordre le plus joué.'],
  ]],
  ['Notifications', [
    ['reminders', 'Rappels d\'objectifs', 'Une alerte 30 s avant les larves (7:00), chaque dragon, le héraut et le Baron.'],
    ['suggest', 'Suggestion d\'objet (Alt+I)', 'Le prochain objet de ton build et l\'or qu\'il te manque.'],
    ['buy', 'Tu peux acheter', 'Ton or actuel comparé au prochain objet de ton build : l\'alerte tombe quand tu peux acheter.'],
    ['notifs', 'Trinket, support, jungle', 'Passer au trinket rouge, améliorer l\'objet de support, heure de ton full clear en jungle.'],
  ]],
  ['Sélection des champions', [
    ['loading', 'Écran de chargement', 'Pendant le chargement : rang, forme récente et meilleurs champions des 10 joueurs.'],
    ['lobby', 'Rangs de ton équipe', 'Le rang et les parties récentes des alliés dont le pseudo est visible (ton groupe). En Solo/Duo, les autres restent anonymes : on affiche leur champion, AD ou AP, et son rôle dans la compo.'],
    ['autoimport', 'Import automatique', 'Runes, sorts et objets écrits dans le client dès que ton champion est verrouillé.'],
  ]],
  ['Après la partie', [
    ['history', 'Historique et tableau des scores', 'Chaque partie gardée sur ce PC, avec la note /100 des 10 joueurs, MVP et ACE.'],
  ]],
];
const LANE_KEYS = [[9, 'Tab'], [0xDE, TX('² (au-dessus de Tab)', '² (above Tab on AZERTY)')], [0x14, TX('Verr. Maj', 'Caps Lock')], [0x12, 'Alt'], [0xA0, TX('Maj gauche', 'Left Shift')], [0x05, TX('Bouton souris 4', 'Mouse button 4')], [0x06, TX('Bouton souris 5', 'Mouse button 5')], [0x20, TX('Espace', 'Space')],
  ...Array.from({ length: 12 }, (_, i) => [0x70 + i, 'F' + (i + 1)]), ...'AZERTYUIOPQSDFGHJKLMWXCVBN'.split('').map((c) => [c.charCodeAt(0), c])];
async function overlaysPage() {
  document.title = 'Overlays | ATMapp';
  const f = inApp ? await prefsLoad() : {};
  const on = (k) => (k === 'autoimport' ? f[k] === true : f[k] !== false);
  // ligne de réglage : [titre, aide]
  const row = (fr, en) => { const [b, s] = EN ? en : fr; return `<span><b>${b}</b><small>${s}</small></span>`; };
  view.innerHTML = `<div class="page-h"><h1>Overlays</h1><div class="acts">${inApp ? `<button class="btn ghost" data-ov="toggle" type="button">${TX('Afficher / masquer', 'Show / hide')}</button><button class="btn ghost" data-ov="move" type="button">${TX('Déplacer', 'Move')}</button><button class="btn ghost" data-ov="reset" type="button">${TX('Replacer', 'Reset position')}</button>` : ''}</div></div>
    ${inApp ? '' : `<p class="note-app">${TX('Ces réglages se changent depuis la fenêtre d\'ATMapp (icône près de l\'horloge, « Ouvrir ATMapp »).', 'Change these settings from the ATMapp window (icon next to the clock, "Open ATMapp").')}</p>`}
    ${OVERLAYS.map(([sec, list]) => `<h2 class="sec-h">${sec}</h2><div class="ovg">${list.map(([k, t, d]) => `<label class="card2 ov"><div><b>${t}</b><small>${d}</small></div><input type="checkbox" class="sw" data-k="${k}"${on(k) ? ' checked' : ''}${inApp ? '' : ' disabled'}></label>`).join('')}</div>`).join('')}
    ${inApp ? `<h2 class="sec-h">${TX('Réglages des overlays', 'Overlay settings')}</h2><div class="card2 set ovset">
      <div class="row">${row(['Objectifs suivis', 'Les pastilles affichées en jeu.'], ['Tracked objectives', 'The timers shown in game.'])}<span class="chk">${[['gr', TX('Larves', 'Voidgrubs')], ['dr', 'Dragon'], ['he', TX('Héraut', 'Herald')], ['ba', 'Baron'], ['in', TX('Inhibiteurs', 'Inhibitors')]].map(([k, l]) => `<label><input type="checkbox" data-hide="${k}"${(f.obj_hide || []).includes(k) ? '' : ' checked'}> ${l}</label>`).join('')}</span></div>
      <div class="row">${row(['Afficher les objectifs à partir de', 'Avant, rien n\'est affiché.'], ['Show objectives from', 'Nothing shows before that.'])}<span><input type="range" id="objFrom" min="0" max="20" step="1" value="${Number(f.obj_from || 0)}"> <b id="objFromV">${Number(f.obj_from || 0)} min</b></span></div>
      <div class="row">${row(['Benchmarking : comparer à', 'Les repères de ton rôle, ton vis-à-vis, ou les deux.'], ['Benchmarking: compare with', 'Your role\'s benchmarks, your lane opponent, or both.'])}<span class="seg" id="bcmp">${[['both', TX('Les deux', 'Both')], ['rank', TX('Rang', 'Rank')], ['opp', TX('Adversaire', 'Opponent')]].map(([k, l]) => `<a href="javascript:void 0" data-v="${k}" class="${(f.bench_cmp || 'both') === k ? 'on' : ''}">${l}</a>`).join('')}</span></div>
      <div class="row">${row(['Écart d\'or par voie : touche', 'Le tableau des scores de League s\'ouvre avec Tab : garde Tab pour que les deux s\'affichent ensemble.'], ['Gold difference by lane: key', 'League\'s scoreboard opens with Tab. Keep Tab so both show together.'])}
        <select id="lanesKey">${LANE_KEYS.map(([v, l]) => `<option value="${v}"${Number(f.lanes_key || 9) === v ? ' selected' : ''}>${l}</option>`).join('')}</select></div>
      <div class="row">${row(['Écart d\'or par voie : affichage', 'Maintenir : visible tant que la touche est enfoncée. Basculer : un appui l\'affiche, un autre le cache.'], ['Gold difference by lane: display', 'Hold: visible while the key is held down. Toggle: one press shows it, another hides it.'])}
        <span class="seg" id="lanesMode">${[['hold', TX('Maintenir', 'Hold')], ['toggle', TX('Basculer', 'Toggle')]].map(([k, l]) => `<a href="javascript:void 0" data-v="${k}" class="${(f.lanes_mode || 'hold') === k ? 'on' : ''}">${l}</a>`).join('')}</span></div>
      <div class="row">${row(['Écart d\'or par voie : espacement des lignes', 'À ajuster si les lignes ne tombent pas pile sous celles du tableau (Ctrl+P en jeu pour le déplacer).'], ['Gold difference by lane: row spacing', 'Adjust if the rows don\'t line up with the scoreboard rows (Ctrl+P in game to move it).'])}<span><input type="range" id="lanesGap" min="4" max="10" step="0.1" value="${Number(f.lanes_gap || 6.84)}"> <b id="lanesGapV">${Number(f.lanes_gap || 6.84).toFixed(1)}</b></span></div>
      <div class="row">${row(['Écart d\'or par voie toujours visible', 'Sinon, seulement avec la touche ci-dessus.'], ['Gold difference by lane always visible', 'Otherwise, only with the key above.'])}<input type="checkbox" class="sw" id="lanesAlways"${f.lanes_always === true ? ' checked' : ''}></div></div>` : ''}
    <p class="muted">${TX('Raccourcis en jeu : Tab écart d\'or par voie · Alt+I prochain objet · Ctrl+X masquer les overlays · Ctrl+P placer les overlays (glisser-déposer) · Ctrl+Maj+Q quitter.', 'In-game shortcuts: Tab gold difference by lane · Alt+I next item · Ctrl+X hide overlays · Ctrl+P place overlays (drag and drop) · Ctrl+Shift+Q quit.')}</p>
    ${inApp ? `<div class="savebar" id="saveBar"><span id="svMsg"></span><button class="btn ghost" id="svCancel" type="button">${TX('Annuler', 'Cancel')}</button><button class="btn" id="svSave" type="button">${TX('Enregistrer', 'Save')}</button></div>` : ''}`;
  view.querySelectorAll('[data-ov]').forEach((b) => b.addEventListener('click', () => appCall('overlay_cmd', { what: b.dataset.ov })));
  if (!inApp) return;
  // les changements attendent le bouton « Enregistrer »
  const dirty = {};
  const bar = $('#saveBar'), msg = $('#svMsg'), sv = $('#svSave');
  const mark = (k, v) => {
    dirty[k] = v; const n = Object.keys(dirty).length;
    bar.classList.remove('ok', 'err'); bar.classList.add('on');
    msg.textContent = n > 1 ? TX(`${n} modifications non enregistrées`, `${n} unsaved changes`) : TX('1 modification non enregistrée', '1 unsaved change');
  };
  view.querySelectorAll('.sw[data-k]').forEach((c) => c.addEventListener('change', () => mark(c.dataset.k, c.checked)));
  view.querySelectorAll('[data-hide]').forEach((c) => c.addEventListener('change', () => mark('obj_hide', [...view.querySelectorAll('[data-hide]')].filter((x) => !x.checked).map((x) => x.dataset.hide))));
  const of = $('#objFrom');
  of.addEventListener('input', () => { $('#objFromV').textContent = of.value + ' min'; mark('obj_from', Number(of.value)); });
  view.querySelectorAll('#bcmp a').forEach((a) => a.addEventListener('click', () => { view.querySelectorAll('#bcmp a').forEach((x) => x.classList.toggle('on', x === a)); mark('bench_cmp', a.dataset.v); }));
  const lk = $('#lanesKey');
  lk.addEventListener('change', () => mark('lanes_key', Number(lk.value)));
  view.querySelectorAll('#lanesMode a').forEach((a) => a.addEventListener('click', () => { view.querySelectorAll('#lanesMode a').forEach((x) => x.classList.toggle('on', x === a)); mark('lanes_mode', a.dataset.v); }));
  const lg = $('#lanesGap');
  lg.addEventListener('input', () => { $('#lanesGapV').textContent = Number(lg.value).toFixed(1); mark('lanes_gap', Number(lg.value)); });
  const la = $('#lanesAlways');
  la.addEventListener('change', () => mark('lanes_always', la.checked));
  $('#svCancel').addEventListener('click', () => overlaysPage());
  sv.addEventListener('click', async () => {
    const keys = Object.keys(dirty); if (!keys.length) return;
    sv.disabled = true; sv.textContent = TX('Enregistrement…', 'Saving…');
    const ok = await prefsSave(dirty);
    const back = ok ? await prefsLoad() : {};
    const good = ok && keys.every((k) => JSON.stringify(back[k]) === JSON.stringify(dirty[k]));
    sv.disabled = false; sv.textContent = TX('Enregistrer', 'Save');
    if (good) {
      keys.forEach((k) => delete dirty[k]);
      bar.classList.add('ok'); msg.textContent = TX("Enregistré. L'overlay est à jour.", 'Saved. The overlay is up to date.');
      setTimeout(() => { if (!Object.keys(dirty).length) bar.classList.remove('on', 'ok'); }, 2500);
    } else { bar.classList.add('err'); msg.textContent = TX("L'enregistrement a échoué. Réessaie, ou relance ATMapp.", 'Saving failed. Try again, or restart ATMapp.'); }
  });
}
const POOL_ROLES = [['ALL', TX('Tous les rôles', 'All roles')], ['TOP', 'Top'], ['JUNGLE', 'Jungle'], ['MIDDLE', 'Mid'], ['BOTTOM', 'Bot'], ['UTILITY', 'Support']];
const chip = (id) => `<span class="chip" data-id="${esc(id)}">${champImg((DDN.champs[id] || {}).n ? id : id)}${esc((DDN.champs[id] || {}).n || id)}<button type="button" aria-label="${TX('Retirer', 'Remove')}">×</button></span>`;
async function settingsPage() {
  document.title = TX('Réglages | ATMapp', 'Settings | ATMapp');
  const m = meGet();
  await ddNames();
  const p = inApp ? await appCall('overlay_prefs') : null;
  const feats = (p && p.features) || {};
  const prot = !p || !p.features || p.features.protect !== false;
  const row = (fr, en) => { const [b, s] = EN ? en : fr; return `<span><b>${b}</b><small>${s}</small></span>`; };
  const addC = TX('Ajouter un champion', 'Add a champion');
  view.innerHTML = `<div class="page-h"><h1>${TX('Réglages', 'Settings')}</h1></div>
    <section class="card2 set"><h2>${TX('Ton compte', 'Your account')}</h2><p class="muted">${inApp ? TX('Relié automatiquement quand le client League est ouvert. Tu peux aussi l\'écrire toi-même.', 'Linked automatically while the League client is open. You can also type it yourself.') : TX('Ton Riot ID : ton tableau de bord s\'ouvre dessus en arrivant sur le site.', 'Your Riot ID: your dashboard opens on it when you come to the site.')}</p>
      <form id="setMe" class="big-search sm" autocomplete="off"><select name="region" aria-label="${TX('Serveur', 'Server')}">${regionOptions()}</select><input name="id" placeholder="${TX('Pseudo#TAG', 'Name#TAG')}" value="${m ? esc(m.name + '#' + m.tag) : ''}" aria-label="${TX('Ton Riot ID', 'Your Riot ID')}"><button type="submit">${TX('Enregistrer', 'Save')}</button></form>
      ${inApp ? `<button class="btn ghost" id="relink" type="button">${TX('Relire depuis le client League', 'Read again from the League client')}</button>` : ''}<span id="setMsg" class="muted"></span></section>
    ${publicSite ? '' : `<section class="card2 set"><h2>${TX('Sélection des champions', 'Champ select')}</h2>
      <label class="row">${row(['Position du Saut éclair', 'Utilisée par l\'import des sorts.'], ['Flash position', 'Used when importing summoner spells.'])}<span class="seg" id="flash">${['D', 'F'].map((k) => `<a href="javascript:void 0" data-f="${k}" class="${(feats.flash || 'D') === k ? 'on' : ''}">${k === 'D' ? TX('Gauche (D)', 'Left (D)') : TX('Droite (F)', 'Right (F)')}</a>`).join('')}</span></label>
      <h3>${TX('Pool de champions', 'Champion pool')}</h3><p class="muted">${TX('Les suggestions de la sélection se limitent à ce pool. Un rôle vide utilise le pool « tous les rôles ».', 'Champ select suggestions stick to this pool. An empty role falls back to the "All roles" pool.')}</p>
      <div class="pools">${POOL_ROLES.map(([r, l]) => `<div class="pool" data-r="${r}"><b>${l}</b><span class="chips">${((feats.pool || {})[r] || []).map((c) => chip(c)).join('')}</span><input placeholder="${addC}" list="champlist"></div>`).join('')}</div>
      <h3>${TX('Liste de bans', 'Ban list')}</h3><p class="muted">${TX('Proposés en premier quand c\'est à toi de bannir.', 'Suggested first when it\'s your turn to ban.')}</p>
      <div class="pool" data-r="BANS"><span class="chips">${(feats.bans || []).map((c) => chip(c)).join('')}</span><input placeholder="${addC}" list="champlist"></div>
      <datalist id="champlist">${Object.entries(DDN.champs).sort((a, b) => a[1].n.localeCompare(b[1].n)).map(([id, c]) => `<option value="${esc(c.n)}" data-id="${esc(id)}">`).join('')}</datalist>
      ${inApp ? '' : `<p class="muted">${TX('Ces réglages s\'enregistrent dans ATMapp.', 'These settings are saved in ATMapp.')}</p>`}</section>`}
    ${inApp ? `<section class="card2 set"><h2>Application</h2><label class="row">${row(['Démarrer avec Windows', 'ATMapp se lance dans la zone de notification (près de l\'horloge), sans fenêtre.'], ['Start with Windows', 'ATMapp starts in the notification area (next to the clock), with no window.'])}<input type="checkbox" class="sw" id="autoS"></label>
      <label class="row">${row(['Continuer en arrière-plan', 'Désactivé : fermer la fenêtre ATMapp ferme tout (overlays compris). Activé : elle se range près de l\'horloge et les overlays continuent.'], ['Keep running in the background', 'Off: closing the ATMapp window closes everything (overlays too). On: it tucks away next to the clock and the overlays keep running.'])}<input type="checkbox" class="sw" id="bgRun"${feats.background ? ' checked' : ''}></label>
      <div class="row">${row(['Collector (collecte de données)', 'Un programme à part, qui télécharge en continu des parties de tous les rangs dans 4 régions pour la tierlist, les builds et les matchups. Lance-le avec Collector.bat ; ferme-le depuis son icône près de l\'horloge. ATMapp marche avec ou sans lui.'], ['Collector (data collection)', 'A separate program that keeps downloading games from every rank in 4 regions for the tier list, builds and matchups. Start it with Collector.bat and close it from its icon next to the clock. ATMapp works with or without it.'])}<b id="colState" class="muted">…</b></div>
      <label class="row">${row(['Ouvrir « Partie en direct » au début de chaque partie', 'Les 10 joueurs (rang, forme, stats sur leur champion) s\'affichent sur ton 2e écran dès que la partie commence, sans prendre la main sur le jeu.'], ['Open "Live game" when each game starts', 'All 10 players (rank, form, stats on their champion) show on your second screen as soon as the game starts, without stealing focus from the game.'])}<input type="checkbox" class="sw" id="liveOpen"${feats.live_open === false ? '' : ' checked'}></label>
      <label class="row">${row(['Ouvrir cachée', 'Au lancement, seule l\'icône près de l\'horloge apparaît.'], ['Start hidden', 'On launch, only the icon next to the clock shows up.'])}<input type="checkbox" class="sw" id="startHidden"${feats.start_hidden_ui ? ' checked' : ''}></label></section>` : ''}
    ${inApp ? `<section class="card2 set"><h2>Overlay</h2><label class="row">${row(['Cacher l\'overlay des captures et des streams', 'Décoche pour pouvoir faire des captures d\'écran de l\'overlay.'], ['Hide the overlay from captures and streams', 'Uncheck to take screenshots of the overlay.'])}<input type="checkbox" class="sw" id="prot"${prot ? ' checked' : ''}></label></section>` : ''}
    <section class="card2 set"><h2>${TX('À propos', 'About')}</h2><p class="muted">ATMapp${esc(status.version ? TX(', données du jeu ', ', game data ') + status.version : '')}. ${publicSite ? '' : status.key ? TX('Clé Riot trouvée. ', 'Riot key found. ') : TX('Aucune clé Riot : lance cle-riot.bat. ', 'No Riot key: run cle-riot.bat. ')}${TX('Les statistiques viennent de l\'API Riot. ATMapp n\'est pas affilié à Riot Games.', 'Stats come from the Riot API. ATMapp isn\'t affiliated with Riot Games.')}</p></section>`;
  const f = $('#setMe');
  f.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(f); if (!id) return; const [n, t] = id.split('#'); meSet({ name: n.trim(), tag: t.trim(), region: f.region.value, auto: false }); $('#setMsg').textContent = TX('Enregistré.', 'Saved.'); });
  const rl = $('#relink');
  if (rl) rl.addEventListener('click', async () => { $('#setMsg').textContent = (await meFromClient()) ? TX('Compte relu depuis le client.', 'Account read again from the client.') : TX('Client League introuvable : lance-le puis réessaie.', 'League client not found. Open it and try again.'); settingsPage(); });
  // pool, bans, Saut eclair
  const save = () => {
    const pool = {};
    view.querySelectorAll('.pool[data-r]').forEach((el) => { const ids = [...el.querySelectorAll('.chip')].map((c) => c.dataset.id); if (el.dataset.r === 'BANS') appCall('set_feature_value', { key: 'bans', value: ids }); else pool[el.dataset.r] = ids; });
    appCall('set_feature_value', { key: 'pool', value: pool });
  };
  view.querySelectorAll('.pool').forEach((el) => {
    const inp = el.querySelector('input');
    const add = () => {
      const v = inp.value.trim().toLowerCase();
      const e = Object.entries(DDN.champs).find(([id, c]) => c.n.toLowerCase() === v || id.toLowerCase() === v);
      if (!e) return;
      if (![...el.querySelectorAll('.chip')].some((c) => c.dataset.id === e[0])) el.querySelector('.chips').insertAdjacentHTML('beforeend', chip(e[0]));
      inp.value = ''; save();
    };
    inp.addEventListener('change', add);
    inp.addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { ev.preventDefault(); add(); } });
    el.addEventListener('click', (ev) => { const b = ev.target.closest('.chip button'); if (b) { b.parentElement.remove(); save(); } });
  });
  view.querySelectorAll('#flash a').forEach((a) => a.addEventListener('click', () => { view.querySelectorAll('#flash a').forEach((x) => x.classList.toggle('on', x === a)); appCall('set_feature_value', { key: 'flash', value: a.dataset.f }); }));
  const au = $('#autoS');
  if (au) { appCall('autostart', {}).then((v) => { au.checked = !!v; }); au.addEventListener('change', async () => { au.checked = !!(await appCall('autostart', { set: au.checked })); }); }
  const bgr = $('#bgRun');
  if (bgr) bgr.addEventListener('change', () => appCall('set_feature', { key: 'background', on: bgr.checked }));
  const cst = $('#colState');
  if (cst) appCall('collect_status').then((c) => { cst.textContent = c && c.collector ? TX(`En marche · ${nf(c.matches)} parties`, `Running · ${nf(c.matches)} games`) : TX('Arrêté', 'Stopped') + (c ? ` · ${nf(c.matches)} ${TX('parties', 'games')}` : ''); cst.className = c && c.collector ? 'win-t' : 'muted'; });
  const lo = $('#liveOpen');
  if (lo) lo.addEventListener('change', () => appCall('set_feature', { key: 'live_open', on: lo.checked }));
  const sh = $('#startHidden');
  if (sh) sh.addEventListener('change', () => appCall('set_feature', { key: 'start_hidden_ui', on: sh.checked }));
  const pr = $('#prot');
  if (pr) pr.addEventListener('change', () => appCall('set_feature', { key: 'protect', on: pr.checked }));
}

// ---------------------------------------------------------------- sélection des champions (dans la fenêtre ATM)
const tauriListen = window.__TAURI__ && window.__TAURI__.event && window.__TAURI__.event.listen;
let csState = null, csList = [], csDraft = null, csKey = '', csMsg = '';
const champOfKey = (k) => (DDN ? Object.entries(DDN.champs).find(([, c]) => c.k === k) : null);
const ROLE_UP2 = { top: 'TOP', jungle: 'JUNGLE', middle: 'MIDDLE', bottom: 'BOTTOM', utility: 'UTILITY' };
async function csRefresh() {
  const s = csState;
  if (!s || !s.active || s.phase === 'LOADING') return;
  const me = (s.players || []).find((p) => p.cell === s.me);
  const myC = me && champOfKey(me.championId);
  const allies = (s.players || []).map((p) => champOfKey(p.championId)).filter(Boolean).map((c) => c[0]);
  const enemies = (s.enemies || []).map(champOfKey).filter(Boolean).map((c) => c[0]);
  const role = me ? ROLE_UP2[(me.pos || '').toLowerCase()] || '' : '';
  const key = [myC && myC[0], role, allies, enemies].join('|');
  if (key === csKey) return;
  csKey = key;
  csDraft = await appCall('draft', { me: myC ? myC[0] : '', role, allies, enemies, owned: [] });
  if (LP().startsWith('/champselect')) csDraw();
}
// ---- styles de compo (comme les pros) : champions typiques de chaque style ----
const STYLE_CH = {
  // champions typiques de chaque style ; « protect » = desengagement et protection du carry
  engage: 'Malphite Amumu Leona Nautilus Ornn Sejuani Zac Rell Alistar Rakan JarvanIV Vi MonkeyKing Kennen Sion Maokai Gragas Diana Galio Lissandra Skarner Poppy Rammus Hecarim Nocturne Ksante Gnar Orianna Seraphine Annie Neeko Rumble Kled Ambessa Mel'.split(' '),
  pick: 'Ahri Leblanc Thresh Blitzcrank Pyke Zed Evelynn Rengar Nidalee Elise Morgana Qiyana Talon Kayn KhaZix Ashe Bard TwistedFate Lux Xerath Zoe Akali Shaco Fizz Naafiri'.split(' '),
  poke: 'Jayce Xerath Ziggs Varus Ezreal Lux Zoe Velkoz Nidalee Corki Hwei Caitlyn Jhin Karma Smolder Kalista Aurora Syndra Heimerdinger'.split(' '),
  split: 'TwistedFate Leblanc Fiora Jax Tryndamere Camille Yorick Nasus Gwen Trundle Shen Sion Riven Irelia Yone Quinn Udyr Garen Olaf Darius Kayle Aatrox'.split(' '),
  protect: 'Lulu Janna Karma Milio Soraka Yuumi Nami Renata Sona Taric Braum Zilean Kayle Ivern Seraphine Kogmaw KogMaw Aphelios Jinx Twitch Vayne Zeri'.split(' '),
};
const STYLE = EN ? {
  engage: ['Teamfight / engage', 'Group up around dragons and Baron, and look for the 5v5.'],
  pick: ['Pick', 'Take vision and catch isolated targets before every objective.'],
  poke: ['Poke / siege', 'Chip them down from range, siege towers, and avoid close fights.'],
  split: ['Split push', 'One player pushes a side lane while the other 4 hold mid.'],
  protect: ['Protect / disengage', 'Everything revolves around the carry: peel anyone who dives them and let them deal damage.'],
} : {
  engage: ['Teamfight / engage', 'Jouez groupés autour des dragons et du Baron, et cherchez le combat à 5.'],
  pick: ['Pick', 'Prenez la vision et attrapez les cibles isolées avant chaque objectif.'],
  poke: ['Poke / siège', 'Affaiblissez à distance, assiégez les tours, et évitez les combats rapprochés.'],
  split: ['Split-push', 'Un joueur pousse sur le côté pendant que les 4 autres tiennent le mid.'],
  protect: ['Protéger / désengager', 'Tout tourne autour du carry : repoussez ceux qui plongent sur lui et laissez-le frapper.'],
};
// qui bat qui : chaque style en bat deux et perd contre deux (guide « The Five Team Compositions », Dignitas)
const STYLE_BEATS = { engage: ['poke', 'split'], protect: ['engage', 'pick'], poke: ['protect', 'pick'], pick: ['split', 'engage'], split: ['poke', 'protect'] };
function styleOf(list) {
  const sc = {}; Object.keys(STYLE_CH).forEach((k) => { sc[k] = list.filter((c) => STYLE_CH[k].includes(c)).length; });
  const best = Object.entries(sc).sort((a, b) => b[1] - a[1])[0];
  return best && best[1] >= 2 ? best[0] : null;
}
// ---- analyse de draft : profil de degats et solidite des deux compos (Data Dragon : attaque / magie / defense),
// puis les suggestions de ton role reclassees selon ce qui manque a ton equipe et ce qui marche contre la leur.
const cInfo = (c) => (DDN.champs[c] || {}).i || [0, 0, 0];
const cTags = (c) => (DDN.champs[c] || {}).t || [];
const dmgType = (c) => { const [a, m] = cInfo(c); if (!a && !m) return '?'; return Math.abs(a - m) <= 1 && a >= 5 && m >= 5 ? 'mixte' : m > a ? 'AP' : 'AD'; };
const isFront = (c) => cInfo(c)[2] >= 6 || cTags(c).includes('Tank');
function compOf(list) {
  const t = { AD: 0, AP: 0, mixte: 0, front: 0, n: list.length };
  list.forEach((c) => { const d = dmgType(c); if (t[d] != null) t[d]++; if (isFront(c)) t.front++; });
  return t;
}
// Allie anonyme (Classee Solo/Duo) : pas de profil, seulement ce que dit son champion
const ROLE_OF_POS = { top: 'TOP', jungle: 'JUNGLE', middle: 'MIDDLE', mid: 'MIDDLE', bottom: 'BOTTOM', utility: 'UTILITY', support: 'UTILITY' };
function champCard(x, c) {
  const pos = ROLE_OF_POS[(x.pos || '').toLowerCase()] || '';
  if (!c) return `<div class="card2 csp anon"><span class="ph"></span><div><b>${TX('Allié', 'Ally')}${pos ? ' · ' + esc(ROLE_FR[pos] || '') : ''}</b><small>${TX('Pseudo masqué par le client · pas encore de champion', 'Name hidden by the client · no champion yet')}</small></div></div>`;
  const id = c[0], d = dmgType(id), front = isFront(id);
  const style = Object.keys(STYLE_CH).find((k) => STYLE_CH[k].includes(id));
  const tc = tierCache['ranked|'] || tierCache['ranked|' + (typeof tlRank === 'string' ? tlRank : '')];
  const tl = (tc && tc.d && tc.d.champs) || [];
  const e = tl.find((t) => t.key === id && (!pos || t.role === pos)) || tl.find((t) => t.key === id);
  const tags = [d !== '?' ? `<span class="tg ${d === 'AP' ? 'info' : 'good'}">${d === 'mixte' ? TX('Dégâts mixtes', 'Mixed damage') : d}</span>` : '', front ? `<span class="tg warn">${TX('Solide', 'Tanky')}</span>` : '', style ? `<span class="tg">${esc(STYLE[style][0])}</span>` : ''].join('');
  return `<div class="card2 csp anon">${champImg(id)}<div><b>${esc((DDN.champs[id] || {}).n || id)}</b>
      <small>${pos ? esc(ROLE_FR[pos] || '') + ' · ' : ''}${TX('pseudo masqué', 'name hidden')}${e ? TX(` · ${nf(e.wr, 1)}\u00a0% de victoires, tier ${esc(e.tier)}`, ` · ${nf(e.wr, 1)}% win rate, tier ${esc(e.tier)}`) : ''}</small><div class="tags">${tags}</div></div></div>`;
}
function draftAnalysis(allies, enemies, me, sugg) {
  const mine = compOf(allies.filter((c) => c !== me)), theirs = compOf(enemies);
  const needAP = mine.n >= 2 && mine.AP + mine.mixte === 0, needAD = mine.n >= 2 && mine.AD + mine.mixte === 0, needFront = mine.n >= 2 && mine.front === 0;
  const notes = [];
  if (needAP) notes.push(['warn', TX('Ton équipe n\'a pas de dégâts magiques : un champion AP rendra l\'armure adverse inutile.', 'Your team has no magic damage. An AP champion makes their armor useless.')]);
  if (needAD) notes.push(['warn', TX('Ton équipe n\'a pas de dégâts physiques : un champion AD équilibrera.', 'Your team has no physical damage. An AD champion will balance it out.')]);
  if (needFront) notes.push(['warn', TX('Pas de frontline dans ton équipe : un champion solide pour encaisser et engager aidera.', 'No frontline on your team. A tanky champion to soak damage and engage will help.')]);
  if (theirs.n >= 3 && theirs.AD >= theirs.n - 1) notes.push(['info', TX(`Leur équipe frappe surtout en physique (${theirs.AD} AD) : l'armure sera très rentable.`, `Their team is mostly physical damage (${theirs.AD} AD), so armor pays off big.`)]);
  if (theirs.n >= 3 && theirs.AP >= theirs.n - 1) notes.push(['info', TX(`Leur équipe frappe surtout en magique (${theirs.AP} AP) : pense résistance magique.`, `Their team is mostly magic damage (${theirs.AP} AP), so think magic resist.`)]);
  if (theirs.front >= 2) notes.push(['info', TX(`${theirs.front} champions solides en face : des dégâts en % de PV ou de la pénétration seront utiles.`, `${theirs.front} tanky champions on their side: % health damage or penetration will help.`)]);
  const nm = (c) => esc((DDN.champs[c] || {}).n || c);
  const myStyle = styleOf(allies), theirStyle = styleOf(enemies);
  const sty = (k) => STYLE[k][0].toLowerCase();
  const want = myStyle || (theirStyle && Object.keys(STYLE_BEATS).find((k) => STYLE_BEATS[k].includes(theirStyle))); // style a renforcer, ou un style qui bat le leur
  if (myStyle && theirStyle && STYLE_BEATS[myStyle].includes(theirStyle)) notes.push(['good', TX(`Votre ${sty(myStyle)} est bien placé contre leur ${sty(theirStyle)}.`, `Your ${sty(myStyle)} comp is well set up against their ${sty(theirStyle)}.`)]);
  if (myStyle && theirStyle && STYLE_BEATS[theirStyle].includes(myStyle)) notes.push(['warn', TX(`Leur ${sty(theirStyle)} a l'avantage sur votre ${sty(myStyle)} : jouez sur vos points forts et évitez leur terrain.`, `Their ${sty(theirStyle)} has the edge over your ${sty(myStyle)}. Play to your strengths and avoid their kind of fight.`)]);
  const list = (sugg || []).map((x) => {
    let bonus = 0; const why = [];
    if (want && STYLE_CH[want].includes(x.champ)) { bonus += 1; why.push(['info', myStyle ? TX(`Renforce votre ${sty(want)}`, `Fits your ${sty(want)}`) : TX(`Bon contre leur ${sty(theirStyle)}`, `Good against their ${sty(theirStyle)}`)]); }
    const d = dmgType(x.champ);
    if (needAP && (d === 'AP' || d === 'mixte')) { bonus += 1.5; why.push(['good', TX('Apporte des dégâts magiques', 'Adds magic damage')]); }
    if (needAD && (d === 'AD' || d === 'mixte')) { bonus += 1.5; why.push(['good', TX('Apporte des dégâts physiques', 'Adds physical damage')]); }
    if (needFront && isFront(x.champ)) { bonus += 1.5; why.push(['good', TX('Apporte une frontline', 'Adds a frontline')]); }
    const vs = (x.vs || []).slice().sort((a, b) => b.d - a.d);
    vs.filter((v) => v.d >= 1.5).slice(0, 2).forEach((v) => why.push(['good', TX(`Fort contre ${nm(v.foe)} (+${nf(v.d, 1)}\u00a0%)`, `Strong vs ${nm(v.foe)} (+${nf(v.d, 1)}%)`)]));
    vs.filter((v) => v.d <= -1.5).slice(-1).forEach((v) => why.push(['bad', TX(`Difficile contre ${nm(v.foe)} (${nf(v.d, 1)}\u00a0%)`, `Tough vs ${nm(v.foe)} (${nf(v.d, 1)}%)`)]));
    return Object.assign({}, x, { score2: (x.score || 0) + bonus, why });
  }).sort((a, b) => b.score2 - a.score2).slice(0, 6);
  const bar = (t) => (EN
    ? `${t.AD} AD · ${t.AP} AP${t.mixte ? ` · ${t.mixte} mixed` : ''} · ${t.front} tank${t.front === 1 ? '' : 's'}`
    : `${t.AD} AD · ${t.AP} AP${t.mixte ? ` · ${t.mixte} mixte` : ''} · ${t.front} solide${t.front > 1 ? 's' : ''}`);
  return `<h3>${TX('Analyse de draft', 'Draft analysis')}</h3>
    <div class="dr-comp"><div><small>${TX('Ton équipe', 'Your team')}</small><b>${mine.n ? bar(mine) : '–'}</b>${myStyle ? `<em>${STYLE[myStyle][0]}</em><small>${STYLE[myStyle][1]}</small>` : ''}</div>
      <div><small>${TX('En face', 'Enemy team')}</small><b>${theirs.n ? bar(theirs) : TX('aucun pick', 'no picks')}</b>${theirStyle ? `<em>${STYLE[theirStyle][0]}</em><small>${STYLE[theirStyle][1]}</small>` : ''}</div></div>
    ${notes.length ? `<ul class="dr-notes">${notes.map(([c, t]) => `<li class="${c}">${t}</li>`).join('')}</ul>` : ''}
    <h3>${TX('Quoi prendre', 'What to pick')}</h3>${list.length ? `<div class="dr-sug">${list.map((x) => `<div class="dr-s">${champImg(x.champ)}<div><b>${nm(x.champ)}</b> <small>${TX(`${nf(x.wr, 1)}\u00a0% de victoires`, `${nf(x.wr, 1)}% win rate`)}</small>
      <div class="dr-why">${x.why.map(([c, t]) => `<span class="tg ${c}">${t}</span>`).join('') || `<span class="tg">${TX('Solide dans ce rôle', 'Solid in this role')}</span>`}</div></div></div>`).join('')}</div>` : `<p class="muted">${TX('Dès que ton rôle est connu.', 'As soon as your role is known.')}</p>`}`;
}
function csDraw() {
  const el = $('#cs');
  if (!el) return;
  const s = csState;
  if (!s || !s.active) { el.innerHTML = `<div class="rec-empty card2">${TX('<b>Pas de sélection en cours</b><small>Cette page se remplit toute seule dès que tu entres en sélection des champions.</small>', '<b>No champ select in progress</b><small>This page fills itself in as soon as you enter champ select.</small>')}</div>`; return; }
  const b = csDraft && csDraft.build;
  const pg = b && b.pages && b.pages[0];
  const flashD = ((csFeats || {}).flash || 'D') === 'D';
  const sp = b && b.spells && b.spells[0] ? b.spells[0].k.split('-').map(Number) : [];
  const spells = sp.includes(4) ? (flashD ? [4, sp.find((x) => x !== 4)] : [sp.find((x) => x !== 4), 4]) : sp;
  const items = b ? (b.items || []).slice(0, 7).map((x) => Number(x.k)) : [];
  const build = b ? `<div class="card2 csb"><div class="csb-h">${champImg(b.champ)}<div><b>${esc((DDN.champs[b.champ] || {}).n || b.champ)}</b><small>${TX(`${nf(b.wr, 1)}\u00a0% de victoires sur ${nf(b.g)} parties`, `${nf(b.wr, 1)}% win rate over ${nf(b.g)} games`)}</small></div><button class="btn" id="csImp" type="button">${TX('Importer dans le client', 'Import to client')}</button></div>
      <h3>Runes</h3>${pg ? `<div class="rp2-r">${runeImg(pg.perks[0], 'ks')}<div>${pg.perks.slice(1, 4).map((x) => runeImg(x)).join('')}</div>${runeImg(pg.sub, 'st')}<div>${pg.perks.slice(4, 6).map((x) => runeImg(x)).join('')}</div></div><div class="rp2-s">${pg.perks.slice(6, 9).map((x) => `<span>${esc(SHARD_FR[x] || x)}</span>`).join('')}<small class="muted">${TX(`${nf(pg.pick, 1)}\u00a0% des parties · ${nf(pg.wr, 1)}\u00a0%`, `${nf(pg.pick, 1)}% of games · ${nf(pg.wr, 1)}%`)}</small></div>` : `<p class="muted">${TX('Page complète bientôt (collecte en cours).', 'Full page soon (still collecting games).')}</p>`}
      <div class="csb-row"><div><h3>${TX('Sorts', 'Summoner spells')}</h3><div class="scasts">${spells.map((k) => spellImg(k)).join('')}</div></div>
        <div><h3>${TX('Compétences', 'Skills')}</h3><div class="skx2">${(b.skills && b.skills[0] ? b.skills[0].k.split('') : []).map((k) => `<kbd>${k}</kbd>`).join('<i>›</i>')}</div></div></div>
      <h3>${TX('Objets', 'Items')}</h3><div class="its big">${items.map((x) => itemImg(x)).join('')}</div><p class="imp-msg">${esc(csMsg)}</p></div>`
    : `<div class="card2 csb">${TX('<b>Choisis ton champion</b><p class="muted">Le build complet (runes, sorts, objets) s\'affiche ici, prêt à être importé.</p>', '<b>Pick your champion</b><p class="muted">The full build (runes, spells, items) shows up here, ready to import.</p>')}</div>`;
  const dp = csDraft && csDraft.draft;
  const side = `<div class="card2 css">
      ${draftAnalysis((csState.players || []).map((p) => champOfKey(p.championId)).filter(Boolean).map((c) => c[0]), (csState.enemies || []).map(champOfKey).filter(Boolean).map((c) => c[0]), b && b.champ, csDraft && csDraft.suggestions)}</div>`;
  // etat en direct (champions) + profils charges (meme ordre) ; un joueur anonyme garde son anonymat
  const live = (s.players || []).length ? s.players : csList;
  const cards = live.map((p, i) => {
    const l = csList[i] && (csList[i].puuid || '') === (p.puuid || '') ? csList[i] : {};
    const x = Object.assign({}, p, { name: l.name || p.name, tag: l.tag || p.tag, prof: l.prof || (p.visible === false || !p.puuid ? { hidden: true } : { loading: true }) });
    const pr = x.prof || {};
    const c = champOfKey(x.championId);
    if (pr.hidden) return champCard(x, c);
    return `<div class="card2 csp ${x.side === 'enemy' ? 'en' : ''}">${c ? champImg(c[0]) : '<span class="ph"></span>'}<div><b>${esc(x.name || '…')}<small>${x.tag ? '#' + esc(x.tag) : ''}</small></b>
      <small>${pr.tier ? esc(rankShort(pr.tier, pr.div)) + (pr.lp != null ? ' · ' + nf(pr.lp) + ' LP' : '') : pr.loading ? TX('chargement…', 'loading…') : TX('non classé', 'unranked')}</small></div>
      ${pr.n ? `<span class="csw"><b class="${pr.wr >= 50 ? 'win-t' : 'loss-t'}">${pr.wr}${TX('\u00a0%', '%')}</b><small>${pr.n} ${TX('parties', 'games')} · KDA ${nf(pr.kda, 2)}</small></span>` : ''}</div>`;
  }).join('');
  el.innerHTML = s.phase === 'LOADING' ? `<h2 class="sec-h">${TX('Écran de chargement', 'Loading screen')}</h2><div class="cspl">${cards}</div>` : `<div class="cs-g">${build}${side}</div><h2 class="sec-h">${TX('Ton équipe', 'Your team')}</h2><div class="cspl">${cards}</div>`;
  const ib = $('#csImp');
  if (ib) ib.addEventListener('click', async () => {
    ib.disabled = true; csMsg = TX('Import en cours…', 'Importing…');
    const ch = DDN.champs[b.champ] || {};
    const r = await appCall('import_build', { champKey: ch.k || 0, champName: ch.n || b.champ, page: pg || null, spells: spells.length === 2 ? spells : null, blocks: [{ type: `Build ATMapp (${nf(b.wr, 1)}${TX('\u00a0%', '%')})`, items: items.map((id) => ({ id: String(id), count: 1 })) }, { type: TX('Consommables', 'Consumables'), items: [{ id: '2003', count: 1 }, { id: '2055', count: 1 }] }] });
    csMsg = r ? Object.entries(r).map(([k, ok]) => `${(EN ? { runes: 'Runes', spells: 'Spells', items: 'Items' } : { runes: 'Runes', spells: 'Sorts', items: 'Objets' })[k]} ${ok ? '✓' : '✗'}`).join(' · ') : TX('Client League introuvable', 'League client not found');
    csDraw();
  });
}
let csFeats = null;
async function champSelectPage() {
  document.title = TX('Sélection | ATMapp', 'Champ select | ATMapp');
  await ddNames();
  // winrates des champions pour les allies anonymes (tierlist en cache)
  tierData('ranked').then(() => { if (LP().startsWith('/champselect') && typeof csDraw === 'function') csDraw(); }).catch(() => {});
  const p = inApp ? await appCall('overlay_prefs') : null;
  csFeats = (p && p.features) || {};
  view.innerHTML = `<div class="page-h"><h1>${TX('Sélection des champions', 'Champ select')}</h1>${inApp ? `<label class="rec-sw"><input type="checkbox" class="sw" id="csFocus"${csFeats.cs_focus ? ' checked' : ''}><span>${TX('Ouvrir cette page au début de chaque sélection', 'Open this page when each champ select starts')}</span></label>` : ''}</div>
    ${tauriListen ? '' : `<p class="note-app">${TX('Cette page vit dans ATMapp : elle lit la sélection depuis le client League.', 'This page lives in ATMapp: it reads champ select from the League client.')}</p>`}<div id="cs"></div>`;
  const cf = $('#csFocus');
  if (cf) cf.addEventListener('change', () => appCall('set_feature', { key: 'cs_focus', on: cf.checked }));
  csDraw();
}
if (tauriListen) {
  tauriListen('lobby-state', (e) => { csState = e.payload; if (!csState || !csState.active) { csList = []; csDraft = null; csKey = ''; csMsg = ''; } csRefresh(); if (LP().startsWith('/champselect')) csDraw(); });
  tauriListen('lobby', (e) => { csList = e.payload || []; if (LP().startsWith('/champselect')) csDraw(); });
  tauriListen('goto', (e) => { if (typeof e.payload === 'string') go(e.payload); });
}

// ---------------------------------------------------------------- recherche globale (joueurs + champions + pros)
function globalExtras(q) {
  const f = (x) => x.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/[^a-z0-9]/g, '');
  const k = f(q);
  if (!k) return [];
  // le nom exact d'abord : « T1 » est l'equipe avant le joueur T1nny, « Vi » passe avant Viego
  const best = (l) => l.sort((a, b) => b.x - a.x).slice(0, 3);
  const champs = DDN ? best(Object.entries(DDN.champs).filter(([id, c]) => f(c.n).startsWith(k) || f(id).startsWith(k)).map(([id, c]) => ({ kind: 'champ', id, name: c.n, x: f(c.n) === k || f(id) === k }))) : [];
  const pros = [];
  if (prosCache) prosCache.leagues.forEach((l) => l.teams.forEach((t) => { if (f(t.name).startsWith(k) || f(t.short || '') === k) pros.push({ kind: 'pro', name: t.name, team: l.key, league: l.key, role: TX('équipe', 'team'), x: f(t.name) === k || f(t.short || '') === k }); t.players.forEach((p) => { if (f(p.id).startsWith(k)) pros.push({ kind: 'pro', name: p.id, team: `${t.name} · ${l.key}`, league: l.key, role: p.role, x: f(p.id) === k }); }); }));
  const exact = best(pros).filter((p) => p.x);
  return champs.some((c) => c.x) || !exact.length ? champs.concat(best(pros)) : exact.concat(champs, best(pros).filter((p) => !p.x));
}

// ---------------------------------------------------------------- barre latérale, raccourcis
function sideActive() {
  const h = LP(), links = [...document.querySelectorAll('.a-nav a[data-nav]')];
  // le lien le plus precis gagne : /tierlist/aram allume « ARAM », pas « Tier list »
  const hit = (k) => (k === 'dash' ? h === '/' || h.startsWith('/game') : h === '/' + k || h.startsWith('/' + k + '/') || (k === 'matchups' && h.startsWith('/matchup/')) || (k === 'tierlist' && h.startsWith('/champion/')));
  const best = links.filter((a) => hit(a.dataset.nav)).sort((a, b) => b.dataset.nav.length - a.dataset.nav.length)[0];
  links.forEach((a) => {
    a.classList.toggle('on', a === best);
    if (a === best) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current');
  });
}
(function clientInit() {
  document.addEventListener('keydown', (e) => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); const i = $('#topSearch input[name=id]'); if (i) i.focus(); } });
  const nb = (id, fn) => { const b = $(id); if (b) b.addEventListener('click', fn); };
  nb('#nav-back', () => history.back());
  nb('#nav-fwd', () => history.forward());
  nb('#nav-reload', () => route());
  drawAccount();
  const ts = $('#topSearch input[name=id]');
  if (ts) { ts.dataset.global = '1'; ts.placeholder = TX('Joueur#TAG, champion, équipe, pro…', 'Player#TAG, champion, team, pro…'); }
  ddNames();
  api('/api/pros', true).then((d) => { prosCache = d; }).catch(() => {});
  if (inApp) {
    document.body.classList.add('in-app');
    meFromClient().then((ok) => { if (ok && LP() === '/') route(); });
    setInterval(meFromClient, 60000);
  }
})();


// ---------------------------------------------------------------- recherche multiple (salon, équipe Clash)
// Colle les messages du salon (« Pseudo#TAG a rejoint le salon ») ou une liste de Riot ID.
// Texte du client nettoye (caracteres invisibles, # pleine chasse), lu ligne par ligne : { ok: Riot ID reconnus
// (10 au plus), noTag: noms sans #tag (jamais devines), ignored: lignes sans joueur }. Teste par scratchpad/multi-test.js.
function parseLobby(t) {
  const clean = String(t || '').replace(/[​-‏‪-‮⁠-⁩﻿]/g, '').replace(/[  ]/g, ' ').replace(/＃/g, '#');
  const LOBBY = /\s*(?:joined the lobby|has joined the lobby|left the lobby|has left the lobby|a rejoint le salon|a quitté le salon|joined|left)\.?\s*$/i;
  const LEFT = /(?:left the lobby|a quitté le salon)\.?\s*$/i;
  const tidy = (s) => s.replace(/^\s*\[?\d{1,2}:\d{2}(?::\d{2})?\]?\s*/, '').replace(/^[\s:>•*\-–]+/, '').trim();
  const ok = [], noTag = [], ignored = [];
  const key = (id) => id.toLowerCase();
  const nameLike = (s) => s.length >= 2 && s.length <= 16 && !/[#:]/.test(s) && s.split(/\s+/).length <= 3;
  for (const raw of clean.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line) continue;
    // message du chat « Pseudo#TAG: texte » : une seule entree, le texte apres « : » n'est pas decoupe
    const chat = /^(.*?#\s*[\p{L}\p{N}]{2,5})\s*:/u.exec(line);
    const left = LEFT.test(line);
    // liste « A#EUW, B, C#KR » : decoupee aux virgules ; une phrase avec une virgule reste une seule ligne
    const parts = line.split(/[,;]/);
    const segs = chat ? [chat[1]] : parts.some((p) => p.includes('#')) || parts.every((p) => nameLike(tidy(p.replace(LOBBY, '')))) ? parts : [line];
    for (const seg0 of segs) {
      const seg = tidy(seg0), whole = chat || segs.length === 1 ? line : seg0.trim();
      if (!seg) continue;
      const m = /^(.+?)\s*#\s*([\p{L}\p{N}]{2,5})(?![\p{L}\p{N}])/u.exec(seg.replace(LOBBY, ''));
      if (m) {
        const name = tidy(m[1]);
        if (name.length < 2 || name.length > 16) { ignored.push(whole); continue; }
        const id = `${name}#${m[2]}`;
        const i = ok.findIndex((x) => key(x) === key(id));
        if (left) { if (i >= 0) ok.splice(i, 1); ignored.push(whole); } else if (i < 0) ok.push(id);
        continue;
      }
      // pas de #tag : un nom (ligne du salon ou element d'une liste) est signale, une phrase est ignoree
      const name = tidy(seg.replace(LOBBY, ''));
      if (!left && nameLike(name)) { if (!noTag.some((x) => key(x) === key(name))) noTag.push(name); } else ignored.push(whole);
    }
  }
  return { ok: ok.slice(0, 10), noTag, ignored: [...new Set(ignored)], extra: ok.slice(10) };
}
let multiLast = null; // dernier texte analyse : lignes ignorees et noms sans #tag, affiches apres la navigation
async function multiPage(reg, list) {
  document.title = TX('Recherche multiple : analyse ton salon | ATMapp', 'Multi-search: scout your lobby | ATMapp');
  const ids = (list || '').split('|').filter(Boolean);
  const form = `<form class="hs hs-t" id="mf"><label class="sr-only" for="mft">${TX('Riot ID ou messages du salon', 'Riot IDs or lobby chat')}</label><textarea id="mft" name="t" rows="4" placeholder="${TX('Pseudo#EUW a rejoint le salon&#10;Autre joueur#1234 a rejoint le salon', 'Name#EUW joined the lobby&#10;Other player#1234 joined the lobby')}">${esc(ids.join('\n'))}</textarea>
      <label class="sr-only" for="mfr">${TX('Serveur', 'Server')}</label><select id="mfr" name="region">${regionOptions()}</select><button type="submit">${TX('Analyser', 'Analyze')}</button></form><p class="hs-e" id="mfe" role="status"></p>`;
  view.innerHTML = `<article class="seo" style="--h:282">${toolHero('Kaisa', TX('Recherche multiple', 'Multi-search'), TX('Coller les messages du salon (« Pseudo#TAG a rejoint le salon ») ou des Riot ID séparés par des virgules. Jusqu\'à 10 joueurs.', 'Paste the lobby chat ("Name#TAG joined the lobby") or comma-separated Riot IDs. Up to 10 players.'), form, ids.length ? '' : 'tool')}
    <div class="a-mnotes" id="mfn"></div><div id="mg"></div><div class="a-mnotes" id="mnf"></div></article>`;
  const f = $('#mf');
  f.region.value = REG[reg] ? reg : region;
  // noms sans #tag, lignes ignorees, joueurs au-dela de 10 : listes sous le formulaire (meme texte apres la navigation)
  const notes = (p) => {
    const li = (l) => l.map((x) => `<li>${esc(x)}</li>`).join('');
    $('#mfn').innerHTML = (p.noTag.length ? `<h2 class="a-sub">${TX('Sans #tag', 'Missing #tag')}</h2><p>${TX('Ajoute le #tag de ces joueurs (Pseudo#EUW) : on ne le devine pas, pour ne pas afficher quelqu\'un d\'autre.', 'Add the #tag for these players (Name#EUW): we don\'t guess it, so we never show someone else.')}</p><ul>${li(p.noTag)}</ul>` : '')
      + (p.extra.length ? `<h2 class="a-sub">${TX('Au-delà de 10 joueurs', 'Over 10 players')}</h2><ul>${li(p.extra)}</ul>` : '')
      + (p.ignored.length ? `<details><summary>${TX(`Lignes ignorées (${p.ignored.length})`, `Ignored lines (${p.ignored.length})`)}</summary><ul>${li(p.ignored)}</ul></details>` : '');
  };
  f.addEventListener('submit', (e) => {
    e.preventDefault();
    const p = parseLobby(f.t.value);
    multiLast = p;
    notes(p);
    if (!p.ok.length) { $('#mfe').textContent = TX('Aucun Riot ID trouvé : il faut le pseudo et le #tag.', 'No Riot ID found: you need the name and the #tag.'); return; }
    go(`/multi/${f.region.value}/${p.ok.map(encodeURIComponent).join('|')}`);
  });
  if (multiLast && multiLast.ok.join('|') === ids.join('|')) notes(multiLast);
  if (!ids.length) return;
  const missing = [];
  const notFound = (id) => { missing.push(id); $('#mnf').innerHTML = `<h2 class="a-sub">${TX('Comptes introuvables', 'Accounts not found')}</h2><p>${TX('Vérifie le pseudo, le #tag et le serveur.', 'Check the name, the #tag and the server.')}</p><ul>${missing.map((x) => `<li>${esc(x)}</li>`).join('')}</ul>`; };
  // grille de /ladder (refonte-pages.css .rf-t) : joueur, rang Solo/Duo, saison, forme sur les dernieres parties, poste
  $('#mg').innerHTML = `<section class="nf" aria-labelledby="p-multi"><h2 id="p-multi">${EN ? `${plur(ids.length, 'joueur')} in the lobby` : `${plur(ids.length, 'joueur')} dans le salon`}</h2><p>${REG[reg] || reg} · ${TX('rang Solo/Duo, saison, dernières parties classées. Les joueurs masqués restent masqués.', 'Solo/Duo rank, season, recent ranked games. Hidden players stay hidden.')}</p>
    <ol class="rf-t"><li class="h"><span>${TX('Joueur', 'Player')}</span><span class="p2">${TX('Rang Solo/Duo', 'Solo/Duo rank')}</span><span class="n p2">${TX('Saison', 'Season')}</span><span>${TX('Récemment', 'Recent')}</span><span class="n">${TX('Poste', 'Role')}</span></li>
    ${ids.map((id, i) => `<li id="mc${i}"><span class="nm"><span><b>${esc(id.split('#')[0])}</b><small>#${esc(id.split('#')[1] || '')}</small></span></span><div class="a-skel-row"></div></li>`).join('')}</ol></section>`;
  const one = async (id, i) => {
    const li = $(`#mc${i}`);
    let h;
    try { h = await api(`/api/profile?region=${reg}&id=${encodeURIComponent(id)}&count=10&head=1`); } catch (e) { if (li) li.lastElementChild.outerHTML = `<span class="mu" style="grid-column:2/-1">${esc(e.message)}</span>`; if (e.status === 404 || /introuvable|not found/i.test(e.message)) notFound(id); return; }
    if (!li) return;
    const solo = (h.ranks || []).find((r) => r.queue === 'Solo/Duo');
    li.innerHTML = `<a class="nm" href="/p/${reg}/${idPath(id)}"><img src="${img('profileicon', h.icon)}" alt="" width="28" height="28"><span><b>${esc(h.name)}</b><small>#${esc(h.tag)}</small></span></a>
      <span class="p2">${solo ? `${esc(rankShort(solo.tier, solo.div))} · <b class="num">${nf(solo.lp)} LP</b>` : `<span class="mu">${TX('Non classé', 'Unranked')}</span>`}</span>
      <span class="n num p2">${solo ? `${nf((solo.w / Math.max(1, solo.w + solo.l)) * 100, 1)}${PC}<br><small class="mu">${plur(solo.w + solo.l, 'partie')}</small>` : ''}</span>
      <span data-f="form"><div class="a-skel-row"></div></span><span class="n" data-f="role"></span>`;
    let c; try { c = await api(`/api/pcard?region=${reg}&puuid=${encodeURIComponent(h.puuid)}`); } catch (e) { c = null; }
    const fb = li.querySelector('[data-f="form"]');
    if (!fb) return;
    if (!c || !c.n) { fb.innerHTML = `<span class="mu">${TX('Aucune partie classée récente', 'No recent ranked games')}</span>`; return; }
    fb.className = 'rf-wb';
    fb.innerHTML = `<b class="num" aria-label="${TX(`${c.w} victoires sur les ${c.n} dernières`, `${c.w} wins in the last ${c.n}`)}">${c.w}/${c.n}</b><span class="rf-bar" aria-hidden="true"><i style="width:${Math.round((c.w / c.n) * 100)}%"></i></span>`;
    li.querySelector('[data-f="role"]').textContent = c.role ? (ROLE_FR[c.role] || '') : '';
  };
  for (let i = 0; i < ids.length; i += 2) await Promise.all([one(ids[i], i), ids[i + 1] ? one(ids[i + 1], i + 1) : null]);
}


// ---------------------------------------------------------------- conditions d'utilisation et confidentialite
// Le texte vient du serveur (seo.rs), seule source : la meme page est lue par les moteurs de recherche.
async function legalPage(kind) {
  const ssr = view.querySelector('article.seo');
  const cls = ['conditions', 'confidentialite', 'a-propos', 'contact', 'mentions-legales'].includes(kind) ? 'seo legal' : 'seo';
  if (ssr && LP() === '/' + kind) { ssr.className = cls; return; }
  try {
    const html = await (await fetch(LH('/' + kind), { cache: 'no-store' })).text();
    const art = new DOMParser().parseFromString(html, 'text/html').querySelector('article.seo');
    if (art) view.innerHTML = `<article class="${cls}">${art.innerHTML}</article>`;
    const t = html.match(/<title>([^<]*)<\/title>/);
    if (t) document.title = new DOMParser().parseFromString(t[1], 'text/html').documentElement.textContent;
  } catch (e) { problem(TX('Page indisponible', 'Page unavailable'), TX('Réessaie dans un instant.', 'Try again in a moment.')); }
}
