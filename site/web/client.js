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
  const lv = document.querySelector('.side a[data-nav="live"]'); if (lv) lv.setAttribute('href', '#/live');
  const st = document.querySelector('.side a[data-nav="settings"]'); if (st && st.lastChild) st.lastChild.textContent = 'Mon compte';
  const nav = document.querySelector('.side nav');
  if (nav) nav.insertAdjacentHTML('afterend', '<div class="soon"><b>Appli Windows</b><span>Overlays en jeu et enregistrement des parties : prochainement disponible.</span></div>');
}
// page d'une fonction qui ne tourne que dans l'appli Windows
const APP_ONLY = {
  overlays: ['Overlays en jeu', 'Les overlays s\'afficheront par-dessus League pendant tes parties.'],
  recordings: ['Enregistrements', 'L\'enregistrement de tes parties se fera sur ton PC, les vidéos resteront chez toi.'],
  champselect: ['Sélection des champions', 'L\'aide à la sélection lira directement ton client League.'],
  collections: ['Collections', 'Tes skins et balises seront lus depuis ton client League.'],
  live: ['Ma partie (ce PC)', 'Ta partie sera lue directement depuis le client League. En attendant, cherche-la avec ton pseudo.'],
};
function appOnly(page) {
  const [h, p] = APP_ONLY[page] || ['Appli Windows', ''];
  document.title = h + ' | ATMapp';
  view.innerHTML = `<div class="problem app-only"><h2>${h}</h2><p>${p}</p><p><b>L'appli ATMapp pour Windows arrive prochainement.</b> En attendant, le site te donne les profils, la tierlist, les builds, les matchups et la partie en direct de n'importe quel joueur.</p>
    <p>${page === 'live' ? '<a class="btn" href="#/live">Chercher une partie</a> ' : ''}<a class="btn${page === 'live' ? ' ghost' : ''}" href="#/tierlist">Tierlist & Builds</a> <a class="btn ghost" href="#/search">Chercher un joueur</a></p></div>`;
}

try { window.__TAURI__.event.listen('game-start', () => { location.hash = '#/live/local'; }); } catch (e) { /* hors appli */ }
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
  if (!m) { el.innerHTML = '<a class="acct-empty" href="#/settings">Relier ton compte</a>'; return; }
  el.innerHTML = `<a class="acct" href="#/p/${m.region}/${idPath(m.name + '#' + m.tag)}"><span class="av">${avatar(m.icon, m.name)}<em>${REG[m.region] || ''}</em></span>
    <span><b>${esc(m.name)}</b><small>#${esc(m.tag)}</small>${m.rank ? `<i>${esc(m.rank)}</i>` : ''}</span></a>`;
  const sub = $('#nav-me');
  if (sub) { sub.hidden = false; sub.href = `#/p/${m.region}/${idPath(m.name + '#' + m.tag)}`; sub.innerHTML = `<span class="av">${avatar(m.icon, m.name)}</span>${esc(m.name)}<small>#${esc(m.tag)}</small>`; }
}

// ---------------------------------------------------------------- noms du jeu (objets, runes, sorts)
let DDN = null;
async function ddNames() { if (!DDN) { try { DDN = await api('/api/dd', true); } catch (e) { DDN = { items: {}, runes: {}, spells: {}, champs: {} }; } } return DDN; }
const spellImg = (k) => (DDN && DDN.spells[k] ? `<img src="${img('spell', DDN.spells[k])}" alt="">` : '<span class="ph"></span>');
const itemImg = (id, t) => (id ? `<img src="${img('item', id)}" alt="" title="${esc((DDN && DDN.items[id]) || '')}${t != null ? ' · ' + t : ''}">` : '<span class="ph"></span>');
const runeImg = (id, cls = '') => (id ? `<img class="${cls}" src="${img('rune', id)}" alt="" title="${esc((DDN && DDN.runes[id]) || '')}">` : '');
const SHARD_FR = { 5008: 'Force adaptative', 5005: 'Vitesse d\'attaque', 5007: 'Accélération', 5010: 'Vitesse de déplacement', 5001: 'PV évolutifs', 5011: 'PV', 5013: 'Ténacité', 5002: 'Armure', 5003: 'Résistance magique' };
const QUEUE_FR = { 420: 'Solo/Duo', 440: 'Flex', 400: 'Normale', 430: 'Normale', 480: 'Partie rapide', 490: 'Partie rapide', 450: 'ARAM', 1700: 'Arena', 1710: 'Arena', 1740: 'Arena', 1750: 'Arena Bravoure', 2400: 'ARAM Mayhem', 1900: 'URF', 900: 'ARURF', 700: 'Clash', 710: 'Événement' };
const mmss = (s) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, '0')}`;
const kfmt = (n) => (n >= 1000 ? `${nf(n / 1000, 1)}k` : nf(n));
const ring = (score, cls = '') => {
  const c = score >= 75 ? 'hi' : score >= 50 ? 'mid' : 'lo';
  return `<span class="ring ${c} ${cls}" style="--p:${score}"><b>${score}</b></span>`;
};
const placeTag = (p) => (p.mvp ? '<span class="plc mvp">MVP</span>' : p.ace ? '<span class="plc ace">ACE</span>' : `<span class="plc">${p.place}${p.place === 1 ? 'er' : 'e'}</span>`);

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
  const tag = m.v[k] === mx ? '<span class="kt hi">Ta meilleure</span>' : m.v[k] === mn ? '<span class="kt lo">Ta pire</span>' : '';
  const avg = m.v.reduce((p, q) => p + q, 0) / m.v.length;
  tip.innerHTML = `<b>${m.fmt ? m.fmt(m.v[k]) : nf(m.v[k], 1)}</b> ${esc(m.lab || '')} ${tag}
    ${g ? `<div class="kg">${champImg(g.champ)}<span>${esc(g.champ_name || g.champ)} · <span class="${g.win ? 'win-t' : 'loss-t'}">${g.win ? 'Victoire' : 'Défaite'}</span><br><small>${new Date(g.ts).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })} · ${g.k}/${g.d}/${g.a} · ${esc(QUEUE_FR[g.queue] || 'Partie')}</small></span></div>` : ''}
    <small class="muted">Moyenne : ${m.fmt ? m.fmt(avg) : nf(avg, 1)} · partie ${k + 1} sur ${m.v.length}</small>`;
  tip.hidden = false;
  const tw = tip.offsetWidth, th = tip.offsetHeight;
  tip.style.left = Math.min(window.innerWidth - tw - 8, Math.max(8, e.clientX - tw / 2)) + 'px';
  tip.style.top = Math.max(8, rc.top - th - 10) + 'px';
});
const STAT_TILES = [
  ['KDA', (g) => (g.k + g.a) / Math.max(1, g.d), 2],
  ['Score ATMapp', (g) => g.score, 1],
  ['KP', (g) => g.kp, 0, ' %'],
  ['CS/min', (g) => g.csm, 1],
  ['Dégâts/min', (g) => g.dmg / g.mins, 0],
  ['Or à 15 min', (g) => g.gd15, 0, '', true],
];
// « Performance par champion » sur TOUT l'historique : le serveur telecharge toutes les parties en arriere-plan
// (une seule fois, gardees sur ce PC) ; on rafraichit l'encart toutes les 8 s tant que ca charge.
let histTimer = 0;
async function dashHistory(m) {
  clearTimeout(histTimer);
  if (!$('#dchamps')) return;
  let h;
  try { h = await api(`/api/history?region=${m.region}&id=${encodeURIComponent(m.name + '#' + m.tag)}`); } catch (e) { const st = $('#dchamps .hist-st'); if (st) st.textContent = 'Historique complet indisponible : ' + e.message; return; }
  const el = $('#dchamps'); if (!el) return;
  if (h.games > 0) {
    const nm = (c) => esc((DDN.champs[c] || {}).n || c);
    const wr = (x) => Math.round(x.w / Math.max(1, x.g) * 100);
    const top = h.champs.slice(0, 3);
    const roles = h.roles || {};
    el.innerHTML = `<h2>Tes champions</h2><div class="pc">${top.map((c) => `<div>${champImg(c.champ)}<b>${nm(c.champ)}</b><small>${c.w} V – ${c.g - c.w} D · ${wr(c)} %</small><small class="muted">${nf(c.k / c.g, 1)} / ${nf(c.d / c.g, 1)} / ${nf(c.a / c.g, 1)}</small></div>`).join('')}</div>
      <div class="roles">${['TOP', 'JUNGLE', 'MIDDLE', 'BOTTOM', 'UTILITY'].map((r) => { const x = roles[r]; return `<div class="${x ? '' : 'off'}">${roleIcon(r)}<b>${x ? wr(x) + ' %' : '–'}</b><small>${x ? nf(x.g) + ' parties' : ''}</small></div>`; }).join('')}</div>
      <details class="allc"><summary>Tous tes champions (${h.champs.length})</summary><table class="list allc-t"><thead><tr><th>Champion</th><th>Parties</th><th>Victoires</th><th>KDA</th></tr></thead><tbody>
        ${h.champs.map((c) => `<tr><td>${champImg(c.champ)} <b>${nm(c.champ)}</b></td><td class="num">${nf(c.g)}</td><td class="num ${wr(c) >= 52 ? 'win-t' : wr(c) <= 47 ? 'loss-t' : ''}">${wr(c)} %</td><td class="num">${nf((c.k + c.a) / Math.max(1, c.d), 2)}</td></tr>`).join('')}</tbody></table></details>
      <p class="muted hist-st"></p>`;
  }
  const st = el.querySelector('.hist-st');
  if (st) st.innerHTML = h.running
    ? `<span class="hist-bar"><i style="width:${h.total ? Math.round(h.loaded / h.total * 100) : 3}%"></i></span>Chargement de tout ton historique : <b>${nf(h.loaded)}</b>${h.total ? ' / ' + nf(h.total) : ''} parties (la première fois seulement, environ 1 partie par seconde ; tu peux utiliser l'appli en attendant)`
    : `Sur tes <b>${nf(h.games)}</b> parties sur la Faille${h.since ? ' depuis le ' + new Date(h.since).toLocaleDateString('fr-FR') : ''} (Solo/Duo, Flex, normales, rapides, Clash ; sans ARAM ni Arena).${h.error ? ' (' + esc(h.error) + ')' : ''}`;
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
  const GOALS = [
    { k: 'early', t: 'Moins de morts avant 14 min', ok: (g) => g.early != null && g.early <= Math.max(1, Math.round(tg.early || 1)), tip: `Au plus ${Math.max(1, Math.round(tg.early || 1))} mort avant 14 min par partie. Repère le jungler adverse avant chaque échange.` },
    { k: 'vision', t: 'Plus de vision', ok: (g) => g.vpm >= (tg.vpm || (sup ? 1.8 : 0.8)), tip: `Au moins ${nf(tg.vpm || (sup ? 1.8 : 0.8), 1)} de score de vision par minute. Une balise de contrôle à chaque retour.` },
    { k: 'farm', t: 'Plus de sbires', ok: (g) => g.csm >= (tg.csm || 7), tip: `Au moins ${nf(tg.csm || 7, 1)} sbires par minute. Reprends la vague la plus proche entre deux actions.`, skip: sup },
    { k: 'kp', t: 'Plus de participation', ok: (g) => g.kp >= (tg.kp || 50), tip: `Au moins ${Math.round(tg.kp || 50)} % de participation aux kills. Arrive 20 s avant chaque dragon ou héraut.` },
    { k: 'deaths', t: 'Moins de morts', ok: (g) => g.d <= 5, tip: 'Au plus 5 morts par partie. En fin de partie, ne va pas seul sur un côté sans vision.' },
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
  const cells = week.length ? week.map((g) => `<i class="${goal.ok(g) ? 'ok' : 'ko'}" title="${esc(g.champ_name || g.champ)} · ${new Date(g.ts).toLocaleDateString('fr-FR', { weekday: 'long' })}"></i>`).join('') : '<i></i><i></i><i></i><i></i><i></i>';
  return `<section class="card2 goal"><h2>Objectif de la semaine : ${goal.t}</h2>
    <span class="score">${week.length ? `${okN} / ${week.length}` : '–'}</span>
    <div class="gauge" aria-label="Parties de la semaine : réussies en or">${cells}</div>
    <p class="tip">${goal.tip}${week.length ? '' : ' La jauge se remplit avec tes parties de la semaine.'}</p></section>`;
}
async function dashboard() {
  const m = meGet();
  if (!m) return welcome();
  document.title = 'Tableau de bord | ATMapp';
  view.innerHTML = `<div class="dash-wait"><div class="loading"><h2>${esc(m.name)}</h2><p>Chargement de tes ${DASH_N} dernières parties…${DASH_N > 20 ? ' (la première fois, compte environ 1 s par partie)' : ''}</p><div class="bar"><i></i></div></div></div>`;
  let d;
  try { d = await api(`/api/profile?region=${m.region}&id=${encodeURIComponent(m.name + '#' + m.tag)}&mode=sr&count=${DASH_N}`); } catch (e) { problem('Tableau de bord indisponible', e.message, false); return; }
  await ddNames();
  const solo = d.ranks.find((r) => r.queue === 'Solo/Duo');
  meSet(Object.assign({}, m, { icon: d.icon, rank: solo ? rankShort(solo.tier, solo.div) : '' }));
  const games = d.games.slice(); // plus recente en premier
  const chrono = games.slice().reverse();
  const tiles = STAT_TILES.map(([lab, fn, dec, unit = '', signed]) => {
    const vals = chrono.map((g) => { const v = fn(g); return v == null || isNaN(v) ? null : v; });
    const ok = vals.filter((x) => x != null);
    if (!ok.length) return `<div class="tile"><small>${lab}</small><b>–</b></div>`;
    const avgAll = ok.reduce((a, b) => a + b, 0) / ok.length;
    const last = ok.slice(-5), avgLast = last.reduce((a, b) => a + b, 0) / last.length;
    const delta = avgLast - avgAll;
    const good = delta >= 0;
    const fmt = (x) => (signed ? sg(x, dec) : nf(x, dec)) + unit;
    return `<div class="tile" title="Courbe : ${esc(lab)} de chacune de tes ${ok.length} dernières parties, de la plus ancienne (à gauche) à la plus récente (à droite). Pointillés : ta moyenne. Flèche : tes 5 dernières parties comparées à ta moyenne."><div><small>${lab}</small><b>${fmt(avgAll)}</b>
      <em class="${good ? 'up' : 'down'}">${good ? '▲' : '▼'} ${sg(delta, dec)}</em></div>${spark(vals, good, { games: chrono, lab, fmt })}</div>`;
  }).join('');
  const byChamp = {};
  games.forEach((g) => { const c = (byChamp[g.champ] = byChamp[g.champ] || { champ: g.champ, name: g.champ_name, g: 0, w: 0, k: 0, d: 0, a: 0 }); c.g++; c.w += g.win ? 1 : 0; c.k += g.k; c.d += g.d; c.a += g.a; });
  const topC = Object.values(byChamp).sort((a, b) => b.g - a.g).slice(0, 3);
  const byRole = {};
  games.filter((g) => g.pos).forEach((g) => { const r = (byRole[g.pos] = byRole[g.pos] || { g: 0, w: 0 }); r.g++; r.w += g.win ? 1 : 0; });
  view.innerHTML = `<div class="dash"><div class="dash-main">
    <section class="dash-hero card2"><div class="dh-id"><div class="avatar"><img src="${img('profileicon', d.icon)}" alt=""><span>${nf(d.level)}</span></div>
      <div><h1>${esc(d.name)}<small>#${esc(d.tag)}</small></h1><p class="muted">${REG[d.region] || d.region} · ${games.length} dernières parties sur la Faille (classées et normales) · tendance sur les 5 dernières</p></div>
      <button class="btn ghost" id="dfresh" type="button">Actualiser</button></div>
      <div class="tiles">${tiles}</div></section>
    ${weekGoal(d)}
    <section class="card2 dash-champs" id="dchamps"><h2>Tes champions</h2><div class="pc">${topC.map((c) => `<div>${champImg(c.champ)}<b>${esc(c.name)}</b><small>${c.w} V – ${c.g - c.w} D · ${Math.round(c.w / c.g * 100)} %</small><small class="muted">${nf(c.k / c.g, 1)} / ${nf(c.d / c.g, 1)} / ${nf(c.a / c.g, 1)}</small></div>`).join('')}</div>
      <div class="roles">${['TOP', 'JUNGLE', 'MIDDLE', 'BOTTOM', 'UTILITY'].map((r) => { const x = byRole[r]; return `<div class="${x ? '' : 'off'}">${roleIcon(r)}<b>${x ? Math.round(x.w / x.g * 100) + ' %' : '–'}</b><small>${x ? x.g + ' parties' : ''}</small></div>`; }).join('')}</div>
      <p class="muted hist-st">Chargement de tout ton historique…</p></section>
    <section class="card2 dash-links">${publicSite ? `<a href="#/live/${m.region}/${idPath(m.name + '#' + m.tag)}"><b>Ma partie en direct</b><small>si tu es en jeu en ce moment</small></a>` : '<a href="#/live/local"><b>Ma partie en direct</b><small>lue depuis le client League de ce PC</small></a>'}<a href="#/tierlist"><b>Tierlist & Builds</b><small>patch ${esc(status.version || '')}</small></a>${publicSite ? '<a href="#/matchups"><b>Matchups</b><small>conseils et build contre un champion</small></a>' : '<a href="#/overlays"><b>Overlays</b><small>ce qui s\'affiche en jeu</small></a>'}</section></div>
    <aside class="dash-side">
      <div class="card2 rankc">${solo ? `${rankImg(solo.tier)}<div><small>Solo/Duo</small><b>${esc(rankShort(solo.tier, solo.div))}</b><span>${nf(solo.lp)} LP · ${nf(solo.w)} V ${nf(solo.l)} D (${Math.round(solo.w / Math.max(1, solo.w + solo.l) * 100)} %)</span></div>` : '<div><small>Solo/Duo</small><b>Non classé</b></div>'}</div>
      <div class="card2 glist">${games.map((g, i) => `<a class="gl ${g.win ? 'w' : 'l'}" href="#/game/${d.region}/${g.id}/${d.puuid}" style="--i:${i}">
        ${champImg(g.champ)}<div class="gl-m"><b>${esc(QUEUE_FR[g.queue] || 'Partie')}</b><small>${mmss(g.mins * 60)} · ${ago(g.ts)}</small></div>
        <div class="gl-k"><b>${g.k} / <r>${g.d}</r> / ${g.a}</b><small>KDA ${nf((g.k + g.a) / Math.max(1, g.d), 1)}</small></div>
        <div class="gl-s">${g.mvp ? '<span class="plc mvp">MVP</span>' : g.ace ? '<span class="plc ace">ACE</span>' : ''}${ring(g.score)}</div></a>`).join('')}
        ${DASH_N < 100 ? `<button class="btn ghost gl-more" id="dmore" type="button">Charger 20 parties de plus</button>` : '<small class="muted gl-end">100 dernières parties affichées (le maximum)</small>'}</div>
    </aside>
  </div>`;
  banner($('.dash-hero'), topC[0] && topC[0].champ);
  dashHistory(m);
  const more = $('#dmore');
  if (more) more.addEventListener('click', () => { DASH_N = Math.min(100, DASH_N + 20); dashboard(); });
  $('#dfresh').addEventListener('click', async (e) => { e.target.disabled = true; e.target.textContent = 'Recherche…'; try { await api(`/api/profile?region=${m.region}&id=${encodeURIComponent(m.name + '#' + m.tag)}&mode=sr&fresh=1&count=${DASH_N}`); } catch (err) { /* ignore */ } dashboard(); });
  // detail des 3 dernieres parties prepare en arriere-plan : le clic s'ouvre tout de suite
  games.slice(0, 3).forEach((g) => prefetchGame(d.region, g.id));
}
function welcome() {
  document.title = 'ATMapp : stats, builds et overlay League of Legends';
  view.innerHTML = `<section class="hero"><h1 class="logo-h"><img src="/logo-full.png" alt="ATMapp"></h1>
    <p class="hero-sub">${inApp ? 'Lance le client League pour relier ton compte, ou écris ton Riot ID.' : 'Écris ton Riot ID pour ouvrir ton tableau de bord.'}</p>
    <form class="big-search" id="meForm" autocomplete="off"><select name="region" aria-label="Serveur">${regionOptions()}</select>
      <input name="id" placeholder="Ton Riot ID : Pseudo#TAG" aria-label="Ton Riot ID"><button type="submit">C'est moi</button></form></section>`;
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
  if (gd != null && opp) {
    if (gd >= 500) out.push(`Lane gagnée contre ${opp} : <b>+${nf(gd)} or</b> à 15 min${me.lane.csd15 > 8 ? `, et ${me.lane.csd15} sbires d'avance` : ''}.`);
    else if (gd <= -500) out.push(`Lane perdue contre ${opp} : <b>${nf(gd)} or</b> à 15 min${me.lane.csd15 < -8 ? `, et ${-me.lane.csd15} sbires de retard` : ''}.`);
    else out.push(`Lane équilibrée contre ${opp} (${gd > 0 ? '+' : ''}${nf(gd)} or à 15 min).`);
  }
  // 2) ce qui a le plus pese
  const deaths = me.d, kp = me.kp || 0, dsh = me.dshare || 0;
  if (deaths >= 8) out.push(`<b>${deaths} morts</b> dans la partie, c'est ce qui a le plus pesé.`);
  else if (!sup && dsh >= 28) out.push(`<b>${dsh} % des dégâts</b> de ton équipe${deaths <= 3 ? `, pour ${deaths} mort${deaths > 1 ? 's' : ''}` : ''}.`);
  else if (kp < 40 && !me.win) out.push(`<b>${kp} % de participation</b> aux kills : tu as raté la plupart des combats.`);
  else if (kp >= 65) out.push(`<b>${kp} % de participation</b> aux kills de ton équipe.`);
  else out.push(`${me.k} / ${deaths} / ${me.a}${deaths <= 4 ? ', peu de morts.' : '.'}`);
  // 3) un conseil concret pour la prochaine
  let tip;
  if (!sup && !jg && cspm < 6) tip = `Farm : <b>${nf(cspm, 1)} sbires/min</b>. Après chaque combat, repasse par la vague la plus proche.`;
  else if (vpm < (sup ? 1.6 : 0.6)) tip = `Vision : <b>${nf(vpm, 2)}/min</b> et ${me.ctrl} balise${me.ctrl > 1 ? 's' : ''} de contrôle. Achètes-en une à chaque retour.`;
  else if (deaths >= 6) tip = `Avant d'avancer sans vision, compte les ennemis visibles. S'il en manque deux, reste derrière ta vague.`;
  else if (gd != null && gd >= 500 && !me.win) tip = `Avec cette avance, une tour, un dragon ou le héraut valaient plus que des kills.`;
  else tip = me.win ? '' : 'L\'onglet « Par joueur » détaille ta phase de lane, tes achats et ta vision.';
  if (tip) out.push(tip);
  return `<section class="coach"><h2>Résumé</h2>${out.map((x) => `<p>${x}</p>`).join('')}</section>`;
}
async function gamePage(reg, id, puuid, tab) {
  document.title = 'Partie | ATMapp';
  if (!gameCache[id]) view.innerHTML = `<div class="loading"><h2>Partie</h2><p>Chargement du détail (tableau des scores, achats, compétences)…</p><div class="bar"><i></i></div></div>`;
  let g;
  try { [g] = await Promise.all([prefetchGame(reg, id), ddNames()]); } catch (e) { problem('Partie indisponible', e.message, false); return; }
  const me = g.players.find((p) => p.puuid === puuid) || g.players[0];
  const myTeam = g.teams.find((t) => t.id === me.team) || {};
  const base = `#/game/${reg}/${id}/${puuid}`;
  const TABS = [['scores', 'Tableau des scores'], ['loadout', 'Par joueur'], ['details', 'Détails'], ['runes', 'Runes']];
  tab = TABS.some((t) => t[0] === tab) ? tab : 'scores';
  view.innerHTML = `<div class="gd">
    <section class="gd-head card2 ${me.win ? 'w' : 'l'}">
      <div class="gd-id">${champImg(me.champ)}<span class="lv">${me.lvl}</span><div class="sp2">${spellImg(me.spells[0])}${spellImg(me.spells[1])}</div><div class="sp2">${runeImg(me.runes.perks[0])}${runeImg(me.runes.sub, 'sub')}</div>
        <div><b>${esc(me.name)}<small>#${esc(me.tag || '')}</small></b><small class="muted">${esc(me.champ)} · ${esc(QUEUE_FR[g.queue] || 'Partie')} · ${mmss(g.dur)} · ${ago(g.ts)}</small></div></div>
      <div class="gd-res">${ring(me.score, 'big')}<b class="${me.win ? 'win-t' : 'loss-t'}">${me.win ? 'Victoire' : 'Défaite'}</b></div>
      <div class="gd-sum">
        <div><b>${me.k} / ${me.d} / ${me.a}</b><small>${nf((me.k + me.a) / Math.max(1, me.d), 2)} KDA</small></div>
        <div><b>${me.kp} %</b><small>Participation</small></div>
        <div><b>${nf(me.cs / g.mins, 1)}</b><small>CS/min · ${me.cs} au total</small></div>
        <div><b>${kfmt(me.dmg)}</b><small>Dégâts · ${me.dshare} % de l'équipe</small></div>
        <div><b>${me.vision}</b><small>Score de vision</small></div></div>
    </section>
    ${coachNote(g, me)}
    <nav class="tabs gd-tabs">${TABS.map(([k, l]) => `<a href="${base}/${k}" class="${k === tab ? 'on' : ''}">${l}</a>`).join('')}</nav>
    <section id="gtab"></section></div>`;
  const t = $('#gtab');
  if (tab === 'scores') gScores(t, g, me, reg);
  else if (tab === 'loadout') gLoadout(t, g, me);
  else if (tab === 'details') gDetails(t, g, me);
  else gRunes(t, g, me);
  void myTeam;
}
const OBJ_ICONS = [['tower', 'Tours'], ['dragon', 'Dragons'], ['baron', 'Barons'], ['herald', 'Hérauts'], ['grubs', 'Larves'], ['inhib', 'Inhibiteurs']];
function gScores(t, g, me, reg) {
  const maxDm = Math.max(1, ...g.players.map((p) => p.dmg));
  const team = (tm) => {
    const ps = g.players.filter((p) => p.team === tm.id);
    return `<div class="sb2"><div class="sb2-h ${tm.win ? 'w' : 'l'}"><b>${tm.win ? 'Victoire' : 'Défaite'}</b><small>${tm.id === 100 ? 'côté bleu' : 'côté rouge'}</small>
        <span class="objs">${OBJ_ICONS.map(([k, l]) => `<span title="${l}"><i class="oi ${k}"></i>${tm[k] || 0}</span>`).join('')}</span>
        <span class="bans">${(tm.bans || []).map((k) => { const c = Object.entries(DDN.champs).find(([, v]) => v.k === k); return c ? champImg(c[0], 'ban') : ''; }).join('')}</span>
        <span class="tk"><b>${tm.kills} / ${tm.deaths} / ${tm.assists}</b><small>${kfmt(tm.gold)} or</small></span></div>
      ${ps.map((p) => `<div class="sb2-r${p.puuid === me.puuid ? ' me' : ''}">${placeTag(p)}
        <span class="c">${champImg(p.champ)}<i>${p.lvl}</i></span>
        <span class="sr">${spellImg(p.spells[0])}${runeImg(p.runes.perks[0])}${spellImg(p.spells[1])}${runeImg(p.runes.sub, 'sub')}</span>
        <a class="n" href="#/p/${reg}/${idPath(p.name + '#' + (p.tag || ''))}"><b>${esc(p.name)}${p.puuid === me.puuid ? '<em>toi</em>' : ''}</b><small class="rk" data-pu="${esc(p.puuid)}">${esc(ROLE_FR[p.pos] || '')}</small></a>
        <span class="its">${p.items.slice(0, 6).map((x) => itemImg(x)).join('')}${itemImg(p.items[6])}</span>
        <span class="k"><b>${p.k} / <r>${p.d}</r> / ${p.a}</b><small>${nf((p.k + p.a) / Math.max(1, p.d), 2)} KDA · ${p.kp} % KP</small></span>
        <span class="cs"><b>${nf(p.cs / g.mins, 1)}</b><small>${p.cs} CS</small></span>
        <span class="dm"><small>${kfmt(p.dmg)} dégâts · ${nf(p.dmg / g.mins)}/min</small><i style="width:${Math.round(p.dmg / maxDm * 100)}%" class="${tm.id === 100 ? 'b' : 'r'}"></i></span>
        ${ring(p.score)}</div>`).join('')}</div>`;
  };
  if (g.players.length > 10) {
    // Arena : duos classes de la 1re a la 8e place
    const subs = [...new Set(g.players.map((p) => p.sub))].sort((a, b) => (g.players.find((p) => p.sub === a).placement || 9) - (g.players.find((p) => p.sub === b).placement || 9));
    t.innerHTML = subs.map((sb) => { const ps = g.players.filter((p) => p.sub === sb); const pl = ps[0].placement;
      return `<div class="sb2"><div class="sb2-h ${pl <= 4 ? 'w' : 'l'}"><b>${pl}${pl === 1 ? 're' : 'e'} place</b><span class="tk"><b>${ps.reduce((n, p) => n + p.k, 0)} / ${ps.reduce((n, p) => n + p.d, 0)} / ${ps.reduce((n, p) => n + p.a, 0)}</b></span></div>
        ${ps.map((p) => `<div class="sb2-r${p.puuid === me.puuid ? ' me' : ''}">${placeTag(p)}<span class="c">${champImg(p.champ)}<i>${p.lvl}</i></span><span class="sr">${spellImg(p.spells[0])}${spellImg(p.spells[1])}</span>
          <a class="n" href="#/p/${reg}/${idPath(p.name + '#' + (p.tag || ''))}"><b>${esc(p.name)}${p.puuid === me.puuid ? '<em>toi</em>' : ''}</b><small class="rk" data-pu="${esc(p.puuid)}"></small></a>
          <span class="its">${p.items.slice(0, 6).map((x) => itemImg(x)).join('')}</span><span class="k"><b>${p.k} / <r>${p.d}</r> / ${p.a}</b></span><span class="cs"><b>${kfmt(p.gold)}</b><small>or</small></span>
          <span class="dm"><small>${kfmt(p.dmg)} dégâts</small><i style="width:${Math.round(p.dmg / maxDm * 100)}%" class="b"></i></span>${ring(p.score)}</div>`).join('')}</div>`; }).join('');
  } else {
    const teams = g.teams.length ? g.teams.slice().sort((a) => (a.id === me.team ? 1 : -1)) : [{ id: 100 }, { id: 200 }];
    t.innerHTML = teams.map(team).join('');
  }
  // rangs des 10 joueurs (une requete chacun, en arriere-plan)
  const pus = g.players.map((p) => p.puuid).filter((p) => p && !(p in rankCache));
  const fill = () => t.querySelectorAll('.rk[data-pu]').forEach((el) => { const r = rankCache[el.dataset.pu]; if (r && r.tier) el.innerHTML = `${rankImg(r.tier)} ${esc(rankShort(r.tier, r.div))}`; });
  fill();
  if (pus.length) api(`/api/ranks?region=${reg}&puuids=${pus.join(',')}`).then((r) => { Object.assign(rankCache, r); fill(); }).catch(() => {});
}
function lanePhase(p) {
  const l = p.lane;
  if (!l) return '<p class="muted">Pas de vis-à-vis dans cette partie.</p>';
  const v = (x, unit = '') => (x == null ? '<b class="muted">–</b>' : `<b class="${x > 0 ? 'win-t' : x < 0 ? 'loss-t' : ''}">${sg(x)}${unit}</b>`);
  return `<div class="lane"><div>${v(l.csd15)}<small>Écart de CS à 15 min</small></div><div>${v(l.gd15)}<small>Écart d'or à 15 min</small></div><div>${v(l.xpd15)}<small>Écart d'XP à 15 min</small></div>
    <div><b class="${l.lvl2First ? 'win-t' : 'loss-t'}">${l.lvl2First == null ? '–' : l.lvl2First ? 'Oui' : 'Non'}</b><small>Premier niveau 2${p.lvl2 ? ` (${mmss(p.lvl2)})` : ''}</small></div>
    <div class="vs">contre ${champImg(l.opp)}</div></div>`;
}
function gLoadout(t, g, me0) {
  let sel = me0.puuid;
  const draw = () => {
    const p = g.players.find((x) => x.puuid === sel) || me0;
    const maxC = Math.max(1, ...p.casts);
    // achats regroupes par minute
    const groups = [];
    (p.build || []).forEach(([it, s]) => { const m = Math.floor(s / 60); const last = groups[groups.length - 1]; if (last && last.m === m) last.items.push(it); else groups.push({ m, items: [it] }); });
    const skills = p.skills || [];
    const grid = [1, 2, 3, 4].map((sl) => `<div class="skr"><kbd>${'QWER'[sl - 1]}</kbd>${Array.from({ length: 18 }, (_, i) => `<span class="${skills[i] === sl ? 'on s' + sl : ''}">${skills[i] === sl ? i + 1 : ''}</span>`).join('')}</div>`).join('');
    const pings = Object.entries(p.pings || {}).filter(([, n]) => n > 0);
    t.innerHTML = `<div class="who">${g.players.map((x) => `<button type="button" data-pu="${esc(x.puuid)}" class="${x.puuid === sel ? 'on' : ''} ${x.team === 100 ? 'b' : 'r'}" title="${esc(x.name)}">${champImg(x.champ)}</button>`).join('')}</div>
      <div class="lo">
        <div class="card2"><h3>Phase de lane</h3>${lanePhase(p)}
          <h3>Vision</h3><div class="lane"><div><b>${p.wards}</b><small>Balises posées</small></div><div><b>${p.wardsKilled}</b><small>Balises détruites</small></div><div><b>${p.ctrl}</b><small>Balises de contrôle</small></div><div><b>${nf(p.vision / g.mins, 2)}</b><small>Vision/min</small></div></div>
          <h3>Stats globales</h3><div class="lane"><div><b>${nf(p.cs / g.mins, 1)}</b><small>CS/min</small></div><div><b>${nf(p.dmg / g.mins)}</b><small>Dégâts/min</small></div><div><b>${nf(p.gold / g.mins)}</b><small>Or/min</small></div><div><b>${p.solo}</b><small>Solo kills</small></div></div></div>
        <div class="card2"><h3>Sorts lancés</h3><div class="casts">${p.casts.map((n, i) => `<div><kbd>${'QWER'[i]}</kbd><i style="width:${Math.round(n / maxC * 100)}%"></i><b>${n}</b></div>`).join('')}</div>
          <div class="scasts">${p.spells.map((s, i) => `<span>${spellImg(s)}<b>${p.scasts[i]}</b></span>`).join('')}</div>
          <h3>Pings</h3><div class="pings">${pings.length ? pings.map(([k, n]) => `<span><b>${n}</b> ${esc(k)}</span>`).join('') : '<span class="muted">Aucun ping</span>'}</div></div>
        <div class="card2 wide"><h3>Ordre d'achat</h3><div class="bo">${groups.length ? groups.map((gr) => `<div class="bo-g"><div>${gr.items.map((it) => itemImg(it)).join('')}</div><small>${gr.m === 0 ? 'Départ' : gr.m + ' min'}</small></div>`).join('<i class="arr">›</i>') : '<p class="muted">Pas de timeline pour cette partie.</p>'}</div></div>
        <div class="card2 wide"><h3>Ordre des compétences</h3><div class="skg">${skills.length ? grid : '<p class="muted">Pas de timeline pour cette partie.</p>'}</div></div>
      </div>`;
    t.querySelectorAll('.who button').forEach((b) => b.addEventListener('click', () => { sel = b.dataset.pu; draw(); }));
  };
  draw();
}
const DETAIL_ROWS = [
  ['Combat', [['Kills', 'k', 'max'], ['Morts', 'd', 'min'], ['Assistances', 'a', 'max'], ['Solo kills', 'solo', 'max'], ['Participation (%)', 'kp', 'max']]],
  ['Dégâts', [['Aux champions', 'dmg', 'max', kfmt], ['Aux objectifs', 'dmgObj', 'max', kfmt], ['Subis', 'taken', 'max', kfmt], ['Soins', 'heal', 'max', kfmt], ['Part des dégâts (%)', 'dshare', 'max'], ['Contrôle (s)', 'cc', 'max']]],
  ['Vision', [['Score de vision', 'vision', 'max'], ['Balises posées', 'wards', 'max'], ['Balises détruites', 'wardsKilled', 'max'], ['Balises de contrôle', 'ctrl', 'max']]],
  ['Revenus', [['Or gagné', 'gold', 'max', kfmt], ['Sbires', 'minions', 'max'], ['Monstres', 'jungle', 'max'], ['Total CS', 'cs', 'max'], ['Plaques de tour', 'plates', 'max'], ['Part de l\'or (%)', 'gshare', 'max']]],
  ['Phase de lane', [['Or à 15 min (écart)', (p) => (p.lane ? p.lane.gd15 : null), 'max'], ['XP à 15 min (écart)', (p) => (p.lane ? p.lane.xpd15 : null), 'max'], ['CS à 15 min (écart)', (p) => (p.lane ? p.lane.csd15 : null), 'max'], ['CS à 10 min', 'cs10', 'max']]],
  ['Par minute', [['CS/min', (p, g) => p.cs / g.mins, 'max', (x) => nf(x, 1)], ['Or/min', (p, g) => p.gold / g.mins, 'max', (x) => nf(x)], ['Dégâts/min', (p, g) => p.dmg / g.mins, 'max', (x) => nf(x)], ['Vision/min', (p, g) => p.vision / g.mins, 'max', (x) => nf(x, 2)]]],
  ['Note', [['Score ATMapp /100', 'score', 'max'], ['Place', 'place', 'min']]],
];
function gDetails(t, g, me) {
  const ps = g.teams.length ? [...g.players.filter((p) => p.team === 100), ...g.players.filter((p) => p.team === 200)] : g.players;
  const rows = DETAIL_ROWS.map(([sec, list]) => list.map(([lab, k, best, fmt], i) => {
    const vals = ps.map((p) => (typeof k === 'function' ? k(p, g) : p[k]));
    const ok = vals.filter((v) => v != null);
    const b = ok.length ? (best === 'max' ? Math.max(...ok) : Math.min(...ok)) : null;
    return `<tr>${i === 0 ? `<th rowspan="${list.length}" class="sec">${sec}</th>` : ''}<td class="lab">${lab}</td>${vals.map((v, j) => `<td class="${v === b ? 'best' : ''}${ps[j].puuid === me.puuid ? ' me' : ''}">${v == null ? '–' : fmt ? fmt(v) : typeof v === 'number' && k && String(k).match(/d15/) ? sg(v) : nf(v, v % 1 ? 1 : 0)}</td>`).join('')}</tr>`;
  }).join('')).join('');
  t.innerHTML = `<div class="card2 dt-wrap"><input class="dt-q" placeholder="Chercher une stat" aria-label="Chercher une stat"><table class="dt"><thead><tr><th></th><th>Stat</th>${ps.map((p) => `<th class="${p.puuid === me.puuid ? 'me' : ''} ${p.team === 100 ? 'b' : 'r'}">${champImg(p.champ)}<small>${esc(p.name)}</small></th>`).join('')}</tr></thead><tbody>${rows}</tbody></table>
    <p class="muted">La meilleure valeur de chaque ligne est surlignée.</p></div>`;
  t.querySelector('.dt-q').addEventListener('input', (e) => { const q = e.target.value.toLowerCase(); t.querySelectorAll('.dt tbody tr').forEach((tr) => { const l = tr.querySelector('.lab'); tr.style.display = !q || (l && l.textContent.toLowerCase().includes(q)) ? '' : 'none'; }); });
}
function gRunes(t, g, me) {
  t.innerHTML = `<div class="rgrid">${g.players.map((p) => `<div class="card2 rp2${p.puuid === me.puuid ? ' me' : ''} ${p.team === 100 ? 'b' : 'r'}">
    <div class="rp2-h">${champImg(p.champ)}<b>${esc(p.name)}</b></div>
    <div class="rp2-r">${runeImg(p.runes.perks[0], 'ks')}<div>${p.runes.perks.slice(1, 4).map((x) => runeImg(x)).join('')}</div></div>
    <div class="rp2-r">${runeImg(p.runes.sub, 'st')}<div>${p.runes.perks.slice(4, 6).map((x) => runeImg(x)).join('')}</div></div>
    <div class="rp2-s">${(p.runes.shards || []).map((x) => `<span>${esc(SHARD_FR[x] || x)}</span>`).join('')}</div>
    <small class="muted">${esc((DDN.runes[p.runes.perks[0]]) || '')}</small></div>`).join('')}</div>`;
}

// ---------------------------------------------------------------- classements
async function ladderPage(reg, queue) {
  reg = REG[reg] ? reg : region;
  queue = queue === 'flex' ? 'flex' : 'solo';
  document.title = 'Classement LoL : meilleurs joueurs | ATMapp';
  view.innerHTML = `<div class="page-h"><h1>Classements</h1><div class="seg">${['solo', 'flex'].map((q) => `<a href="#/ladder/${reg}/${q}" class="${q === queue ? 'on' : ''}">${q === 'solo' ? 'Solo/Duo' : 'Flex'}</a>`).join('')}</div>
    <select id="lreg" aria-label="Serveur">${Object.keys(REG).map((r) => `<option value="${r}"${r === reg ? ' selected' : ''}>${REG[r]}</option>`).join('')}</select></div><div id="lad"><div class="loading"><p>Chargement du classement ${REG[reg]}…</p><div class="bar"><i></i></div></div></div>`;
  $('#lreg').addEventListener('change', (e) => go(`#/ladder/${e.target.value}/${queue}`));
  let d;
  try { d = await api(`/api/ladder?region=${reg}&queue=${queue}`); } catch (e) { $('#lad').innerHTML = `<div class="problem"><p>${esc(e.message)}</p></div>`; return; }
  const name = (r) => (r.name ? `<a href="#/p/${reg}/${idPath(r.name + '#' + r.tag)}"><b>${esc(r.name)}</b><small>#${esc(r.tag)}</small></a>` : '<span class="muted">pseudo inconnu</span>');
  const wr = (r) => Math.round(r.w / Math.max(1, r.w + r.l) * 100);
  const pod = d.rows.slice(0, 3);
  $('#lad').innerHTML = `<div class="podium">${pod.map((r, i) => `<div class="card2 pd p${i + 1}"><span class="pn">${i + 1}</span>${rankImg(r.tier)}<div>${name(r)}</div><b class="lp">${nf(r.lp)} LP</b><small>${nf(r.w)} V – ${nf(r.l)} D · ${wr(r)} %</small></div>`).join('')}</div>
    <table class="list lad"><thead><tr><th>#</th><th>Joueur</th><th>Rang</th><th>LP</th><th>Victoires</th></tr></thead><tbody>
    ${d.rows.slice(3).map((r, i) => `<tr><td>${i + 4}</td><td>${name(r)}</td><td>${rankImg(r.tier)} ${TIER[r.tier]}</td><td class="num"><b>${nf(r.lp)}</b></td><td><div class="wrb"><i style="width:${wr(r)}%"></i></div><small>${nf(r.w)} V – ${nf(r.l)} D · ${wr(r)} %</small></td></tr>`).join('')}</tbody></table>
    <p class="muted">Les pseudos viennent de l'annuaire d'ATMapp ; ceux des 25 premiers sont cherchés chez Riot (la clé limite le nombre de requêtes).</p>`;
}

// ---------------------------------------------------------------- regarder (parties en cours du haut du classement)
// Bibliotheque de videos de Challengers : toutes les videos des chaines de donnees/chaines-youtube.txt
async function vidHub(q) {
  const el = $('#vhub'); if (!el) return;
  let r; try { r = await api(`/api/videos?limit=12${q ? '&champ=' + encodeURIComponent(q) : ''}`); } catch (e) { return; }
  if (!$('#vhub')) return;
  const champs = Object.entries(DDN ? DDN.champs : {}).sort((a, b) => a[1].n.localeCompare(b[1].n));
  el.innerHTML = `<div class="vh-h"><h2>Vidéos de Challengers</h2><small class="muted">${nf(r.total)} vidéos${r.running ? ' · mise à jour en cours…' : ''}${r.msg && !r.total ? ' · ' + esc(r.msg) : ''}</small>
      <select id="vq" aria-label="Champion"><option value="">Les plus récentes</option>${champs.map(([id, c]) => `<option value="${esc(id)}"${id === q ? ' selected' : ''}>${esc(c.n)}</option>`).join('')}</select>
      ${inApp ? '<button class="btn ghost" id="vre" type="button">Mettre à jour</button>' : ''}</div>
    ${r.videos.length ? `<div class="vgrid">${r.videos.map(videoCard).join('')}</div>` : `<p class="muted">${r.total ? 'Aucune vidéo pour ce champion.' : 'Pas encore de vidéos : installe yt-dlp avec installer-ytdlp.bat, puis clique sur « Mettre à jour ». Les chaînes se choisissent dans donnees\\chaines-youtube.txt.'}</p>`}`;
  bindVideos(el);
  $('#vq').addEventListener('change', (e) => vidHub(e.target.value));
  const re = $('#vre'); if (re) re.addEventListener('click', async () => { re.disabled = true; re.textContent = 'Mise à jour…'; await api('/api/videos/refresh'); setTimeout(() => vidHub(q), 8000); });
}
async function watchPage(reg) {
  reg = REG[reg] ? reg : region;
  document.title = 'Regarder | ATMapp';
  view.innerHTML = `<div class="page-h"><h1>Regarder</h1><p class="muted">Les parties en cours des 20 meilleurs joueurs du serveur.</p>
    <select id="wreg" aria-label="Serveur">${Object.keys(REG).map((r) => `<option value="${r}"${r === reg ? ' selected' : ''}>${REG[r]}</option>`).join('')}</select>
    <button class="btn ghost" id="wre" type="button">Actualiser</button></div><div id="wl"><div class="loading"><p>Recherche des parties en cours…</p><div class="bar"><i></i></div></div></div>`;
  $('#wreg').addEventListener('change', (e) => go(`#/watch/${e.target.value}`));
  $('#wre').addEventListener('click', () => watchPage(reg));
  view.insertAdjacentHTML('beforeend', '<section class="card2 vids" id="vhub"></section>');
  vidHub('');
  await ddNames();
  let d;
  try { d = await api(`/api/watch?region=${reg}`); } catch (e) { $('#wl').innerHTML = `<div class="problem"><p>${esc(e.message)}</p></div>`; return; }
  if (!d.games.length) { $('#wl').innerHTML = `<div class="problem"><h2>Aucune partie en cours</h2><p>Aucun des ${d.checked} premiers joueurs ${REG[reg]} n'est en partie en ce moment.</p></div>`; return; }
  const side = (g, t) => g.participants.filter((p) => p.team === t).map((p) => `<div class="wp2${p.top ? ' star' : ''}" title="${esc(p.name)}">${champImg(p.champ)}<small>${esc(p.name || '?')}</small>${p.top ? `<i>${nf(p.top.lp)} LP</i>` : ''}</div>`).join('');
  $('#wl').innerHTML = d.games.map((g) => {
    const star = g.participants.find((p) => p.top) || g.participants[0];
    const mins = Math.max(0, Math.round(g.start ? (Date.now() - g.start) / 60000 : (g.length || 0) / 60));
    return `<div class="card2 wg"><div class="wg-i"><b>${mins} min</b><small>${esc(QUEUE_FR[g.queue] || g.mode || '')}</small>${g.avgLp ? `<span>${rankImg('CHALLENGER')} ${nf(g.avgLp)} LP</span>` : ''}<small>${g.known} joueur${g.known > 1 ? 's' : ''} du top</small></div>
      <div class="wg-t">${side(g, 100)}</div><b class="vs">VS</b><div class="wg-t">${side(g, 200)}</div>
      <div class="wg-a">${inApp ? `<button class="btn" type="button" data-pu="${esc(star.puuid)}" data-n="${esc(star.name + '#' + star.tag)}">Regarder</button>` : '<small class="muted">« Regarder » marche dans ATMapp</small>'}
        <a class="btn ghost" href="#/live/${reg}/${idPath(star.name + '#' + star.tag)}">Détails</a></div></div>`;
  }).join('');
  view.querySelectorAll('[data-pu]').forEach((b) => b.addEventListener('click', async () => {
    b.disabled = true; b.textContent = 'Lancement…';
    const ok = await appCall('spectate', { puuid: b.dataset.pu, name: b.dataset.n });
    b.textContent = ok ? 'Lancé dans League' : 'Client League fermé ?'; b.disabled = false;
  }));
}

// ---------------------------------------------------------------- equipes et joueurs pros
const PRO_REG = { EUW: 'euw1', EUNE: 'eun1', NA: 'na1', KR: 'kr', BR: 'br1', LAN: 'la1', LAS: 'la2', OCE: 'oc1', TR: 'tr1', JP: 'jp1', VN: 'vn2', TW: 'tw2' };
const ROLE_OF = { Top: 'TOP', Jungle: 'JUNGLE', Mid: 'MIDDLE', Bot: 'BOTTOM', Support: 'UTILITY' };
let prosCache = null;
async function prosPage(league) {
  document.title = 'Pros | ATMapp';
  view.innerHTML = `<div class="page-h"><h1>Équipes pros</h1><p class="muted">Effectifs de l'année et comptes classés des joueurs (source : Leaguepedia).</p></div><div id="pros"><div class="loading"><p>Chargement des équipes (la première fois : quelques secondes)…</p><div class="bar"><i></i></div></div></div>`;
  let d;
  try { d = prosCache || (prosCache = await api('/api/pros')); } catch (e) { $('#pros').innerHTML = `<div class="problem"><p>${esc(e.message)}</p></div>`; return; }
  const lgs = (d.leagues || []).filter((l) => l.teams && l.teams.length);
  if (!lgs.length) { $('#pros').innerHTML = '<div class="problem"><h2>Liste indisponible</h2><p>Leaguepedia n\'a pas répondu. Réessaie dans un moment.</p></div>'; return; }
  const cur = lgs.find((l) => l.key === league) || lgs[0];
  const acc = (a) => { const reg = PRO_REG[a.region]; const label = `${esc(a.name)}${a.tag ? '<small>#' + esc(a.tag) + '</small>' : ''}`; return reg && a.tag ? `<a class="pacc" href="#/p/${reg}/${idPath(a.name + '#' + a.tag)}"><em>${esc(a.region)}</em>${label}</a>` : `<span class="pacc off"><em>${esc(a.region)}</em>${label}</span>`; };
  $('#pros').innerHTML = `<div class="seg lg">${lgs.map((l) => `<a href="#/pros/${l.key}" class="${l === cur ? 'on' : ''}">${l.key}</a>`).join('')}</div>
    <input class="dt-q" id="pq" placeholder="Chercher une équipe ou un joueur">
    <div class="teams2">${cur.teams.map((t) => `<section class="card2 team2"><div class="t2-h">${t.logo ? `<img src="${esc(t.logo)}" alt="" loading="lazy" onerror="this.remove()">` : ''}<b>${esc(t.name)}</b><small>${esc(t.short || '')}</small></div>
      ${t.players.map((p) => `<div class="pl2" data-q="${esc((t.name + ' ' + p.id + ' ' + (p.real || '')).toLowerCase())}">${ROLE_OF[p.role] ? roleIcon(ROLE_OF[p.role]) : `<span class="prole">${esc(p.role || '')}</span>`}
        <div><b>${esc(p.id)}</b><small>${esc((p.real || '').replace(/&nbsp;/g, ' ').replace(/&amp;/g, '&'))}${p.country ? ' · ' + esc(p.country) : ''}</small></div><div class="accs">${(p.accounts || []).slice(0, 3).map(acc).join('')}</div></div>`).join('')}</section>`).join('')}</div>
    <p class="muted">${d.updated ? `Mis à jour ${ago(d.updated * 1000)}. ` : ''}Les comptes viennent de Leaguepedia et peuvent dater.</p>`;
  $('#pq').addEventListener('input', (e) => {
    const q = e.target.value.trim().toLowerCase();
    view.querySelectorAll('.team2').forEach((t) => { let any = false; t.querySelectorAll('.pl2').forEach((r) => { const ok = !q || r.dataset.q.includes(q); r.style.display = ok ? '' : 'none'; any = any || ok; }); t.style.display = any ? '' : 'none'; });
  });
}

// ---------------------------------------------------------------- data studio (stats globales de la collecte)
async function studioPage() {
  document.title = 'Statistiques LoL du patch | ATMapp';
  view.innerHTML = `<div class="page-h"><h1>Statistiques du patch</h1><p class="muted" id="dsSub"></p></div><div id="ds"><div class="loading"><div class="bar"><i></i></div></div></div>`;
  let d;
  try { [d] = await Promise.all([api('/api/studio'), ddNames()]); } catch (e) { $('#ds').innerHTML = `<div class="problem"><p>${esc(e.message)}</p></div>`; return; }
  $('#dsSub').textContent = `${nf(d.matches)} parties classées collectées (tous les rangs) · patch ${d.patch || '?'} · ${d.champions} champions`;
  const bar = (v, max) => `<i class="dsb"><b style="width:${Math.round(v / max * 100)}%"></b></i>`;
  const wr = (w) => `<em class="${w >= 50 ? 'win-t' : 'loss-t'}">${nf(w, 1)} %</em>`;
  const block = (title, rows, icon, label, unit = 'des joueurs', head = 'Popularité') => {
    if (!rows || !rows.length) return '';
    const mx = Math.max(...rows.map((r) => r.pr));
    return `<section class="card2 ds-b"><h2>${title}</h2><div class="dsr-h"><span></span><small>Nom</small><small class="pop">${head} (${unit})</small><small>Victoires</small></div>${rows.map((r) => `<div class="dsr">${icon(r)}<span class="n">${label(r)}</span>${bar(r.pr, mx)}<span class="v">${nf(r.pr, 1)} %</span>${wr(r.wr)}</div>`).join('')}</section>`;
  };
  const spl = (k) => k.split('-').map((x) => spellImg(Number(x))).join('');
  const SPF = { Flash: 'Saut éclair', Dot: 'Embrasement', Smite: 'Châtiment', Teleport: 'Téléportation', Heal: 'Soins', Exhaust: 'Fatigue', Barrier: 'Barrière', Haste: 'Fantôme', Boost: 'Purge', Mana: 'Clarté', Snowball: 'Boule de neige' };
  const spn = (k) => k.split('-').map((x) => { const n = (DDN.spells[x] || '').replace('Summoner', ''); return SPF[n] || n || x; }).join(' + ');
  const cname = (id) => esc((DDN.champs[id] || {}).n || id);
  const ROLE_N = { TOP: 'Top', JUNGLE: 'Jungle', MIDDLE: 'Mid', BOTTOM: 'ADC', UTILITY: 'Support' };
  const rtot = d.roles.reduce((n, r) => n + r.n, 0) || 1;
  $('#ds').innerHTML = `<div class="ds-grid">
    ${block('Champions les plus joués', d.picked, (r) => champImg(r.id), (r) => cname(r.id), 'des parties')}
    ${block('Les plus bannis', d.banned, (r) => champImg(r.id), (r) => cname(r.id), 'des parties', 'Bannissements')}
    ${block('Meilleurs taux de victoire', d.best, (r) => champImg(r.id), (r) => cname(r.id), 'des parties')}
    ${block('Pires taux de victoire', d.worst, (r) => champImg(r.id), (r) => cname(r.id), 'des parties')}
    ${block('Runes principales', d.keystones, (r) => runeImg(Number(r.id)), (r) => esc(DDN.runes[r.id] || r.id))}
    ${block('Arbres secondaires', d.styles, (r) => runeImg(Number(r.id)), (r) => esc(DDN.runes[r.id] || r.id))}
    ${block('Sorts d\'invocateur', d.spells, (r) => `<span class="sp2i">${spl(r.id)}</span>`, (r) => esc(spn(r.id)))}
    ${block('Objets les plus construits', d.items, (r) => itemImg(Number(r.id)), (r) => esc(DDN.items[r.id] || r.id))}
    ${block('Ordre de montée des compétences', d.skills, (r) => `<span class="skx">${r.id.split('').map((k) => `<kbd>${k}</kbd>`).join('')}</span>`, (r) => esc(r.id.split('').join(' › ')))}
  </div><p class="muted">Calculé sur les parties classées collectées par Collector. Plus il tourne, plus les chiffres sont précis.</p>`;
}

// ---------------------------------------------------------------- matchups (face-a-face de deux champions)
async function matchupsPage(a, b) {
  document.title = 'Matchups | ATMapp';
  await ddNames();
  const opts = Object.entries(DDN.champs).sort((x, y) => x[1].n.localeCompare(y[1].n)).map(([id, c]) => `<option value="${esc(id)}"${id.toLowerCase() === (a || '').toLowerCase() ? ' selected' : ''}>${esc(c.n)}</option>`).join('');
  let optsB = opts.replace(' selected', '').replace(`value="${esc(b || '')}"`, `value="${esc(b || '')}" selected`);
  // champion absent de la liste (noms pas encore charges) : on l'ajoute pour que la selection reste visible
  if (b && !optsB.includes(' selected')) optsB = `<option value="${esc(b)}" selected>${esc(b)}</option>` + optsB;
  view.innerHTML = `<div class="page-h"><h1>Matchups</h1><p class="muted">Choisis ton champion et celui d'en face : duels par niveau, écart d'or, builds et vidéos de Challengers sur ce matchup.</p></div>
    <div class="mu-pick card2"><select id="muA" aria-label="Ton champion"><option value="">Ton champion</option>${opts}</select>
      <button class="btn ghost mu-swap" id="muSwap" type="button" title="Inverser" aria-label="Inverser les champions">⇄</button>
      <select id="muB" aria-label="Adversaire"><option value="">Adversaire</option>${optsB}</select></div><div id="mu"></div>`;
  const ch = () => { const x = $('#muA').value, y = $('#muB').value; if (x && y) go(`#/matchups/${x}/${y}`); };
  $('#muA').addEventListener('change', ch); $('#muB').addEventListener('change', ch);
  $('#muSwap').addEventListener('click', () => { const x = $('#muA').value, y = $('#muB').value; if (x && y) go(`#/matchups/${y}/${x}`); });
  if (!a || !b) { $('#mu').innerHTML = '<div class="card2 mu-empty"><b>Choisis deux champions</b><small>Par exemple ton champion et celui que tu croises le plus souvent.</small></div>'; return; }
  $('#mu').innerHTML = '<div class="loading"><div class="bar"><i></i></div></div>';
  let m;
  try { m = await api(`/api/matchup2?a=${encodeURIComponent(a)}&b=${encodeURIComponent(b)}`); } catch (e) { $('#mu').innerHTML = `<div class="problem"><p>${esc(e.message)}</p></div>`; return; }
  if (!m) { $('#mu').innerHTML = '<div class="problem"><p>Champion inconnu.</p></div>'; return; }
  document.title = `${m.nameA} contre ${m.nameB} : matchup, build et conseils | ATMapp`;
  const A = m.nameA, B = m.nameB;
  const me = m.me || m.otp, him = m.him || m.otpHim;
  // ---- verdict
  const wr = m.g ? m.wr : me ? me.wr : 50;
  const verdict = wr >= 53 ? ['fav', 'Matchup favorable'] : wr <= 47 ? ['dur', 'Matchup difficile'] : ['eq', 'Matchup équilibré'];
  const hero = `<div class="mu-hero card2">
    <a class="mu-ch" href="#/champion/${encodeURIComponent(m.a)}/ranked">${champImg(m.imgA)}<b>${esc(A)}</b><small>${nf(m.wrA, 1)} % de victoires en général</small></a>
    <div class="mu-v ${verdict[0]}">${ring(Math.round(wr))}<b>${nf(wr, 1)} %</b><span>${verdict[1]}</span>
      <small>${m.g ? `${nf(m.g)} parties face à face · patch ${esc(m.patch || '')}` : 'Pas encore de parties face à face'}</small>
      ${me && me.fb != null && me.fbn >= 5 ? `<small>Premier kill du duel : <b class="${me.fb >= 50 ? 'win-t' : 'loss-t'}">${nf(me.fb)} %</b> pour ${esc(A)}</small>` : ''}
      ${m.g && m.g < 30 ? '<small class="muted">Peu de parties : à prendre avec prudence.</small>' : ''}</div>
    <a class="mu-ch" href="#/champion/${encodeURIComponent(m.b)}/ranked">${champImg(m.imgB)}<b>${esc(B)}</b><small>${nf(m.wrB, 1)} % de victoires en général</small></a></div>`;
  // ---- niveaux : duels gagnes par tranche de niveau
  const duels = me ? me.duels : [];
  const lvl = duels.map((d) => {
    const n = d.w + d.l, ok = n >= 4;
    const cls = !ok ? 'na' : d.wr >= 54 ? 'up' : d.wr <= 46 ? 'down' : 'mid';
    const lab = !ok ? 'Pas assez de duels' : d.wr >= 54 ? 'Fort' : d.wr <= 46 ? 'Faible' : 'Égal';
    return `<div class="mu-lv ${cls}"><small>Niv. ${d.lv}</small><div class="mu-bar"><i style="height:${ok ? Math.max(6, d.wr) : 0}%"></i></div><b>${ok ? nf(d.wr) + ' %' : '–'}</b><em>${lab}</em><small class="muted">${n ? nf(n) + ' duels' : ''}</small></div>`;
  }).join('');
  // ---- or au fil de la lane (courbe)
  const ph = me ? me.phase : [];
  let curve = '';
  if (ph.length >= 2) {
    const W = 520, H = 170, pad = 28, max = Math.max(400, ...ph.map((p) => Math.abs(p.gold))) * 1.15;
    const x = (i) => pad + i * (W - 2 * pad) / (ph.length - 1), y = (v) => H / 2 - v / max * (H / 2 - 18);
    const pts = ph.map((p, i) => `${x(i).toFixed(1)},${y(p.gold).toFixed(1)}`).join(' ');
    curve = `<svg class="mu-curve" viewBox="0 0 ${W} ${H}" role="img" aria-label="Écart d'or moyen">
      <rect x="0" y="0" width="${W}" height="${H / 2}" class="ah"/><rect x="0" y="${H / 2}" width="${W}" height="${H / 2}" class="bh"/>
      <line x1="${pad}" x2="${W - pad}" y1="${H / 2}" y2="${H / 2}" class="zero"/>
      <text x="8" y="14" class="lbl">${esc(A)} devant</text><text x="8" y="${H - 6}" class="lbl">${esc(B)} devant</text>
      <polyline points="${pts}" class="ln"/>
      ${ph.map((p, i) => `<g><circle cx="${x(i)}" cy="${y(p.gold)}" r="4.5" class="${p.gold >= 0 ? 'pa' : 'pb'}"><title>${p.min} min : ${p.gold >= 0 ? '+' : ''}${nf(p.gold)} or, ${p.lvl >= 0 ? '+' : ''}${nf(p.lvl, 1)} niveau (${nf(p.n)} parties)</title></circle>
        <text x="${x(i)}" y="${y(p.gold) + (p.gold >= 0 ? -10 : 18)}" class="val" text-anchor="middle">${p.gold >= 0 ? '+' : ''}${nf(p.gold)}</text>
        <text x="${x(i)}" y="${H / 2 + 14}" class="min" text-anchor="middle">${p.min}'</text></g>`).join('')}</svg>`;
  }
  // ---- points forts / faibles (d'apres les chiffres)
  const good = [], bad = [];
  duels.filter((d) => d.w + d.l >= 20).forEach((d) => {
    if (d.wr >= 54) good.push(`Niveaux ${d.lv} : ${nf(d.wr)} % des duels gagnés. Cherche les échanges.`);
    if (d.wr <= 46) bad.push(`Niveaux ${d.lv} : ${nf(d.wr)} % des duels gagnés seulement. Échanges courts, et farm sous ta tour si besoin.`);
  });
  const at = (mn) => ph.find((p) => p.min === mn);
  const g10 = at(10), g20 = at(20) || at(15);
  if (g10 && g10.gold >= 150) good.push(`+${nf(g10.gold)} or à 10 min en moyenne.`);
  if (g10 && g10.gold <= -150) bad.push(`${nf(g10.gold)} or à 10 min en moyenne. Joue prudent et attends ton jungler.`);
  if (g10 && g20 && g20.gold - g10.gold >= 350) good.push(`L'écart tourne en ta faveur ensuite : ${g20.gold >= 0 ? '+' : ''}${nf(g20.gold)} or à ${g20.min} min.`);
  if (g10 && g20 && g20.gold - g10.gold <= -350) bad.push(`${esc(B)} reprend l'avantage ensuite : ${nf(g20.gold)} or à ${g20.min} min. Utilise ton avance tôt.`);
  if (g10 && g10.lvl >= 0.3) good.push(`+${nf(g10.lvl, 1)} niveau à 10 min en moyenne.`);
  if (g10 && g10.lvl <= -0.3) bad.push(`${nf(g10.lvl, 1)} niveau à 10 min en moyenne.`);
  if (me && me.fb != null && me.fbn >= 5 && me.fb >= 58) good.push(`Premier kill du duel pour ${esc(A)} dans ${nf(me.fb)} % des parties.`);
  if (me && me.fb != null && me.fbn >= 5 && me.fb <= 42) bad.push(`Premier kill du duel pour ${esc(B)} dans ${nf(100 - me.fb)} % des parties. Méfie-toi de ses premiers niveaux.`);
  const tips = `<div class="mu-two"><section class="card2 mu-tips good"><h3>Ce qui marche pour ${esc(A)}</h3>${good.length ? `<ul>${good.map((t) => `<li>${t}</li>`).join('')}</ul>` : '<p class="muted">Pas assez de données pour l\'instant.</p>'}</section>
    <section class="card2 mu-tips bad"><h3>Ce qui coince pour ${esc(A)}</h3>${bad.length ? `<ul>${bad.map((t) => `<li>${t}</li>`).join('')}</ul>` : '<p class="muted">Pas assez de données pour l\'instant.</p>'}</section></div>`;
  const lane = me && me.n ? `<section class="card2 mu-lane"><h3>La lane, niveau par niveau</h3><p class="muted">Duels gagnés par ${esc(A)} selon son niveau (kills entre vous deux), sur ${nf(me.n)} parties analysées minute par minute.</p>
      <div class="mu-lvs">${lvl}</div>${curve ? `<h3>Écart d'or moyen pendant la partie</h3>${curve}` : ''}</section>`
    : '<section class="card2 mu-lane"><h3>La lane, niveau par niveau</h3><p class="muted">Les duels et l\'écart d\'or arrivent avec les prochaines parties lues par Collector (il analyse maintenant chaque face-à-face minute par minute).</p></section>';
  // ---- build dans ce matchup
  const build = (x, who, vsName, tag) => {
    if (!x) return '';
    return `<div class="mu-build" data-k="${tag}"><div class="mu-bk"><small>Rune clé</small>${x.keys.slice(0, 2).map((k) => `<span class="mu-pk">${runeImg(k.id)}<b>${esc(k.name)}</b><em>${nf(k.pick)} % · <i class="${k.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(k.wr)} %</i></em></span>`).join('')}</div>
      ${x.starts.length ? `<div class="mu-bk"><small>Départ</small>${x.starts.map((st) => `<span class="mu-set">${st.items.map((i) => itemImg(i)).join('')}<em>${nf(st.g)} · ${nf(st.wr)} %</em></span>`).join('')}</div>` : ''}
      ${x.skills.length ? `<div class="mu-bk"><small>Compétences</small><div class="skills sm">${x.skills[0].order.split('').map((k, i) => `<kbd>${k}</kbd>${i < 2 ? '<span>›</span>' : ''}`).join('')}</div></div>` : ''}
      <div class="mu-bk wide"><small>Objets contre ${esc(vsName)}</small><div class="mu-its">${x.items.map((it) => `<span class="${it.boots ? 'boots' : ''}" title="${esc(it.name)} : dans ${nf(it.pick)} % des parties, ${nf(it.wr)} % de victoires">${itemImg(it.id)}<em class="${it.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(it.wr)} %</em></span>`).join('')}</div></div>
      <p class="legend">${who} : ${nf(x.g)} parties, ${nf(x.wr, 1)} % de victoires.</p></div>`;
  };
  const tabs = [m.me && ['all', 'Tous les joueurs', build(m.me, 'Tous les joueurs', B, 'all')], m.otp && ['otp', 'One-tricks et Challengers', build(m.otp, 'One-tricks et Challengers', B, 'otp')]].filter(Boolean);
  const buildSec = tabs.length ? `<section class="card2 mu-bs"><div class="mu-bh"><h3>Ton build contre ${esc(B)}</h3>${tabs.length > 1 ? `<div class="seg">${tabs.map((t, i) => `<button type="button" data-t="${t[0]}" class="${i === (m.otp ? 1 : 0) ? 'on' : ''}">${t[1]}</button>`).join('')}</div>` : ''}</div>
      ${tabs.map((t, i) => `<div class="mu-tab" data-t="${t[0]}"${i === (tabs.length > 1 && m.otp ? 1 : 0) ? '' : ' hidden'}>${t[2]}</div>`).join('')}</section>` : '';
  const hisSec = him ? `<section class="card2 mu-bs him"><h3>Ce que ${esc(B)} joue contre ${esc(A)}</h3>${build(him, esc(B), A, 'him')}</section>` : '';
  const vids = (m.videos || []).concat(m.videosHim || []);
  const vidSec = vids.length ? `<section class="card2 vids"><h3>Vidéos de Challengers : ${esc(A)} contre ${esc(B)}</h3><div class="vgrid">${vids.map(videoCard).join('')}</div></section>` : '';
  $('#mu').innerHTML = hero + tips + lane + buildSec + hisSec + vidSec;
  view.querySelectorAll('.mu-bs .seg button').forEach((bt) => bt.addEventListener('click', () => {
    view.querySelectorAll('.mu-bs .seg button').forEach((x) => x.classList.toggle('on', x === bt));
    view.querySelectorAll('.mu-tab').forEach((x) => { x.hidden = x.dataset.t !== bt.dataset.t; });
  }));
  bindVideos($('#mu'));
}

// ---------------------------------------------------------------- analyse d'une video (chronologie officielle Riot)
async function recAnalyse(cur, vid) {
  const box = $('#ra');
  const me = meGet();
  if (!me) { box.innerHTML = '<h2>Analyse de la partie</h2><p class="muted">Relie ton compte (Réglages) : ATMapp retrouve ta partie sur les serveurs Riot et l\'analyse minute par minute.</p>'; return; }
  const len = Number.isFinite(vid.duration) ? vid.duration : 0;
  const end = cur.mtime, start = Math.round(end - len * 1000);
  let a;
  try { a = await api(`/api/rec-analyse?region=${me.region}&id=${encodeURIComponent(me.name + '#' + me.tag)}&start=${start}&end=${end}`); } catch (e) { box.innerHTML = `<h2>Analyse de la partie</h2><p class="muted">${esc(e.message)}</p>`; return; }
  if (!a) { box.innerHTML = '<h2>Analyse de la partie</h2><p class="muted">Partie introuvable.</p>'; return; }
  const off = a.offset || 0, dur = a.dur || 1;
  const seek = (t) => { vid.currentTime = Math.max(0, t + off - 8); vid.play(); vid.scrollIntoView({ behavior: 'smooth', block: 'center' }); };
  const sign = (n) => (n > 0 ? '+' : '') + nf(n);
  const opp = a.opp ? esc(a.opp.name) : 'ton vis-à-vis';
  // ---- chiffres
  const tiles = [['KDA', `${a.k} / ${a.d} / ${a.a}`, `${nf(a.kp)} % de participation`], ['CS à 10 min', nf(a.cs10), `${nf(a.cs)} au total`],
    ['Or à 10 min', sign(a.gd10), `contre ${opp}`], ['Or à 15 min', sign(a.gd15), `contre ${opp}`], ['Dégâts', nf(a.dmg), `${nf(a.gold)} or gagnés`], ['Vision', nf(a.vision), `${nf(a.wards)} balises posées`]]
    .map(([l, v, s2]) => `<div class="ra-t"><small>${l}</small><b>${v}</b><em>${s2}</em></div>`).join('');
  // ---- frise : kills, morts, objectifs, objets
  const pct = (t) => Math.min(100, t / dur * 100).toFixed(2);
  const marks = [
    ...a.kills.map((k) => `<button type="button" class="rm kill" style="left:${pct(k.t)}%" data-s="${k.t}" title="${mmss(k.t)} · ${k.mine ? 'Kill' : 'Assistance'} sur ${esc(k.victim)}"></button>`),
    ...a.deaths.map((d) => `<button type="button" class="rm death" style="left:${pct(d.t)}%" data-s="${d.t}" title="${mmss(d.t)} · Mort contre ${esc(d.killer)} (${esc(d.zone)})"></button>`),
    ...a.objs.filter((o) => !o.label.startsWith('Tour') || o.me).map((o) => `<button type="button" class="rm obj ${o.ours ? 'us' : 'them'}" style="left:${pct(o.t)}%" data-s="${o.t}" title="${mmss(o.t)} · ${esc(o.label)} ${o.ours ? 'pour ton équipe' : 'pour l\'équipe adverse'}"></button>`),
  ].join('');
  const itemsRow = a.items.map((it) => `<button type="button" class="ri" style="left:${pct(it.t)}%" data-s="${it.t}" title="${mmss(it.t)} · ${esc(it.name)}">${itemImg(it.id)}</button>`).join('');
  const ticks = Array.from({ length: Math.floor(dur / 300) + 1 }, (_, n) => `<span style="left:${pct(n * 300)}%">${n * 5}'</span>`).join('');
  const frise = `<div class="ra-fr"><div class="ra-its">${itemsRow}</div><div class="ra-line">${marks}</div><div class="ra-ticks">${ticks}</div>
    <p class="legend"><i class="lg kill"></i>kills et assistances <i class="lg death"></i>morts <i class="lg us"></i>objectifs pris <i class="lg them"></i>objectifs perdus · clique pour revoir le moment</p></div>`;
  // ---- carte : morts et kills
  const S = 300, P = (v) => (v / 14870 * S).toFixed(1), Q = (v) => (S - v / 14870 * S).toFixed(1);
  const map = `<svg class="ra-map" viewBox="0 0 ${S} ${S}" role="img" aria-label="Carte des kills et des morts">
    <rect width="${S}" height="${S}" rx="10" class="bg"/>
    <path d="M18 282 L18 18 L282 18" class="lane"/><path d="M18 282 L282 282 L282 18" class="lane"/><path d="M30 270 L270 30" class="lane"/>
    <path d="M30 30 L270 270" class="river"/>
    <circle cx="22" cy="278" r="16" class="base us"/><circle cx="278" cy="22" r="16" class="base them"/>
    ${a.kills.map((k) => k.x || k.y ? `<circle cx="${P(k.x)}" cy="${Q(k.y)}" r="5" class="pk" data-s="${k.t}"><title>${mmss(k.t)} · ${k.mine ? 'Kill' : 'Assistance'} sur ${esc(k.victim)}</title></circle>` : '').join('')}
    ${a.deaths.map((d, n) => `<g class="pd" data-s="${d.t}" transform="translate(${P(d.x)} ${Q(d.y)})"><path d="M-6 -6 L6 6 M6 -6 L-6 6"/><text y="-9" text-anchor="middle">${n + 1}</text><title>${mmss(d.t)} · mort n°${n + 1} contre ${esc(d.killer)}</title></g>`).join('')}
  </svg>`;
  // ---- conseils
  const tips = a.tips.length ? `<ul class="ra-tips">${a.tips.slice(0, 7).map((t) => `<li class="${t.kind}">${esc(t.text)}</li>`).join('')}</ul>` : '<p class="muted">Rien de marquant à corriger dans cette partie.</p>';
  // ---- courbe d'or contre le vis-a-vis
  const cv = a.curve.filter((c) => c.min > 0);
  let gold = '';
  if (cv.length > 2 && a.opp) {
    const W = 560, H = 160, pd = 26, gds = cv.map((c) => c.gold - c.oGold), mx = Math.max(500, ...gds.map(Math.abs)) * 1.1;
    const x = (n) => pd + n * (W - 2 * pd) / (cv.length - 1), y = (v) => H / 2 - v / mx * (H / 2 - 14);
    gold = `<svg class="mu-curve" viewBox="0 0 ${W} ${H}" role="img" aria-label="Écart d'or avec ${opp}"><rect width="${W}" height="${H / 2}" class="ah"/><rect y="${H / 2}" width="${W}" height="${H / 2}" class="bh"/>
      <line x1="${pd}" x2="${W - pd}" y1="${H / 2}" y2="${H / 2}" class="zero"/><text x="6" y="13" class="lbl">Tu es devant</text><text x="6" y="${H - 5}" class="lbl">${opp} devant</text>
      <polyline class="ln" points="${gds.map((g, n) => `${x(n).toFixed(1)},${y(g).toFixed(1)}`).join(' ')}"/>
      ${gds.map((g, n) => (n + 1) % 5 === 0 ? `<g><circle cx="${x(n)}" cy="${y(g)}" r="4" class="${g >= 0 ? 'pa' : 'pb'}"/><text x="${x(n)}" y="${y(g) + (g >= 0 ? -8 : 16)}" class="val" text-anchor="middle">${sign(g)}</text><text x="${x(n)}" y="${H / 2 + 13}" class="min" text-anchor="middle">${n + 1}'</text></g>` : '').join('')}</svg>`;
  }
  // ---- morts une par une
  const deaths = a.deaths.length ? `<div class="ra-ds">${a.deaths.map((d, n) => `<button type="button" class="ra-d" data-s="${d.t}"><b>${n + 1}</b><span class="tm">${mmss(d.t)}</span>${champImg(d.killerImg)}
      <span><b>${esc(d.zone)}</b><small>${d.enemies >= 3 ? `seul contre ${d.enemies}` : d.enemies === 2 ? '2 contre toi' : 'en 1 contre 1'}${d.allies ? `, ${d.allies} allié${d.allies > 1 ? 's' : ''} proche${d.allies > 1 ? 's' : ''}` : ', aucun allié proche'}${d.unspent >= 1300 ? ` · ${nf(d.unspent)} or non dépensés` : ''}${d.shutdown ? ` · prime de ${nf(d.shutdown)} or perdue` : ''}</small></span>
      <em class="${d.gd >= 0 ? 'win-t' : 'loss-t'}">${sign(d.gd)} or</em><i>Revoir ›</i></button>`).join('')}</div>` : '<p class="muted">Aucune mort : bien joué.</p>';
  const lv = a.levels.map((l) => `Niveau ${l.lvl} à ${mmss(l.t)}`).join(' · ');
  box.innerHTML = `<div class="ra-h">${champImg(a.champImg)}<div><h2>${esc(a.champ)}${a.opp ? ` <small>contre ${esc(a.opp.name)}</small>` : ''}</h2>
      <small class="${a.win ? 'win-t' : 'loss-t'}">${a.win ? 'Victoire' : 'Défaite'}</small><small> · ${mmss(a.dur)} · données officielles Riot, synchronisées avec la vidéo</small></div></div>
    <div class="ra-tiles">${tiles}</div>${frise}
    <div class="ra-two"><div><h3>Conseils pour cette partie</h3>${tips}</div><div><h3>Où ça s'est passé</h3>${map}<p class="legend"><i class="lg kill"></i>kills <i class="lg death"></i>morts (numérotées)</p></div></div>
    ${gold ? `<h3>Écart d'or avec ${opp}, minute par minute</h3>${gold}` : ''}
    <h3>Tes morts, une par une</h3>${deaths}
    <div class="ra-foot"><span><b>Ordre des compétences</b> <code>${esc(a.skills)}</code></span>${lv ? `<span><b>Paliers</b> ${lv}</span>` : ''}</div>`;
  box.querySelectorAll('[data-s]').forEach((b) => b.addEventListener('click', () => seek(Number(b.dataset.s))));
}

// ---------------------------------------------------------------- enregistrements (videos des parties + moments forts)
const MODE_FR = { CLASSIC: 'Faille de l\'invocateur', ARAM: 'ARAM', CHERRY: 'Arena', SWIFTPLAY: 'Partie rapide', URF: 'URF', KIWI: 'ARAM Mayhem' };
const MARK_FR = { kill: 'Kill', death: 'Mort', assist: 'Assist', multi: 'Multi-kill', obj: 'Objectif' };
async function recordingsPage(sel) {
  document.title = 'Enregistrements | ATMapp';
  const info = inApp ? await appCall('rec_info') : null;
  const p = inApp ? await appCall('overlay_prefs') : null;
  const on = !!(p && p.features && p.features.record === true);
  view.innerHTML = `<div class="page-h"><h1>Enregistrements</h1>
    ${inApp ? `<label class="rec-sw"><input type="checkbox" class="sw" id="recOn"${on ? ' checked' : ''}><span>${on ? 'Enregistrement automatique activé' : 'Enregistrement désactivé'}</span></label>
      <div class="acts"><button class="btn ghost" id="recDir" type="button">Ouvrir le dossier</button></div>` : ''}</div>
    ${inApp && info && !info.ffmpeg ? '<p class="note-app">Pour enregistrer, ATMapp utilise FFmpeg (gratuit). Lance <b>installer-ffmpeg.bat</b> dans le dossier ATMapp, puis relance ATMapp.</p>' : ''}
    ${inApp ? '<p class="muted">Tes parties sont filmées en arrière-plan par la carte graphique (presque rien pour le processeur). Tout reste sur ton PC, dans Vidéos\\ATMapp.</p>' : ''}
    <div id="recs"><div class="loading"><div class="bar"><i></i></div></div></div>`;
  const ro = $('#recOn');
  if (ro) ro.addEventListener('change', async () => { await appCall('set_feature', { key: 'record', on: ro.checked }); ro.nextElementSibling.textContent = ro.checked ? 'Enregistrement automatique activé' : 'Enregistrement désactivé'; });
  const rd = $('#recDir');
  if (rd) rd.addEventListener('click', () => appCall('rec_open_dir'));
  let d;
  try { d = await api('/api/recordings'); } catch (e) { $('#recs').innerHTML = `<div class="problem"><p>${esc(e.message)}</p></div>`; return; }
  if (!d.items.length) { $('#recs').innerHTML = `<div class="rec-empty card2"><b>Aucune partie enregistrée</b><small>${on ? 'Ta prochaine partie sera enregistrée automatiquement.' : 'Active l\'enregistrement, et ta prochaine partie sera filmée en arrière-plan.'}</small></div>`; return; }
  const cur = d.items.find((x) => x.file === sel) || d.items[0];
  const m = cur.meta || {};
  const len = m.length || 0;
  const marks = (m.marks || []);
  $('#recs').innerHTML = `<div class="rec-g"><div class="card2 rec-p"><video id="vid" src="/rec/${encodeURIComponent(cur.file)}" controls preload="metadata"></video>
      <div class="rec-tl">${len ? marks.map((k) => `<button type="button" class="mk ${k.kind}" style="left:${Math.min(100, k.t / len * 100)}%" data-t="${k.t}" title="${esc(k.label)} · ${mmss(k.t)}"></button>`).join('') : ''}</div>
      <div class="rec-h"><b>${esc(m.champ || 'Partie')}</b>${m.result ? `<span class="${m.result === 'Win' ? 'win-t' : 'loss-t'}">${m.result === 'Win' ? 'Victoire' : 'Défaite'}</span>` : ''}<small>${esc(MODE_FR[m.mode] || m.mode || '')} · ${new Date(cur.mtime).toLocaleString('fr-FR')} · ${(cur.size / 1e6).toFixed(0)} Mo</small>
        ${inApp ? `<button class="btn ghost" id="recDel" type="button">Supprimer</button>` : ''}</div>
      <div class="rec-ms">${marks.length ? marks.map((k) => `<button type="button" class="mrow ${k.kind}" data-t="${k.t}"><i></i><b>${mmss(k.t)}</b>${esc(k.label)}</button>`).join('') : '<small class="muted">Pas de moments forts pour cette vidéo.</small>'}</div></div>
    <div class="card2 rec-l">${d.items.map((x) => { const mm = x.meta || {}; return `<a class="rl${x === cur ? ' on' : ''}" href="#/recordings/${encodeURIComponent(x.file)}">${mm.champ ? champImg(mm.champ) : '<span class="ph"></span>'}<div><b>${esc(mm.champ || x.file)}</b><small>${new Date(x.mtime).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })}${mm.length ? ' · ' + mmss(mm.length) : ''}</small></div>${mm.result ? `<em class="${mm.result === 'Win' ? 'win-t' : 'loss-t'}">${mm.result === 'Win' ? 'V' : 'D'}</em>` : ''}</a>`; }).join('')}</div></div>`;
  const vid = $('#vid');
  view.querySelectorAll('[data-t]').forEach((b) => b.addEventListener('click', () => { vid.currentTime = Math.max(0, Number(b.dataset.t) - 5); vid.play(); }));
  $('#recs').insertAdjacentHTML('beforeend', '<section class="card2 ra" id="ra"><h2>Analyse de la partie</h2><div class="loading"><div class="bar"><i></i></div></div></section>');
  const runAnalyse = () => recAnalyse(cur, vid);
  if (vid.readyState >= 1) runAnalyse(); else vid.addEventListener('loadedmetadata', runAnalyse, { once: true });
  const del = $('#recDel');
  if (del) del.addEventListener('click', async () => {
    if (del.dataset.sure !== '1') { del.dataset.sure = '1'; del.textContent = 'Confirmer la suppression'; return; }
    vid.removeAttribute('src'); vid.load();
    await appCall('rec_delete', { name: cur.file });
    go('#/recordings');
  });
}

// ---------------------------------------------------------------- collections (skins et balises, lues dans le client)
async function collectionsPage(tab) {
  document.title = 'Collections | ATMapp';
  tab = tab === 'wards' ? 'wards' : 'skins';
  view.innerHTML = `<div class="page-h"><h1>Collections</h1><div class="seg">${[['skins', 'Skins'], ['wards', 'Balises']].map(([k, l]) => `<a href="#/collections/${k}" class="${k === tab ? 'on' : ''}">${l}</a>`).join('')}</div>
    <div class="acts"><span class="muted" id="pfSt"></span><button class="btn ghost" id="pfGo" type="button">Tout télécharger</button></div></div><div id="col"><div class="loading"><p>Lecture de ta collection dans le client League…</p><div class="bar"><i></i></div></div></div>`;
  // « Tout télécharger » : icônes des champions, vignettes et splash arts de tous les skins, toutes les balises
  const pfShow = async (start) => {
    let p; try { p = await api('/api/prefetch' + (start ? '?start=1' : '')); } catch (e) { return; }
    const st = $('#pfSt'), b = $('#pfGo'); if (!st) return;
    b.disabled = p.running;
    st.textContent = p.running ? `Téléchargement : ${nf(p.done)} / ${nf(p.total)} images (${Math.round(p.done / Math.max(1, p.total) * 100)} %)` : p.total ? `Terminé : ${nf(p.total)} images sur ce PC` : '';
    if (p.running) setTimeout(() => { if ($('#pfSt')) pfShow(false); }, 2000);
  };
  $('#pfGo').addEventListener('click', () => pfShow(true));
  pfShow(false);
  if (!inApp) { $('#col').innerHTML = '<p class="note-app">Ta collection se lit dans le client League : ouvre cette page depuis ATMapp.</p>'; return; }
  const c = await appCall('collection');
  if (!c) { $('#col').innerHTML = `<div class="problem"><h2>Client League introuvable</h2><p>Lance le client League puis actualise.</p>${appErr ? `<p class="muted">Détail : ${esc(appErr)}</p>` : ''}</div>`; return; }
  const CD = 'https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default';
  if (tab === 'wards') {
    const own = c.wards.filter((w) => w.owned).length;
    $('#col').innerHTML = `<p class="muted">${own} balises sur ${c.wards.length}.</p><div class="wards">${c.wards.map((w) => `<div class="ward${w.owned ? '' : ' no'}"><img src="/api/ward/${w.id}.png" alt="" loading="lazy" onerror="this.style.visibility='hidden'"><small>${esc(w.name)}</small></div>`).join('')}</div>`;
    return;
  }
  const all = c.champs.flatMap((ch) => ch.skins.map((k) => Object.assign({ champ: ch.name, cid: ch.id, alias: ch.alias }, k)));
  const own = all.filter((k) => k.owned).length;
  const draw = (filter, q) => {
    const list = all.filter((k) => (filter === 'all' || (filter === 'own') === k.owned) && (!q || (k.name + ' ' + k.champ).toLowerCase().includes(q)));
    shown = list.slice(0, 400);
    $('#skins').innerHTML = shown.map((k, i) => `<button type="button" class="skin${k.owned ? '' : ' no'}" data-i="${i}" title="Voir le splash art"><img src="/api/skin/tile/${k.cid}/${k.id}.jpg" alt="" loading="lazy"><small>${esc(k.name)}</small></button>`).join('') + (list.length > 400 ? `<p class="muted">… et ${list.length - 400} autres (affine la recherche).</p>` : '');
  };
  // aperçu en grand : splash art du skin (Community Dragon), flèches pour passer au suivant, Échap pour fermer
  let shown = [];
  const open = (i) => {
    const k = shown[i]; if (!k) return;
    let box = $('#splashBox');
    if (!box) { box = document.createElement('div'); box.id = 'splashBox'; box.className = 'splash-box'; box.setAttribute('role', 'dialog'); box.setAttribute('aria-modal', 'true'); document.body.appendChild(box); }
    box.dataset.i = i;
    box.innerHTML = `<figure><img src="/api/skin/splash/${k.cid}/${k.id}.jpg" alt="Splash art de ${esc(k.name)}">
      <figcaption><b>${esc(k.name)}</b><span>${esc(k.champ)}${k.rarity && k.rarity !== 'kNoRarity' ? ' · ' + esc(String(k.rarity).replace(/^k/, '')) : ''}</span>
        <em class="${k.owned ? 'own' : 'miss'}">${k.owned ? 'Possédé' : 'Pas encore possédé'}</em></figcaption></figure>
      <button type="button" class="sb-x" aria-label="Fermer">×</button>
      ${i > 0 ? '<button type="button" class="sb-p" aria-label="Skin précédent">‹</button>' : ''}${i < shown.length - 1 ? '<button type="button" class="sb-n" aria-label="Skin suivant">›</button>' : ''}`;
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
  window.addEventListener('hashchange', close, { once: true });
  $('#col').innerHTML = `<div class="colbar"><b>${own}</b> skins possédés sur ${all.length} (${Math.round(own / Math.max(1, all.length) * 100)} %)
    <span class="seg" id="cf"><a data-f="own" class="on" href="javascript:void 0">Possédés</a><a data-f="no" href="javascript:void 0">Manquants</a><a data-f="all" href="javascript:void 0">Tous</a></span>
    <input id="cq" placeholder="Chercher un skin ou un champion"></div><div class="skins" id="skins"></div>`;
  let f = 'own';
  draw(f, '');
  view.querySelectorAll('#cf a').forEach((a) => a.addEventListener('click', () => { f = a.dataset.f; view.querySelectorAll('#cf a').forEach((x) => x.classList.toggle('on', x === a)); draw(f, $('#cq').value.trim().toLowerCase()); }));
  $('#cq').addEventListener('input', (e) => draw(f, e.target.value.trim().toLowerCase()));
  $('#skins').addEventListener('click', (e) => { const b = e.target.closest('.skin'); if (b) open(Number(b.dataset.i)); });
}

// ---------------------------------------------------------------- overlays et réglages (dans ATM App)
const OVERLAYS = [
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
const LANE_KEYS = [[9, 'Tab'], [0xDE, '² (au-dessus de Tab)'], [0x14, 'Verr. Maj'], [0x12, 'Alt'], [0xA0, 'Maj gauche'], [0x05, 'Bouton souris 4'], [0x06, 'Bouton souris 5'], [0x20, 'Espace'],
  ...Array.from({ length: 12 }, (_, i) => [0x70 + i, 'F' + (i + 1)]), ...'AZERTYUIOPQSDFGHJKLMWXCVBN'.split('').map((c) => [c.charCodeAt(0), c])];
async function overlaysPage() {
  document.title = 'Overlays | ATMapp';
  const f = inApp ? await prefsLoad() : {};
  const on = (k) => (k === 'autoimport' ? f[k] === true : f[k] !== false);
  view.innerHTML = `<div class="page-h"><h1>Overlays</h1><div class="acts">${inApp ? '<button class="btn ghost" data-ov="toggle" type="button">Afficher / masquer</button><button class="btn ghost" data-ov="move" type="button">Déplacer</button><button class="btn ghost" data-ov="reset" type="button">Replacer</button>' : ''}</div></div>
    ${inApp ? '' : '<p class="note-app">Ces réglages se changent depuis la fenêtre d\'ATMapp (icône près de l\'horloge, « Ouvrir ATMapp »).</p>'}
    ${OVERLAYS.map(([sec, list]) => `<h2 class="sec-h">${sec}</h2><div class="ovg">${list.map(([k, t, d]) => `<label class="card2 ov"><div><b>${t}</b><small>${d}</small></div><input type="checkbox" class="sw" data-k="${k}"${on(k) ? ' checked' : ''}${inApp ? '' : ' disabled'}></label>`).join('')}</div>`).join('')}
    ${inApp ? `<h2 class="sec-h">Réglages des overlays</h2><div class="card2 set ovset">
      <div class="row"><span><b>Objectifs suivis</b><small>Les pastilles affichées en jeu.</small></span><span class="chk">${[['gr', 'Larves'], ['dr', 'Dragon'], ['he', 'Héraut'], ['ba', 'Baron'], ['in', 'Inhibiteurs']].map(([k, l]) => `<label><input type="checkbox" data-hide="${k}"${(f.obj_hide || []).includes(k) ? '' : ' checked'}> ${l}</label>`).join('')}</span></div>
      <div class="row"><span><b>Afficher les objectifs à partir de</b><small>Avant, rien n'est affiché.</small></span><span><input type="range" id="objFrom" min="0" max="20" step="1" value="${Number(f.obj_from || 0)}"> <b id="objFromV">${Number(f.obj_from || 0)} min</b></span></div>
      <div class="row"><span><b>Benchmarking : comparer à</b><small>Les repères de ton rôle, ton vis-à-vis, ou les deux.</small></span><span class="seg" id="bcmp">${[['both', 'Les deux'], ['rank', 'Rang'], ['opp', 'Adversaire']].map(([k, l]) => `<a href="javascript:void 0" data-v="${k}" class="${(f.bench_cmp || 'both') === k ? 'on' : ''}">${l}</a>`).join('')}</span></div>
      <div class="row"><span><b>Écart d'or par voie : touche</b><small>Le tableau des scores de League s'ouvre avec Tab : garde Tab pour que les deux s'affichent ensemble.</small></span>
        <select id="lanesKey">${LANE_KEYS.map(([v, l]) => `<option value="${v}"${Number(f.lanes_key || 9) === v ? ' selected' : ''}>${l}</option>`).join('')}</select></div>
      <div class="row"><span><b>Écart d'or par voie : affichage</b><small>Maintenir : visible tant que la touche est enfoncée. Basculer : un appui l'affiche, un autre le cache.</small></span>
        <span class="seg" id="lanesMode">${[['hold', 'Maintenir'], ['toggle', 'Basculer']].map(([k, l]) => `<a href="javascript:void 0" data-v="${k}" class="${(f.lanes_mode || 'hold') === k ? 'on' : ''}">${l}</a>`).join('')}</span></div>
      <div class="row"><span><b>Écart d'or par voie : espacement des lignes</b><small>À ajuster si les lignes ne tombent pas pile sous celles du tableau (Ctrl+P en jeu pour le déplacer).</small></span><span><input type="range" id="lanesGap" min="4" max="10" step="0.1" value="${Number(f.lanes_gap || 6.84)}"> <b id="lanesGapV">${Number(f.lanes_gap || 6.84).toFixed(1)}</b></span></div>
      <div class="row"><span><b>Écart d'or par voie toujours visible</b><small>Sinon, seulement avec la touche ci-dessus.</small></span><input type="checkbox" class="sw" id="lanesAlways"${f.lanes_always === true ? ' checked' : ''}></div></div>` : ''}
    <p class="muted">Raccourcis en jeu : Tab écart d'or par voie · Alt+I prochain objet · Ctrl+X masquer les overlays · Ctrl+P placer les overlays (glisser-déposer) · Ctrl+Maj+Q quitter.</p>
    ${inApp ? '<div class="savebar" id="saveBar"><span id="svMsg"></span><button class="btn ghost" id="svCancel" type="button">Annuler</button><button class="btn" id="svSave" type="button">Enregistrer</button></div>' : ''}`;
  view.querySelectorAll('[data-ov]').forEach((b) => b.addEventListener('click', () => appCall('overlay_cmd', { what: b.dataset.ov })));
  if (!inApp) return;
  // les changements attendent le bouton « Enregistrer »
  const dirty = {};
  const bar = $('#saveBar'), msg = $('#svMsg'), sv = $('#svSave');
  const mark = (k, v) => {
    dirty[k] = v; const n = Object.keys(dirty).length;
    bar.classList.remove('ok', 'err'); bar.classList.add('on');
    msg.textContent = n > 1 ? `${n} modifications non enregistrées` : '1 modification non enregistrée';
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
    sv.disabled = true; sv.textContent = 'Enregistrement…';
    const ok = await prefsSave(dirty);
    const back = ok ? await prefsLoad() : {};
    const good = ok && keys.every((k) => JSON.stringify(back[k]) === JSON.stringify(dirty[k]));
    sv.disabled = false; sv.textContent = 'Enregistrer';
    if (good) {
      keys.forEach((k) => delete dirty[k]);
      bar.classList.add('ok'); msg.textContent = "Enregistré. L'overlay est à jour.";
      setTimeout(() => { if (!Object.keys(dirty).length) bar.classList.remove('on', 'ok'); }, 2500);
    } else { bar.classList.add('err'); msg.textContent = "L'enregistrement a échoué. Réessaie, ou relance ATMapp."; }
  });
}
const POOL_ROLES = [['ALL', 'Tous les rôles'], ['TOP', 'Top'], ['JUNGLE', 'Jungle'], ['MIDDLE', 'Mid'], ['BOTTOM', 'ADC'], ['UTILITY', 'Support']];
const chip = (id) => `<span class="chip" data-id="${esc(id)}">${champImg((DDN.champs[id] || {}).n ? id : id)}${esc((DDN.champs[id] || {}).n || id)}<button type="button" aria-label="Retirer">×</button></span>`;
async function settingsPage() {
  document.title = 'Réglages | ATMapp';
  const m = meGet();
  await ddNames();
  const p = inApp ? await appCall('overlay_prefs') : null;
  const feats = (p && p.features) || {};
  const prot = !p || !p.features || p.features.protect !== false;
  view.innerHTML = `<div class="page-h"><h1>Réglages</h1></div>
    <section class="card2 set"><h2>Ton compte</h2><p class="muted">${inApp ? 'Relié automatiquement quand le client League est ouvert. Tu peux aussi l\'écrire toi-même.' : 'Ton Riot ID : ton tableau de bord s\'ouvre dessus en arrivant sur le site.'}</p>
      <form id="setMe" class="big-search sm" autocomplete="off"><select name="region" aria-label="Serveur">${regionOptions()}</select><input name="id" placeholder="Pseudo#TAG" value="${m ? esc(m.name + '#' + m.tag) : ''}" aria-label="Ton Riot ID"><button type="submit">Enregistrer</button></form>
      ${inApp ? '<button class="btn ghost" id="relink" type="button">Relire depuis le client League</button>' : ''}<span id="setMsg" class="muted"></span></section>
    ${publicSite ? '' : `<section class="card2 set"><h2>Sélection des champions</h2>
      <label class="row"><span><b>Position du Saut éclair</b><small>Utilisée par l'import des sorts.</small></span><span class="seg" id="flash">${['D', 'F'].map((k) => `<a href="javascript:void 0" data-f="${k}" class="${(feats.flash || 'D') === k ? 'on' : ''}">${k === 'D' ? 'Gauche (D)' : 'Droite (F)'}</a>`).join('')}</span></label>
      <h3>Pool de champions</h3><p class="muted">Les suggestions de la sélection se limitent à ce pool. Un rôle vide utilise le pool « tous les rôles ».</p>
      <div class="pools">${POOL_ROLES.map(([r, l]) => `<div class="pool" data-r="${r}"><b>${l}</b><span class="chips">${((feats.pool || {})[r] || []).map((c) => chip(c)).join('')}</span><input placeholder="Ajouter un champion" list="champlist"></div>`).join('')}</div>
      <h3>Liste de bans</h3><p class="muted">Proposés en premier quand c'est à toi de bannir.</p>
      <div class="pool" data-r="BANS"><span class="chips">${(feats.bans || []).map((c) => chip(c)).join('')}</span><input placeholder="Ajouter un champion" list="champlist"></div>
      <datalist id="champlist">${Object.entries(DDN.champs).sort((a, b) => a[1].n.localeCompare(b[1].n)).map(([id, c]) => `<option value="${esc(c.n)}" data-id="${esc(id)}">`).join('')}</datalist>
      ${inApp ? '' : '<p class="muted">Ces réglages s\'enregistrent dans ATMapp.</p>'}</section>`}
    ${inApp ? `<section class="card2 set"><h2>Application</h2><label class="row"><span><b>Démarrer avec Windows</b><small>ATMapp se lance dans la zone de notification (près de l'horloge), sans fenêtre.</small></span><input type="checkbox" class="sw" id="autoS"></label>
      <label class="row"><span><b>Continuer en arrière-plan</b><small>Désactivé : fermer la fenêtre ATMapp ferme tout (overlays compris). Activé : elle se range près de l'horloge et les overlays continuent.</small></span><input type="checkbox" class="sw" id="bgRun"${feats.background ? ' checked' : ''}></label>
      <div class="row"><span><b>Collector (collecte de données)</b><small>Un programme à part, qui télécharge en continu des parties de tous les rangs dans 4 régions pour la tierlist, les builds et les matchups. Lance-le avec Collector.bat ; ferme-le depuis son icône près de l'horloge. ATMapp marche avec ou sans lui.</small></span><b id="colState" class="muted">…</b></div>
      <label class="row"><span><b>Ouvrir « Partie en direct » au début de chaque partie</b><small>Les 10 joueurs (rang, forme, stats sur leur champion) s'affichent sur ton 2e écran dès que la partie commence, sans prendre la main sur le jeu.</small></span><input type="checkbox" class="sw" id="liveOpen"${feats.live_open === false ? '' : ' checked'}></label>
      <label class="row"><span><b>Ouvrir cachée</b><small>Au lancement, seule l'icône près de l'horloge apparaît.</small></span><input type="checkbox" class="sw" id="startHidden"${feats.start_hidden_ui ? ' checked' : ''}></label></section>` : ''}
    ${inApp ? `<section class="card2 set"><h2>Overlay</h2><label class="row"><span><b>Cacher l'overlay des captures et des streams</b><small>Décoche pour pouvoir faire des captures d'écran de l'overlay.</small></span><input type="checkbox" class="sw" id="prot"${prot ? ' checked' : ''}></label></section>` : ''}
    <section class="card2 set"><h2>À propos</h2><p class="muted">ATMapp${esc(status.version ? ', données du patch ' + status.version : '')}. ${publicSite ? '' : status.key ? 'Clé Riot trouvée. ' : 'Aucune clé Riot : lance cle-riot.bat. '}Les statistiques viennent de l'API Riot. ATMapp n'est pas affilié à Riot Games.</p></section>`;
  const f = $('#setMe');
  f.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(f); if (!id) return; const [n, t] = id.split('#'); meSet({ name: n.trim(), tag: t.trim(), region: f.region.value, auto: false }); $('#setMsg').textContent = 'Enregistré.'; });
  const rl = $('#relink');
  if (rl) rl.addEventListener('click', async () => { $('#setMsg').textContent = (await meFromClient()) ? 'Compte relu depuis le client.' : 'Client League introuvable : lance-le puis réessaie.'; settingsPage(); });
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
  if (cst) appCall('collect_status').then((c) => { cst.textContent = c && c.collector ? `En marche · ${nf(c.matches)} parties` : `Arrêté${c ? ' · ' + nf(c.matches) + ' parties' : ''}`; cst.className = c && c.collector ? 'win-t' : 'muted'; });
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
  if (location.hash.startsWith('#/champselect')) csDraw();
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
const STYLE = {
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
  if (!c) return `<div class="card2 csp anon"><span class="ph"></span><div><b>Allié${pos ? ' · ' + esc(ROLE_FR[pos] || '') : ''}</b><small>Pseudo masqué par le client · pas encore de champion</small></div></div>`;
  const id = c[0], d = dmgType(id), front = isFront(id);
  const style = Object.keys(STYLE_CH).find((k) => STYLE_CH[k].includes(id));
  const tc = tierCache['ranked|'] || tierCache['ranked|' + (typeof tlRank === 'string' ? tlRank : '')];
  const tl = (tc && tc.d && tc.d.champs) || [];
  const e = tl.find((t) => t.key === id && (!pos || t.role === pos)) || tl.find((t) => t.key === id);
  const tags = [d !== '?' ? `<span class="tg ${d === 'AP' ? 'info' : 'good'}">${d === 'mixte' ? 'Dégâts mixtes' : d}</span>` : '', front ? '<span class="tg warn">Solide</span>' : '', style ? `<span class="tg">${esc(STYLE[style][0])}</span>` : ''].join('');
  return `<div class="card2 csp anon">${champImg(id)}<div><b>${esc((DDN.champs[id] || {}).n || id)}</b>
      <small>${pos ? esc(ROLE_FR[pos] || '') + ' · ' : ''}pseudo masqué${e ? ` · ${nf(e.wr, 1)} % de victoires, tier ${esc(e.tier)}` : ''}</small><div class="tags">${tags}</div></div></div>`;
}
function draftAnalysis(allies, enemies, me, sugg) {
  const mine = compOf(allies.filter((c) => c !== me)), theirs = compOf(enemies);
  const needAP = mine.n >= 2 && mine.AP + mine.mixte === 0, needAD = mine.n >= 2 && mine.AD + mine.mixte === 0, needFront = mine.n >= 2 && mine.front === 0;
  const notes = [];
  if (needAP) notes.push(['warn', 'Ton équipe n\'a pas de dégâts magiques : un champion AP rendra l\'armure adverse inutile.']);
  if (needAD) notes.push(['warn', 'Ton équipe n\'a pas de dégâts physiques : un champion AD équilibrera.']);
  if (needFront) notes.push(['warn', 'Pas de frontline dans ton équipe : un champion solide pour encaisser et engager aidera.']);
  if (theirs.n >= 3 && theirs.AD >= theirs.n - 1) notes.push(['info', `Leur équipe frappe surtout en physique (${theirs.AD} AD) : l'armure sera très rentable.`]);
  if (theirs.n >= 3 && theirs.AP >= theirs.n - 1) notes.push(['info', `Leur équipe frappe surtout en magique (${theirs.AP} AP) : pense résistance magique.`]);
  if (theirs.front >= 2) notes.push(['info', `${theirs.front} champions solides en face : des dégâts en % de PV ou de la pénétration seront utiles.`]);
  const nm = (c) => esc((DDN.champs[c] || {}).n || c);
  const myStyle = styleOf(allies), theirStyle = styleOf(enemies);
  const want = myStyle || (theirStyle && Object.keys(STYLE_BEATS).find((k) => STYLE_BEATS[k].includes(theirStyle))); // style a renforcer, ou un style qui bat le leur
  if (myStyle && theirStyle && STYLE_BEATS[myStyle].includes(theirStyle)) notes.push(['good', `Votre ${STYLE[myStyle][0].toLowerCase()} est bien placé contre leur ${STYLE[theirStyle][0].toLowerCase()}.`]);
  if (myStyle && theirStyle && STYLE_BEATS[theirStyle].includes(myStyle)) notes.push(['warn', `Leur ${STYLE[theirStyle][0].toLowerCase()} a l'avantage sur votre ${STYLE[myStyle][0].toLowerCase()} : jouez sur vos points forts et évitez leur terrain.`]);
  const list = (sugg || []).map((x) => {
    let bonus = 0; const why = [];
    if (want && STYLE_CH[want].includes(x.champ)) { bonus += 1; why.push(['info', myStyle ? `Renforce votre ${STYLE[want][0].toLowerCase()}` : `Bon contre leur ${STYLE[theirStyle][0].toLowerCase()}`]); }
    const d = dmgType(x.champ);
    if (needAP && (d === 'AP' || d === 'mixte')) { bonus += 1.5; why.push(['good', 'Apporte des dégâts magiques']); }
    if (needAD && (d === 'AD' || d === 'mixte')) { bonus += 1.5; why.push(['good', 'Apporte des dégâts physiques']); }
    if (needFront && isFront(x.champ)) { bonus += 1.5; why.push(['good', 'Apporte une frontline']); }
    const vs = (x.vs || []).slice().sort((a, b) => b.d - a.d);
    vs.filter((v) => v.d >= 1.5).slice(0, 2).forEach((v) => why.push(['good', `Fort contre ${nm(v.foe)} (+${nf(v.d, 1)} %)`]));
    vs.filter((v) => v.d <= -1.5).slice(-1).forEach((v) => why.push(['bad', `Difficile contre ${nm(v.foe)} (${nf(v.d, 1)} %)`]));
    return Object.assign({}, x, { score2: (x.score || 0) + bonus, why });
  }).sort((a, b) => b.score2 - a.score2).slice(0, 6);
  const bar = (t) => `${t.AD} AD · ${t.AP} AP${t.mixte ? ` · ${t.mixte} mixte` : ''} · ${t.front} solide${t.front > 1 ? 's' : ''}`;
  return `<h3>Analyse de draft</h3>
    <div class="dr-comp"><div><small>Ton équipe</small><b>${mine.n ? bar(mine) : '–'}</b>${myStyle ? `<em>${STYLE[myStyle][0]}</em><small>${STYLE[myStyle][1]}</small>` : ''}</div>
      <div><small>En face</small><b>${theirs.n ? bar(theirs) : 'pas encore de pick'}</b>${theirStyle ? `<em>${STYLE[theirStyle][0]}</em><small>${STYLE[theirStyle][1]}</small>` : ''}</div></div>
    ${notes.length ? `<ul class="dr-notes">${notes.map(([c, t]) => `<li class="${c}">${t}</li>`).join('')}</ul>` : ''}
    <h3>Quoi prendre</h3>${list.length ? `<div class="dr-sug">${list.map((x) => `<div class="dr-s">${champImg(x.champ)}<div><b>${nm(x.champ)}</b> <small>${nf(x.wr, 1)} % de victoires</small>
      <div class="dr-why">${x.why.map(([c, t]) => `<span class="tg ${c}">${t}</span>`).join('') || '<span class="tg">Solide dans ce rôle</span>'}</div></div></div>`).join('')}</div>` : '<p class="muted">Dès que ton rôle est connu.</p>'}`;
}
function csDraw() {
  const el = $('#cs');
  if (!el) return;
  const s = csState;
  if (!s || !s.active) { el.innerHTML = '<div class="rec-empty card2"><b>Pas de sélection en cours</b><small>Cette page se remplit toute seule dès que tu entres en sélection des champions.</small></div>'; return; }
  const b = csDraft && csDraft.build;
  const pg = b && b.pages && b.pages[0];
  const flashD = ((csFeats || {}).flash || 'D') === 'D';
  const sp = b && b.spells && b.spells[0] ? b.spells[0].k.split('-').map(Number) : [];
  const spells = sp.includes(4) ? (flashD ? [4, sp.find((x) => x !== 4)] : [sp.find((x) => x !== 4), 4]) : sp;
  const items = b ? (b.items || []).slice(0, 7).map((x) => Number(x.k)) : [];
  const build = b ? `<div class="card2 csb"><div class="csb-h">${champImg(b.champ)}<div><b>${esc((DDN.champs[b.champ] || {}).n || b.champ)}</b><small>${nf(b.wr, 1)} % de victoires sur ${nf(b.g)} parties</small></div><button class="btn" id="csImp" type="button">Importer dans le client</button></div>
      <h3>Runes</h3>${pg ? `<div class="rp2-r">${runeImg(pg.perks[0], 'ks')}<div>${pg.perks.slice(1, 4).map((x) => runeImg(x)).join('')}</div>${runeImg(pg.sub, 'st')}<div>${pg.perks.slice(4, 6).map((x) => runeImg(x)).join('')}</div></div><div class="rp2-s">${pg.perks.slice(6, 9).map((x) => `<span>${esc(SHARD_FR[x] || x)}</span>`).join('')}<small class="muted">${nf(pg.pick, 1)} % des parties · ${nf(pg.wr, 1)} %</small></div>` : '<p class="muted">Page complète bientôt (collecte en cours).</p>'}
      <div class="csb-row"><div><h3>Sorts</h3><div class="scasts">${spells.map((k) => spellImg(k)).join('')}</div></div>
        <div><h3>Compétences</h3><div class="skx2">${(b.skills && b.skills[0] ? b.skills[0].k.split('') : []).map((k) => `<kbd>${k}</kbd>`).join('<i>›</i>')}</div></div></div>
      <h3>Objets</h3><div class="its big">${items.map((x) => itemImg(x)).join('')}</div><p class="imp-msg">${esc(csMsg)}</p></div>`
    : `<div class="card2 csb"><b>Choisis ton champion</b><p class="muted">Le build complet (runes, sorts, objets) s'affiche ici, prêt à être importé.</p></div>`;
  const dp = csDraft && csDraft.draft;
  const side = `<div class="card2 css">${dp ? `<h3>Draft</h3><div class="dpb"><b class="${dp.p >= 50 ? 'win-t' : 'loss-t'}">${nf(dp.p, 1)} %</b><small>de victoire estimée pour ton équipe</small></div>` : ''}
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
      <small>${pr.tier ? esc(rankShort(pr.tier, pr.div)) + (pr.lp != null ? ' · ' + nf(pr.lp) + ' LP' : '') : pr.loading ? 'chargement…' : 'non classé'}</small></div>
      ${pr.n ? `<span class="csw"><b class="${pr.wr >= 50 ? 'win-t' : 'loss-t'}">${pr.wr} %</b><small>${pr.n} parties · KDA ${nf(pr.kda, 2)}</small></span>` : ''}</div>`;
  }).join('');
  el.innerHTML = s.phase === 'LOADING' ? `<h2 class="sec-h">Écran de chargement</h2><div class="cspl">${cards}</div>` : `<div class="cs-g">${build}${side}</div><h2 class="sec-h">Ton équipe</h2><div class="cspl">${cards}</div>`;
  const ib = $('#csImp');
  if (ib) ib.addEventListener('click', async () => {
    ib.disabled = true; csMsg = 'Import en cours…'; 
    const ch = DDN.champs[b.champ] || {};
    const r = await appCall('import_build', { champKey: ch.k || 0, champName: ch.n || b.champ, page: pg || null, spells: spells.length === 2 ? spells : null, blocks: [{ type: `Build ATMapp (${nf(b.wr, 1)} %)`, items: items.map((id) => ({ id: String(id), count: 1 })) }, { type: 'Consommables', items: [{ id: '2003', count: 1 }, { id: '2055', count: 1 }] }] });
    csMsg = r ? Object.entries(r).map(([k, ok]) => `${{ runes: 'Runes', spells: 'Sorts', items: 'Objets' }[k]} ${ok ? '✓' : '✗'}`).join(' · ') : 'Client League introuvable';
    csDraw();
  });
}
let csFeats = null;
async function champSelectPage() {
  document.title = 'Sélection | ATMapp';
  await ddNames();
  // winrates des champions pour les allies anonymes (tierlist en cache)
  tierData('ranked').then(() => { if (location.hash.startsWith('#/champselect') && typeof csDraw === 'function') csDraw(); }).catch(() => {});
  const p = inApp ? await appCall('overlay_prefs') : null;
  csFeats = (p && p.features) || {};
  view.innerHTML = `<div class="page-h"><h1>Sélection des champions</h1>${inApp ? `<label class="rec-sw"><input type="checkbox" class="sw" id="csFocus"${csFeats.cs_focus ? ' checked' : ''}><span>Ouvrir cette page au début de chaque sélection</span></label>` : ''}</div>
    ${tauriListen ? '' : '<p class="note-app">Cette page vit dans ATMapp : elle lit la sélection depuis le client League.</p>'}<div id="cs"></div>`;
  const cf = $('#csFocus');
  if (cf) cf.addEventListener('change', () => appCall('set_feature', { key: 'cs_focus', on: cf.checked }));
  csDraw();
}
if (tauriListen) {
  tauriListen('lobby-state', (e) => { csState = e.payload; if (!csState || !csState.active) { csList = []; csDraft = null; csKey = ''; csMsg = ''; } csRefresh(); if (location.hash.startsWith('#/champselect')) csDraw(); });
  tauriListen('lobby', (e) => { csList = e.payload || []; if (location.hash.startsWith('#/champselect')) csDraw(); });
  tauriListen('goto', (e) => { if (typeof e.payload === 'string') go(e.payload); });
}

// ---------------------------------------------------------------- recherche globale (joueurs + champions + pros)
function globalExtras(q) {
  const f = (x) => x.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/[^a-z0-9]/g, '');
  const k = f(q);
  if (!k) return [];
  const champs = DDN ? Object.entries(DDN.champs).filter(([id, c]) => f(c.n).startsWith(k) || f(id).startsWith(k)).slice(0, 3).map(([id, c]) => ({ kind: 'champ', id, name: c.n })) : [];
  const pros = [];
  if (prosCache) prosCache.leagues.forEach((l) => l.teams.forEach((t) => { if (f(t.name).startsWith(k) || f(t.short || '') === k) pros.push({ kind: 'pro', name: t.name, team: l.key, league: l.key, role: 'équipe' }); t.players.forEach((p) => { if (f(p.id).startsWith(k)) pros.push({ kind: 'pro', name: p.id, team: `${t.name} · ${l.key}`, league: l.key, role: p.role }); }); }));
  return champs.concat(pros.slice(0, 3));
}

// ---------------------------------------------------------------- barre latérale, raccourcis
function sideActive() {
  const h = location.hash || (location.pathname.length > 1 ? '#' + location.pathname : '#/');
  document.querySelectorAll('.side a[data-nav]').forEach((a) => {
    const k = a.dataset.nav;
    a.classList.toggle('on', k === 'dash' ? (h === '#/' || h === '' || h.startsWith('#/game')) : h.startsWith('#/' + k));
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
  if (ts) { ts.dataset.global = '1'; ts.placeholder = 'Joueur#TAG, champion, équipe, pro…'; }
  ddNames();
  api('/api/pros').then((d) => { prosCache = d; }).catch(() => {});
  if (inApp) {
    document.body.classList.add('in-app');
    meFromClient().then((ok) => { if (ok && (location.hash === '' || location.hash === '#/')) route(); });
    setInterval(meFromClient, 60000);
  }
})();


// ---------------------------------------------------------------- recherche multiple (salon, équipe Clash)
// Colle les messages du salon (« Pseudo#TAG a rejoint le salon ») ou une liste de Riot ID.
async function multiPage(reg, list) {
  document.title = 'Recherche multiple : analyse ton salon | ATMapp';
  const ids = (list || '').split('|').filter(Boolean);
  view.innerHTML = `<div class="page-h"><h1>Recherche multiple</h1><p class="muted">Colle les messages du salon (« Pseudo#TAG a rejoint le salon ») ou des Riot ID séparés par des virgules. Jusqu'à 10 joueurs.</p></div>
    <form class="multi-f card2" id="mf"><textarea name="t" rows="4" placeholder="Pseudo#EUW a rejoint le salon&#10;Autre joueur#1234 a rejoint le salon">${esc(ids.join('\n'))}</textarea>
      <div><select name="region" aria-label="Serveur">${regionOptions()}</select><button class="btn" type="submit">Analyser</button></div></form>
    <div class="multi-g" id="mg"></div>`;
  const f = $('#mf');
  f.region.value = REG[reg] ? reg : region;
  f.addEventListener('submit', (e) => {
    e.preventDefault();
    const found = [...f.t.value.matchAll(/([^\n,#]{2,16}?)\s*#\s*([\p{L}\p{N}]{2,5})/gu)].map((m) => `${m[1].replace(/^[\s:>-]+/, '').trim()}#${m[2]}`);
    const uniq = [...new Set(found)].slice(0, 10);
    if (!uniq.length) { $('#mg').innerHTML = '<p class="muted">Aucun Riot ID trouvé. Il faut le pseudo et le #tag.</p>'; return; }
    go(`#/multi/${f.region.value}/${uniq.map(encodeURIComponent).join('|')}`);
  });
  if (!ids.length) return;
  const g = $('#mg');
  g.innerHTML = ids.map((id, i) => `<div class="card2 mc" id="mc${i}"><b>${esc(id.split('#')[0])}<small class="muted">#${esc(id.split('#')[1] || '')}</small></b><p class="muted">Chargement…</p></div>`).join('');
  const one = async (id, i) => {
    const box = $(`#mc${i}`);
    let h;
    try { h = await api(`/api/profile?region=${reg}&id=${encodeURIComponent(id)}&count=10&head=1`); } catch (e) { if (box) box.innerHTML = `<b>${esc(id)}</b><p class="muted">${esc(e.message)}</p>`; return; }
    if (!box) return;
    const solo = (h.ranks || []).find((r) => r.queue === 'Solo/Duo');
    const link = `#/p/${reg}/${idPath(id)}`;
    box.innerHTML = `<a class="mc-h" href="${link}"><img src="${img('profileicon', h.icon)}" alt=""><b>${esc(h.name)}<small class="muted">#${esc(h.tag)}</small></b></a>
      <div class="mc-r">${solo ? `${rankImg(solo.tier)}<div><b>${esc(rankTxt(solo))}</b><small class="muted">${nf(solo.w)} V ${nf(solo.l)} D, ${Math.round(solo.w / Math.max(1, solo.w + solo.l) * 100)} %</small></div>` : '<div><b>Non classé</b><small class="muted">en Solo/Duo</small></div>'}</div>
      <div class="mc-m">${(h.mastery || []).slice(0, 4).map((m) => `<span title="${esc(m.name || '')} : ${nf(m.points)} points">${champImg(m.champ)}</span>`).join('')}</div>
      <div class="mc-f"><p class="muted">Dernières parties…</p></div>`;
    let c; try { c = await api(`/api/pcard?region=${reg}&puuid=${encodeURIComponent(h.puuid)}`); } catch (e) { c = null; }
    const fb = box.querySelector('.mc-f');
    if (!fb) return;
    if (!c || !c.n) { fb.innerHTML = '<p class="muted">Pas de partie classée récente.</p>'; return; }
    fb.innerHTML = `<div class="lv-dots" title="${c.form.length} dernières classées, la plus récente à gauche">${c.form.map((w) => `<i class="${w ? 'w' : 'l'}"></i>`).join('')}</div>
      <small class="muted">${Math.round(c.w / c.n * 100)} % sur ses ${c.n} dernières${c.role ? ' · ' + (ROLE_FR[c.role] || '') : ''}<br>KDA ${nf((c.kda[0] + c.kda[2]) / Math.max(1, c.kda[1]), 2)}</small>
      <div class="tags">${c.tags.map((t) => `<span class="tg ${t.c}">${esc(t.t)}</span>`).join('')}</div>`;
  };
  for (let i = 0; i < ids.length; i += 2) await Promise.all([one(ids[i], i), ids[i + 1] ? one(ids[i + 1], i + 1) : null]);
}


// ---------------------------------------------------------------- conditions d'utilisation et confidentialite
const LEGAL_DATE = '12 décembre 2026';
function legalPage(kind) {
  const tos = kind === 'conditions';
  document.title = (tos ? "Conditions d'utilisation" : 'Politique de confidentialité') + ' | ATMapp';
  const sec = (t, ps) => `<h2>${t}</h2>${ps.map((p) => `<p>${p}</p>`).join('')}`;
  const body = tos ? [
    sec('Le service', ["ATMapp est un site et une application gratuits de statistiques pour League of Legends : profils de joueurs, historique des parties, tierlist, builds, matchups et overlay en jeu.", "L'accès est gratuit. Aucune fonction n'est payante et le site ne propose ni pari ni jeu d'argent."]),
    sec('Données de jeu', ["Les statistiques viennent de l'API officielle de Riot Games et des fichiers Data Dragon. Elles sont calculées automatiquement et peuvent contenir des erreurs ou des retards.", "Les joueurs dont le profil est masqué par le jeu (mode streamer, pseudos cachés en sélection des champions) ne sont ni identifiés ni analysés."]),
    sec('Règles de jeu', ["L'overlay en jeu n'affiche que des informations déjà disponibles pour le joueur : il ne suit pas les temps de recharge adverses, n'envoie pas d'alertes qui dictent une action et ne modifie pas le jeu.", "ATMapp ne lit que les interfaces publiées par Riot (API Riot, API du client et API Live Client Data)."]),
    sec('Utilisation', ["Tu t'engages à ne pas surcharger le service (requêtes automatisées en masse), à ne pas tenter de contourner ses protections et à ne pas l'utiliser pour harceler un joueur.", "Le service peut évoluer, être interrompu ou supprimer des fonctions à tout moment, notamment pour rester conforme aux règles de Riot Games."]),
    sec('Contact', ["Une question, un bug ou une demande : <a href=\"mailto:gamedatalabs@gmail.com\">gamedatalabs@gmail.com</a>."]),
    sec('Responsabilité', ["ATMapp est fourni tel quel. Nous ne garantissons pas l'exactitude des statistiques ni la disponibilité du service, et ne sommes pas responsables des décisions prises à partir de ces informations."]),
    sec('Riot Games', ["ATMapp n'est ni approuvé ni soutenu par Riot Games et ne reflète pas l'avis de Riot Games ni de quiconque participe officiellement à la production ou à la gestion de ses propriétés. Riot Games et toutes les propriétés associées sont des marques commerciales ou déposées de Riot Games, Inc."]),
  ] : [
    sec("Ce que nous traitons", ["Les données publiques de parties League of Legends fournies par l'API Riot Games : Riot ID, rang, parties classées, champions joués et statistiques de jeu.", "Les Riot ID que tu recherches, pour afficher les profils et accélérer les prochaines recherches.", "Des journaux techniques du serveur (adresse IP, page demandée, date), gardés au plus 30 jours pour la sécurité et le bon fonctionnement."]),
    sec('Ce que nous ne faisons pas', ["Pas de compte à créer, pas de mot de passe, pas de publicité ciblée, pas de revente de données.", "Pas de cookie de suivi : seuls tes réglages (serveur choisi, compte relié, préférences d'affichage) sont gardés dans le stockage local de ton navigateur ou de l'application.", "Les joueurs masqués par le jeu ne sont ni identifiés ni analysés."]),
    sec('Application pour Windows', ["L'application lit le client League et la partie en cours sur ton PC (API publiées par Riot) pour afficher la sélection des champions et l'overlay. Ces données restent sur ton ordinateur.", "Les enregistrements vidéo de tes parties, s'ils sont activés, sont gardés uniquement sur ton PC."]),
    sec('Tes droits', ["Tu peux demander la suppression des données liées à ton Riot ID (profil mis en cache, historique de recherche) en écrivant à <a href=\"mailto:gamedatalabs@gmail.com\">gamedatalabs@gmail.com</a>. Les données redeviennent visibles si quelqu'un recherche à nouveau ton profil, puisqu'elles sont publiques chez Riot Games."]),
    sec('Contact', ["Pour toute question sur tes données : <a href=\"mailto:gamedatalabs@gmail.com\">gamedatalabs@gmail.com</a>."]),
  ];
  view.innerHTML = `<article class="legal"><h1>${tos ? "Conditions d'utilisation" : 'Politique de confidentialité'}</h1><p class="muted">Dernière mise à jour : ${LEGAL_DATE}</p>${body.join('')}
    <p class="muted"><a href="#/${tos ? 'confidentialite' : 'conditions'}">${tos ? 'Politique de confidentialité' : "Conditions d'utilisation"}</a></p></article>`;
}
