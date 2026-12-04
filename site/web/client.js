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
  if (!tauriInvoke) return null; try { return await tauriInvoke(cmd, args || {}); } catch (e) { return null; }
}

// ---------------------------------------------------------------- ton compte
const ME_KEY = 'atm-me';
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
async function ddNames() { if (!DDN) { try { DDN = await api('/api/dd'); } catch (e) { DDN = { items: {}, runes: {}, spells: {}, champs: {} }; } } return DDN; }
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
function spark(vals, good = true) {
  const v = vals.filter((x) => x != null);
  if (v.length < 2) return '';
  const W = 120, H = 34, mn = Math.min(...v), mx = Math.max(...v), r = mx - mn || 1;
  const pts = v.map((x, i) => `${((i / (v.length - 1)) * W).toFixed(1)},${(H - 3 - ((x - mn) / r) * (H - 6)).toFixed(1)}`).join(' ');
  return `<svg class="spk ${good ? 'up' : 'down'}" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none"><polyline points="${pts}"/></svg>`;
}
const STAT_TILES = [
  ['KDA', (g) => (g.k + g.a) / Math.max(1, g.d), 2],
  ['Score ATM', (g) => g.score, 1],
  ['KP', (g) => g.kp, 0, ' %'],
  ['CS/min', (g) => g.csm, 1],
  ['Dégâts/min', (g) => g.dmg / g.mins, 0],
  ['Part des dégâts', (g) => g.dshare, 0, ' %'],
  ['Or à 15 min', (g) => g.gd15, 0, '', true],
  ['Solo kills', (g) => g.solo, 1],
];
async function dashboard() {
  const m = meGet();
  if (!m) return welcome();
  document.title = 'ATM · Tableau de bord';
  view.innerHTML = `<div class="dash-wait"><div class="loading"><h2>${esc(m.name)}</h2><p>Chargement de tes 20 dernières parties…</p><div class="bar"><i></i></div></div></div>`;
  let d;
  try { d = await api(`/api/profile?region=${m.region}&id=${encodeURIComponent(m.name + '#' + m.tag)}&mode=all`); } catch (e) { problem('Tableau de bord indisponible', e.message, false); return; }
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
    return `<div class="tile"><div><small>${lab}</small><b>${signed ? sg(avgAll, dec) : nf(avgAll, dec)}${unit}</b>
      <em class="${good ? 'up' : 'down'}">${good ? '▲' : '▼'} ${sg(delta, dec)}</em></div>${spark(vals, good)}</div>`;
  }).join('');
  const byChamp = {};
  games.forEach((g) => { const c = (byChamp[g.champ] = byChamp[g.champ] || { champ: g.champ, name: g.champ_name, g: 0, w: 0, k: 0, d: 0, a: 0 }); c.g++; c.w += g.win ? 1 : 0; c.k += g.k; c.d += g.d; c.a += g.a; });
  const topC = Object.values(byChamp).sort((a, b) => b.g - a.g).slice(0, 3);
  const byRole = {};
  games.filter((g) => g.pos).forEach((g) => { const r = (byRole[g.pos] = byRole[g.pos] || { g: 0, w: 0 }); r.g++; r.w += g.win ? 1 : 0; });
  view.innerHTML = `<div class="dash"><div class="dash-main">
    <section class="dash-hero card2"><div class="dh-id"><div class="avatar"><img src="${img('profileicon', d.icon)}" alt=""><span>${nf(d.level)}</span></div>
      <div><h1>${esc(d.name)}<small>#${esc(d.tag)}</small></h1><p class="muted">${REG[d.region] || d.region} · ${games.length} dernières parties · tendance sur les 5 dernières</p></div>
      <button class="btn ghost" id="dfresh" type="button">Actualiser</button></div>
      <div class="tiles">${tiles}</div></section>
    <section class="card2 dash-champs"><h2>Performance par champion</h2><div class="pc">${topC.map((c) => `<div>${champImg(c.champ)}<b>${esc(c.name)}</b><small>${c.w} V – ${c.g - c.w} D · ${Math.round(c.w / c.g * 100)} %</small><small class="muted">${nf(c.k / c.g, 1)} / ${nf(c.d / c.g, 1)} / ${nf(c.a / c.g, 1)}</small></div>`).join('')}</div>
      <div class="roles">${['TOP', 'JUNGLE', 'MIDDLE', 'BOTTOM', 'UTILITY'].map((r) => { const x = byRole[r]; return `<div class="${x ? '' : 'off'}">${roleIcon(r)}<b>${x ? Math.round(x.w / x.g * 100) + ' %' : '–'}</b><small>${x ? x.g + ' parties' : ''}</small></div>`; }).join('')}</div></section>
    <section class="card2 dash-links"><a href="#/live/local"><b>Ma partie en direct</b><small>lue depuis le client League de ce PC</small></a><a href="#/tierlist"><b>Tierlist & Builds</b><small>patch ${esc(status.version || '')}</small></a><a href="#/overlays"><b>Overlays</b><small>ce qui s'affiche en jeu</small></a></section></div>
    <aside class="dash-side">
      <div class="card2 rankc">${solo ? `${rankImg(solo.tier)}<div><small>Solo/Duo</small><b>${esc(rankShort(solo.tier, solo.div))}</b><span>${nf(solo.lp)} LP · ${nf(solo.w)} V ${nf(solo.l)} D (${Math.round(solo.w / Math.max(1, solo.w + solo.l) * 100)} %)</span></div>` : '<div><small>Solo/Duo</small><b>Non classé</b></div>'}</div>
      <div class="card2 glist">${games.map((g, i) => `<a class="gl ${g.win ? 'w' : 'l'}" href="#/game/${d.region}/${g.id}/${d.puuid}" style="--i:${i}">
        ${champImg(g.champ)}<div class="gl-m"><b>${esc(QUEUE_FR[g.queue] || 'Partie')}</b><small>${mmss(g.mins * 60)} · ${ago(g.ts)}</small></div>
        <div class="gl-k"><b>${g.k} / <r>${g.d}</r> / ${g.a}</b><small>KDA ${nf((g.k + g.a) / Math.max(1, g.d), 1)}</small></div>
        <div class="gl-s">${g.mvp ? '<span class="plc mvp">MVP</span>' : g.ace ? '<span class="plc ace">ACE</span>' : ''}${ring(g.score)}</div></a>`).join('')}</div>
    </aside>
  </div>`;
  banner($('.dash-hero'), topC[0] && topC[0].champ);
  $('#dfresh').addEventListener('click', async (e) => { e.target.disabled = true; e.target.textContent = 'Recherche…'; try { await api(`/api/profile?region=${m.region}&id=${encodeURIComponent(m.name + '#' + m.tag)}&mode=all&fresh=1`); } catch (err) { /* ignore */ } dashboard(); });
  // detail des 3 dernieres parties prepare en arriere-plan : le clic s'ouvre tout de suite
  games.slice(0, 3).forEach((g) => prefetchGame(d.region, g.id));
}
function welcome() {
  document.title = 'ATM';
  view.innerHTML = `<section class="hero"><h1>ATM</h1>
    <p class="hero-sub">${inApp ? 'Lance le client League pour relier ton compte automatiquement, ou écris ton Riot ID :' : 'Écris ton Riot ID pour avoir ton tableau de bord :'}</p>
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
async function gamePage(reg, id, puuid, tab) {
  document.title = 'ATM · Partie';
  if (!gameCache[id]) view.innerHTML = `<div class="loading"><h2>Partie</h2><p>Chargement du détail (tableau des scores, achats, compétences)…</p><div class="bar"><i></i></div></div>`;
  let g;
  try { [g] = await Promise.all([prefetchGame(reg, id), ddNames()]); } catch (e) { problem('Partie indisponible', e.message, false); return; }
  const me = g.players.find((p) => p.puuid === puuid) || g.players[0];
  const myTeam = g.teams.find((t) => t.id === me.team) || {};
  const base = `#/game/${reg}/${id}/${puuid}`;
  const TABS = [['scores', 'Tableau des scores'], ['loadout', 'Loadout'], ['details', 'Détails'], ['runes', 'Runes']];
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
  ['Note', [['Score ATM /100', 'score', 'max'], ['Place', 'place', 'min']]],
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
  document.title = 'ATM · Classements';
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
    <p class="muted">Les pseudos viennent de l'annuaire d'ATM ; ceux des 25 premiers sont cherchés chez Riot (la clé limite le nombre de requêtes).</p>`;
}

// ---------------------------------------------------------------- regarder (parties en cours du haut du classement)
async function watchPage(reg) {
  reg = REG[reg] ? reg : region;
  document.title = 'ATM · Regarder';
  view.innerHTML = `<div class="page-h"><h1>Regarder</h1><p class="muted">Les parties en cours des 20 meilleurs joueurs du serveur.</p>
    <select id="wreg" aria-label="Serveur">${Object.keys(REG).map((r) => `<option value="${r}"${r === reg ? ' selected' : ''}>${REG[r]}</option>`).join('')}</select>
    <button class="btn ghost" id="wre" type="button">Actualiser</button></div><div id="wl"><div class="loading"><p>Recherche des parties en cours…</p><div class="bar"><i></i></div></div></div>`;
  $('#wreg').addEventListener('change', (e) => go(`#/watch/${e.target.value}`));
  $('#wre').addEventListener('click', () => watchPage(reg));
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
      <div class="wg-a">${inApp ? `<button class="btn" type="button" data-pu="${esc(star.puuid)}" data-n="${esc(star.name + '#' + star.tag)}">Regarder</button>` : '<small class="muted">« Regarder » marche dans ATM App</small>'}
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
  document.title = 'ATM · Pros';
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
      ${t.players.map((p) => `<div class="pl2" data-q="${esc((t.name + ' ' + p.id + ' ' + (p.real || '')).toLowerCase())}">${ROLE_OF[p.role] ? roleIcon(ROLE_OF[p.role]) : `<span class="coach">${esc(p.role || '')}</span>`}
        <div><b>${esc(p.id)}</b><small>${esc(p.real || '')}${p.country ? ' · ' + esc(p.country) : ''}</small></div><div class="accs">${(p.accounts || []).slice(0, 3).map(acc).join('')}</div></div>`).join('')}</section>`).join('')}</div>
    <p class="muted">Mis à jour ${d.updated ? ago(d.updated * 1000) : ''}. Les comptes viennent de Leaguepedia et peuvent dater.</p>`;
  $('#pq').addEventListener('input', (e) => {
    const q = e.target.value.trim().toLowerCase();
    view.querySelectorAll('.team2').forEach((t) => { let any = false; t.querySelectorAll('.pl2').forEach((r) => { const ok = !q || r.dataset.q.includes(q); r.style.display = ok ? '' : 'none'; any = any || ok; }); t.style.display = any ? '' : 'none'; });
  });
}

// ---------------------------------------------------------------- data studio (stats globales de la collecte)
async function studioPage() {
  document.title = 'ATM · Data Studio';
  view.innerHTML = `<div class="page-h"><h1>Data Studio</h1><p class="muted" id="dsSub"></p></div><div id="ds"><div class="loading"><div class="bar"><i></i></div></div></div>`;
  let d;
  try { [d] = await Promise.all([api('/api/studio'), ddNames()]); } catch (e) { $('#ds').innerHTML = `<div class="problem"><p>${esc(e.message)}</p></div>`; return; }
  $('#dsSub').textContent = `${nf(d.matches)} parties classées Diamant II+ collectées · patch ${d.patch || '?'} · ${d.champions} champions`;
  const bar = (v, max) => `<i class="dsb"><b style="width:${Math.round(v / max * 100)}%"></b></i>`;
  const wr = (w) => `<em class="${w >= 50 ? 'win-t' : 'loss-t'}">${nf(w, 1)} %</em>`;
  const block = (title, rows, icon, label, unit = 'des joueurs') => {
    if (!rows || !rows.length) return '';
    const mx = Math.max(...rows.map((r) => r.pr));
    return `<section class="card2 ds-b"><h2>${title}</h2><div class="dsr-h"><span></span><small>Nom</small><small class="pop">Popularité (${unit})</small><small>Victoires</small></div>${rows.map((r) => `<div class="dsr">${icon(r)}<span class="n">${label(r)}</span>${bar(r.pr, mx)}<span class="v">${nf(r.pr, 1)} %</span>${wr(r.wr)}</div>`).join('')}</section>`;
  };
  const spl = (k) => k.split('-').map((x) => spellImg(Number(x))).join('');
  const SPF = { Flash: 'Saut éclair', Dot: 'Embrasement', Smite: 'Châtiment', Teleport: 'Téléportation', Heal: 'Soins', Exhaust: 'Fatigue', Barrier: 'Barrière', Haste: 'Fantôme', Boost: 'Purge', Mana: 'Clarté', Snowball: 'Boule de neige' };
  const spn = (k) => k.split('-').map((x) => { const n = (DDN.spells[x] || '').replace('Summoner', ''); return SPF[n] || n || x; }).join(' + ');
  const cname = (id) => esc((DDN.champs[id] || {}).n || id);
  const ROLE_N = { TOP: 'Top', JUNGLE: 'Jungle', MIDDLE: 'Mid', BOTTOM: 'ADC', UTILITY: 'Support' };
  const rtot = d.roles.reduce((n, r) => n + r.n, 0) || 1;
  $('#ds').innerHTML = `<div class="ds-grid">
    ${block('Champions les plus joués', d.picked, (r) => champImg(r.id), (r) => cname(r.id), 'des parties')}
    ${block('Meilleurs taux de victoire', d.best, (r) => champImg(r.id), (r) => cname(r.id), 'des parties')}
    ${block('Pires taux de victoire', d.worst, (r) => champImg(r.id), (r) => cname(r.id), 'des parties')}
    ${block('Runes principales', d.keystones, (r) => runeImg(Number(r.id)), (r) => esc(DDN.runes[r.id] || r.id))}
    ${block('Arbres secondaires', d.styles, (r) => runeImg(Number(r.id)), (r) => esc(DDN.runes[r.id] || r.id))}
    ${block('Sorts d\'invocateur', d.spells, (r) => `<span class="sp2i">${spl(r.id)}</span>`, (r) => esc(spn(r.id)))}
    ${block('Objets les plus construits', d.items, (r) => itemImg(Number(r.id)), (r) => esc(DDN.items[r.id] || r.id))}
    ${block('Ordre de montée des compétences', d.skills, (r) => `<span class="skx">${r.id.split('').map((k) => `<kbd>${k}</kbd>`).join('')}</span>`, (r) => esc(r.id.split('').join(' › ')))}
  </div><p class="muted">Calculé sur les parties collectées par ATM App (ta clé Riot) : plus la collecte tourne, plus c'est précis.</p>`;
}

// ---------------------------------------------------------------- matchups (face-a-face de deux champions)
async function matchupsPage(a, b) {
  document.title = 'ATM · Matchups';
  await ddNames();
  const opts = Object.entries(DDN.champs).sort((x, y) => x[1].n.localeCompare(y[1].n)).map(([id, c]) => `<option value="${esc(id)}"${id.toLowerCase() === (a || '').toLowerCase() ? ' selected' : ''}>${esc(c.n)}</option>`).join('');
  const optsB = opts.replace(' selected', '').replace(`value="${esc(b || '')}"`, `value="${esc(b || '')}" selected`);
  view.innerHTML = `<div class="page-h"><h1>Matchups</h1><p class="muted">Choisis deux champions : leur face-à-face dans la même voie, sur les parties collectées.</p></div>
    <div class="mu-pick card2"><select id="muA" aria-label="Ton champion"><option value="">Ton champion</option>${opts}</select><b>VS</b><select id="muB" aria-label="Adversaire"><option value="">Adversaire</option>${optsB}</select></div><div id="mu"></div>`;
  const ch = () => { const x = $('#muA').value, y = $('#muB').value; if (x && y) go(`#/matchups/${x}/${y}`); };
  $('#muA').addEventListener('change', ch); $('#muB').addEventListener('change', ch);
  if (!a || !b) return;
  let m, ca, cb;
  try { [m, ca, cb] = await Promise.all([api(`/api/matchup?a=${a}&b=${b}`), api(`/api/champion?key=${a}`).catch(() => null), api(`/api/champion?key=${b}`).catch(() => null)]); } catch (e) { $('#mu').innerHTML = `<div class="problem"><p>${esc(e.message)}</p></div>`; return; }
  if (!m) { $('#mu').innerHTML = '<div class="problem"><p>Champion inconnu.</p></div>'; return; }
  const side = (c, k, w) => `<div class="card2 mu-s">${champImg(k)}<b>${esc((DDN.champs[k] || {}).n || k)}</b><small>${nf(w, 1)} % de victoires toutes parties</small>
    ${c ? `<div class="mu-b">${((c.runes && c.runes.keystones) || []).slice(0, 1).map((r) => runeImg(r.id, 'big')).join('')}${((c.items && c.items.core) || []).slice(0, 5).map((it) => itemImg(it.id)).join('')}</div><a class="btn ghost" href="#/champion/${k}/ranked">Build complet</a>` : ''}</div>`;
  $('#mu').innerHTML = `<div class="mu-g">${side(ca, m.a, m.wrA)}
    <div class="card2 mu-c">${m.g ? `${ring(Math.round(m.wr))}<b class="${m.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(m.wr, 1)} %</b><small>de victoires pour ${esc((DDN.champs[m.a] || {}).n || m.a)}</small><small>sur ${nf(m.g)} parties face à face (patch ${esc(m.patch || '')})</small>${m.g < 30 ? '<small class="muted">Peu de parties : à prendre avec prudence.</small>' : ''}` : '<small>Aucune partie collectée avec ce face-à-face.</small>'}</div>
    ${side(cb, m.b, m.wrB)}</div>`;
}

// ---------------------------------------------------------------- enregistrements (videos des parties + moments forts)
const MODE_FR = { CLASSIC: 'Faille de l\'invocateur', ARAM: 'ARAM', CHERRY: 'Arena', SWIFTPLAY: 'Partie rapide', URF: 'URF', KIWI: 'ARAM Mayhem' };
const MARK_FR = { kill: 'Kill', death: 'Mort', assist: 'Assist', multi: 'Multi-kill', obj: 'Objectif' };
async function recordingsPage(sel) {
  document.title = 'ATM · Enregistrements';
  const info = inApp ? await appCall('rec_info') : null;
  const p = inApp ? await appCall('overlay_prefs') : null;
  const on = !!(p && p.features && p.features.record === true);
  view.innerHTML = `<div class="page-h"><h1>Enregistrements</h1>
    ${inApp ? `<label class="rec-sw"><input type="checkbox" class="sw" id="recOn"${on ? ' checked' : ''}><span>${on ? 'Enregistrement automatique activé' : 'Enregistrement désactivé'}</span></label>
      <div class="acts"><button class="btn ghost" id="recDir" type="button">Ouvrir le dossier</button></div>` : ''}</div>
    ${inApp && info && !info.ffmpeg ? '<p class="note-app">Pour enregistrer, ATM utilise FFmpeg (gratuit). Lance <b>installer-ffmpeg.bat</b> dans le dossier ATM App, puis relance ATM.</p>' : ''}
    ${inApp ? '<p class="muted">Tes parties sont filmées en arrière-plan par la carte graphique (presque rien pour le processeur). Tout reste sur ton PC, dans Vidéos\\ATM.</p>' : ''}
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
  document.title = 'ATM · Collections';
  tab = tab === 'wards' ? 'wards' : 'skins';
  view.innerHTML = `<div class="page-h"><h1>Collections</h1><div class="seg">${[['skins', 'Skins'], ['wards', 'Balises']].map(([k, l]) => `<a href="#/collections/${k}" class="${k === tab ? 'on' : ''}">${l}</a>`).join('')}</div></div><div id="col"><div class="loading"><p>Lecture de ta collection dans le client League…</p><div class="bar"><i></i></div></div></div>`;
  if (!inApp) { $('#col').innerHTML = '<p class="note-app">Ta collection se lit dans le client League : ouvre cette page depuis ATM App.</p>'; return; }
  const c = await appCall('collection');
  if (!c) { $('#col').innerHTML = '<div class="problem"><h2>Client League introuvable</h2><p>Lance le client League puis actualise.</p></div>'; return; }
  const CD = 'https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default';
  if (tab === 'wards') {
    const own = c.wards.filter((w) => w.owned).length;
    $('#col').innerHTML = `<p class="muted">${own} balises sur ${c.wards.length}.</p><div class="wards">${c.wards.map((w) => `<div class="ward${w.owned ? '' : ' no'}"><img src="${CD}/assets/wardskins/wardskin_${w.id}.png" alt="" loading="lazy" onerror="this.style.visibility='hidden'"><small>${esc(w.name)}</small></div>`).join('')}</div>`;
    return;
  }
  const all = c.champs.flatMap((ch) => ch.skins.map((k) => Object.assign({ champ: ch.name, cid: ch.id }, k)));
  const own = all.filter((k) => k.owned).length;
  const draw = (filter, q) => {
    const list = all.filter((k) => (filter === 'all' || (filter === 'own') === k.owned) && (!q || (k.name + ' ' + k.champ).toLowerCase().includes(q)));
    $('#skins').innerHTML = list.slice(0, 400).map((k) => `<div class="skin${k.owned ? '' : ' no'}"><img src="${CD}/v1/champion-tiles/${k.cid}/${k.id}.jpg" alt="" loading="lazy"><small>${esc(k.name)}</small></div>`).join('') + (list.length > 400 ? `<p class="muted">… et ${list.length - 400} autres (affine la recherche).</p>` : '');
  };
  $('#col').innerHTML = `<div class="colbar"><b>${own}</b> skins possédés sur ${all.length} (${Math.round(own / Math.max(1, all.length) * 100)} %)
    <span class="seg" id="cf"><a data-f="own" class="on" href="javascript:void 0">Possédés</a><a data-f="no" href="javascript:void 0">Manquants</a><a data-f="all" href="javascript:void 0">Tous</a></span>
    <input id="cq" placeholder="Chercher un skin ou un champion"></div><div class="skins" id="skins"></div>`;
  let f = 'own';
  draw(f, '');
  view.querySelectorAll('#cf a').forEach((a) => a.addEventListener('click', () => { f = a.dataset.f; view.querySelectorAll('#cf a').forEach((x) => x.classList.toggle('on', x === a)); draw(f, $('#cq').value.trim().toLowerCase()); }));
  $('#cq').addEventListener('input', (e) => draw(f, e.target.value.trim().toLowerCase()));
}

// ---------------------------------------------------------------- overlays et réglages (dans ATM App)
const OVERLAYS = [
  ['En jeu', [
    ['timers', 'Objectifs', 'Larves, dragon, héraut, Baron et inhibiteurs : le temps avant leur apparition, toujours sous les yeux.'],
    ['buffs', 'Buffs d\'objectifs', 'Qui a le Nashor ou l\'Ancien, le temps restant, et qui est mort (le buff se perd).'],
    ['winprob', 'Écart d\'or et victoire', 'L\'écart d\'or entre les équipes, sa courbe et une estimation de vos chances de gagner.'],
    ['lanes', 'Différence d\'or par voie', 'Tiens Tab : l\'or de chaque champion face à son vis-à-vis, et le total des deux équipes.'],
    ['bench', 'Benchmarking', 'Tes CS, or, participation et vision par minute face aux repères de ton rôle et à ton vis-à-vis.'],
    ['skillup', 'Montée de compétence', 'Quand tu as un point à dépenser : la compétence à monter, selon l\'ordre le plus joué.'],
  ]],
  ['Notifications', [
    ['reminders', 'Rappels d\'objectifs', 'Une alerte 30 s avant chaque dragon, héraut, Baron et les larves.'],
    ['suggest', 'Suggestion d\'objet (Alt+I)', 'Le prochain objet de ton build et l\'or qu\'il te manque.'],
    ['buy', 'Tu peux acheter', 'Ton or actuel comparé au prochain objet de ton build : l\'alerte tombe quand tu peux acheter.'],
    ['wpnotif', 'Probabilité de victoire', 'Une alerte quand vos chances de gagner basculent de 15 points ou plus.'],
    ['notifs', 'Trinket, support, jungle', 'Passer au trinket rouge, améliorer l\'objet de support, heure de ton full clear en jungle.'],
  ]],
  ['Sélection des champions', [
    ['loading', 'Écran de chargement', 'Pendant le chargement : rang, forme récente et meilleurs champions des 10 joueurs.'],
    ['lobby', 'Rangs de ton équipe', 'Le rang, les parties récentes et les meilleurs champions de tes alliés, dès la sélection.'],
    ['autoimport', 'Import automatique', 'Runes, sorts et objets écrits dans le client dès que ton champion est verrouillé.'],
  ]],
  ['Après la partie', [
    ['history', 'Historique et tableau des scores', 'Chaque partie gardée sur ce PC, avec la note /100 des 10 joueurs, MVP et ACE.'],
  ]],
];
const LANE_KEYS = [[9, 'Tab'], [0xDE, '² (au-dessus de Tab)'], [0x14, 'Verr. Maj'], [0x12, 'Alt'], [0xA0, 'Maj gauche'], [0x05, 'Bouton souris 4'], [0x06, 'Bouton souris 5'], [0x20, 'Espace'],
  ...Array.from({ length: 12 }, (_, i) => [0x70 + i, 'F' + (i + 1)]), ...'AZERTYUIOPQSDFGHJKLMWXCVBN'.split('').map((c) => [c.charCodeAt(0), c])];
async function overlaysPage() {
  document.title = 'ATM · Overlays';
  const f = inApp ? await prefsLoad() : {};
  const on = (k) => (k === 'autoimport' ? f[k] === true : f[k] !== false);
  view.innerHTML = `<div class="page-h"><h1>Overlays</h1><div class="acts">${inApp ? '<button class="btn ghost" data-ov="toggle" type="button">Afficher / masquer</button><button class="btn ghost" data-ov="move" type="button">Déplacer</button><button class="btn ghost" data-ov="reset" type="button">Replacer</button>' : ''}</div></div>
    ${inApp ? '' : '<p class="note-app">Ces réglages se changent depuis la fenêtre d\'ATM App (icône près de l\'horloge, « Ouvrir ATM »).</p>'}
    ${OVERLAYS.map(([sec, list]) => `<h2 class="sec-h">${sec}</h2><div class="ovg">${list.map(([k, t, d]) => `<label class="card2 ov"><div><b>${t}</b><small>${d}</small></div><input type="checkbox" class="sw" data-k="${k}"${on(k) ? ' checked' : ''}${inApp ? '' : ' disabled'}></label>`).join('')}</div>`).join('')}
    ${inApp ? `<h2 class="sec-h">Réglages des overlays</h2><div class="card2 set ovset">
      <div class="row"><span><b>Objectifs suivis</b><small>Les pastilles affichées en jeu.</small></span><span class="chk">${[['dr', 'Dragon'], ['he', 'Héraut'], ['ba', 'Baron'], ['in', 'Inhibiteurs']].map(([k, l]) => `<label><input type="checkbox" data-hide="${k}"${(f.obj_hide || []).includes(k) ? '' : ' checked'}> ${l}</label>`).join('')}</span></div>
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
    } else { bar.classList.add('err'); msg.textContent = "L'enregistrement a échoué. Réessaie, ou relance ATM."; }
  });
}
const POOL_ROLES = [['ALL', 'Tous les rôles'], ['TOP', 'Top'], ['JUNGLE', 'Jungle'], ['MIDDLE', 'Mid'], ['BOTTOM', 'ADC'], ['UTILITY', 'Support']];
const chip = (id) => `<span class="chip" data-id="${esc(id)}">${champImg((DDN.champs[id] || {}).n ? id : id)}${esc((DDN.champs[id] || {}).n || id)}<button type="button" aria-label="Retirer">×</button></span>`;
async function settingsPage() {
  document.title = 'ATM · Réglages';
  const m = meGet();
  await ddNames();
  const p = inApp ? await appCall('overlay_prefs') : null;
  const feats = (p && p.features) || {};
  const prot = !p || !p.features || p.features.protect !== false;
  view.innerHTML = `<div class="page-h"><h1>Réglages</h1></div>
    <section class="card2 set"><h2>Ton compte</h2><p class="muted">${inApp ? 'Relié automatiquement quand le client League est ouvert. ' : ''}Tu peux aussi l'écrire toi-même.</p>
      <form id="setMe" class="big-search sm" autocomplete="off"><select name="region" aria-label="Serveur">${regionOptions()}</select><input name="id" placeholder="Pseudo#TAG" value="${m ? esc(m.name + '#' + m.tag) : ''}" aria-label="Ton Riot ID"><button type="submit">Enregistrer</button></form>
      ${inApp ? '<button class="btn ghost" id="relink" type="button">Relire depuis le client League</button>' : ''}<span id="setMsg" class="muted"></span></section>
    <section class="card2 set"><h2>Sélection des champions</h2>
      <label class="row"><span><b>Position du Saut éclair</b><small>Utilisée par l'import des sorts.</small></span><span class="seg" id="flash">${['D', 'F'].map((k) => `<a href="javascript:void 0" data-f="${k}" class="${(feats.flash || 'D') === k ? 'on' : ''}">${k === 'D' ? 'Gauche (D)' : 'Droite (F)'}</a>`).join('')}</span></label>
      <h3>Pool de champions</h3><p class="muted">Les suggestions de la sélection se limitent à ce pool. Un rôle vide utilise le pool « tous les rôles ».</p>
      <div class="pools">${POOL_ROLES.map(([r, l]) => `<div class="pool" data-r="${r}"><b>${l}</b><span class="chips">${((feats.pool || {})[r] || []).map((c) => chip(c)).join('')}</span><input placeholder="Ajouter un champion" list="champlist"></div>`).join('')}</div>
      <h3>Liste de bans</h3><p class="muted">Proposés en premier quand c'est à toi de bannir.</p>
      <div class="pool" data-r="BANS"><span class="chips">${(feats.bans || []).map((c) => chip(c)).join('')}</span><input placeholder="Ajouter un champion" list="champlist"></div>
      <datalist id="champlist">${Object.entries(DDN.champs).sort((a, b) => a[1].n.localeCompare(b[1].n)).map(([id, c]) => `<option value="${esc(c.n)}" data-id="${esc(id)}">`).join('')}</datalist>
      ${inApp ? '' : '<p class="muted">Ces réglages s\'enregistrent dans ATM App.</p>'}</section>
    ${inApp ? `<section class="card2 set"><h2>Application</h2><label class="row"><span><b>Démarrer avec Windows</b><small>ATM se lance dans la zone de notification (près de l'horloge), sans fenêtre.</small></span><input type="checkbox" class="sw" id="autoS"></label>
      <label class="row"><span><b>Continuer en arrière-plan</b><small>Désactivé : fermer la fenêtre ATM ferme tout (overlays compris). Activé : elle se range près de l'horloge et les overlays continuent.</small></span><input type="checkbox" class="sw" id="bgRun"${feats.background ? ' checked' : ''}></label>
      <label class="row"><span><b>Ouvrir cachée</b><small>Au lancement, seule l'icône près de l'horloge apparaît.</small></span><input type="checkbox" class="sw" id="startHidden"${feats.start_hidden_ui ? ' checked' : ''}></label></section>` : ''}
    ${inApp ? `<section class="card2 set"><h2>Overlay</h2><label class="row"><span><b>Cacher l'overlay des captures et des streams</b><small>Décoche pour pouvoir faire des captures d'écran de l'overlay.</small></span><input type="checkbox" class="sw" id="prot"${prot ? ' checked' : ''}></label></section>` : ''}
    <section class="card2 set"><h2>À propos</h2><p class="muted">ATM ${esc(status.version ? '· données du patch ' + status.version : '')}. ${status.key ? 'Clé Riot trouvée.' : 'Aucune clé Riot : lance cle-riot.bat.'} Les stats viennent de l'API Riot ; ATM n'est pas affilié à Riot Games.</p></section>`;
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
  const sug = csDraft && csDraft.suggestions ? csDraft.suggestions.slice(0, 8) : [];
  const side = `<div class="card2 css">${dp ? `<h3>Draft</h3><div class="dpb"><b class="${dp.p >= 50 ? 'win-t' : 'loss-t'}">${nf(dp.p, 1)} %</b><small>de victoire estimée pour ton équipe</small></div>` : ''}
      <h3>Suggestions</h3>${sug.length ? `<div class="sgl">${sug.map((x) => `<div>${champImg(x.champ)}<b>${esc((DDN.champs[x.champ] || {}).n || x.champ)}</b><small>${nf(x.wr, 1)} %</small></div>`).join('')}</div>` : '<p class="muted">Dès que ton rôle est connu.</p>'}</div>`;
  const cards = (csList.length ? csList : (s.players || [])).map((x) => {
    const pr = x.prof || {};
    const c = champOfKey(x.championId);
    return `<div class="card2 csp ${x.side === 'enemy' ? 'en' : ''}">${c ? champImg(c[0]) : '<span class="ph"></span>'}<div><b>${esc(x.name || '…')}<small>${x.tag ? '#' + esc(x.tag) : ''}</small></b>
      <small>${pr.tier ? esc(rankShort(pr.tier, pr.div)) + (pr.lp != null ? ' · ' + nf(pr.lp) + ' LP' : '') : pr.loading ? 'chargement…' : 'non classé'}</small></div>
      ${pr.n ? `<span class="csw"><b class="${pr.wr >= 50 ? 'win-t' : 'loss-t'}">${pr.wr} %</b><small>${pr.n} parties · KDA ${nf(pr.kda, 2)}</small></span>` : ''}</div>`;
  }).join('');
  el.innerHTML = s.phase === 'LOADING' ? `<h2 class="sec-h">Écran de chargement</h2><div class="cspl">${cards}</div>` : `<div class="cs-g">${build}${side}</div><h2 class="sec-h">Ton équipe</h2><div class="cspl">${cards}</div>`;
  const ib = $('#csImp');
  if (ib) ib.addEventListener('click', async () => {
    ib.disabled = true; csMsg = 'Import en cours…'; 
    const ch = DDN.champs[b.champ] || {};
    const r = await appCall('import_build', { champKey: ch.k || 0, champName: ch.n || b.champ, page: pg || null, spells: spells.length === 2 ? spells : null, blocks: [{ type: `Build ATM (${nf(b.wr, 1)} %)`, items: items.map((id) => ({ id: String(id), count: 1 })) }, { type: 'Consommables', items: [{ id: '2003', count: 1 }, { id: '2055', count: 1 }] }] });
    csMsg = r ? Object.entries(r).map(([k, ok]) => `${{ runes: 'Runes', spells: 'Sorts', items: 'Objets' }[k]} ${ok ? '✓' : '✗'}`).join(' · ') : 'Client League introuvable';
    csDraw();
  });
}
let csFeats = null;
async function champSelectPage() {
  document.title = 'ATM · Sélection';
  await ddNames();
  const p = inApp ? await appCall('overlay_prefs') : null;
  csFeats = (p && p.features) || {};
  view.innerHTML = `<div class="page-h"><h1>Sélection des champions</h1>${inApp ? `<label class="rec-sw"><input type="checkbox" class="sw" id="csFocus"${csFeats.cs_focus ? ' checked' : ''}><span>Ouvrir cette page au début de chaque sélection</span></label>` : ''}</div>
    ${tauriListen ? '' : '<p class="note-app">Cette page vit dans ATM App : elle lit la sélection depuis le client League.</p>'}<div id="cs"></div>`;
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
  const h = location.hash || '#/';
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
