// Fonctions ajoutees : minuteurs d'objectifs, alerte d'achat, selection des champions, historique, reglages.
// Chaque fonction peut etre coupee dans le menu Reglages.
const featOn = (k) => (prefs.features || {})[k] !== false;
const FEATURES = [
  ['timers', 'Minuteurs d\'objectifs (dragon, héraut, Baron, inhibiteurs)'],
  ['buy', 'Alerte « tu peux acheter » (or actuel + build recommandé)'],
  ['lobby', 'Écran de sélection des champions (rang des alliés)'],
  ['history', 'Historique et résumé de fin de partie'],
  ['autoimport', 'Importer automatiquement runes, sorts et objets quand ton champion est verrouillé'],
  ['winprob', 'Écart d\'or en jeu'],
  ['notifs', 'Notifications en jeu (trinket, objet de support, full clear)'],
  ['loading', 'Écran de chargement (rang et stats des 10 joueurs)'],
  ['buffs', 'Buffs d\'objectifs (Nashor / Ancien : temps restant et qui l\'a encore)'],
  ['skillup', 'Montée de compétence (quelle compétence monter)'],
  ['bench', 'Benchmarking (CS, or, KP, vision par minute face aux objectifs et à ton vis-à-vis)'],
  ['lanes', 'Écart d\'or par voie en tenant Tab'],
  ['reminders', 'Rappels d\'objectifs 30 s avant l\'apparition'],
  ['suggest', 'Prochain objet avec Alt+I'],
  ['protect', 'Cacher l\'overlay des captures d\'écran et des streams (décoche pour pouvoir le screen)']
];
const fmtMS = (s) => `${Math.floor(Math.max(0, s) / 60)}:${String(Math.floor(Math.max(0, s) % 60)).padStart(2, '0')}`;
const titleCase = (s) => String(s).replace(/(^|[\s(])\S/g, (c) => c.toUpperCase());

// ---------------------------------------------------------------- Vues (une seule a la fois)
const VIEWS = { lobbyon: 'lobby', histon: 'hist', seton: 'settings' };
function closeViews(except) {
  if (ladderOn) toggleLadder();
  Object.keys(VIEWS).forEach((c) => { if (c !== except) document.body.classList.remove(c); });
}
function toggleView2(cls, onOpen) {
  const open = !document.body.classList.contains(cls);
  closeViews(open ? cls : '');
  document.body.classList.toggle(cls, open);
  if (open && onOpen) onOpen();
  setTimeout(updateScrollbar, 0);
}

// ---------------------------------------------------------------- Minuteurs d'objectifs
// Valeurs de la saison 2026 (trouvees en ligne, non verifiees dans le jeu) : modifiables ici.
const OBJ = { dragonFirst: 300, dragonGap: 300, heraldAt: 840, heraldGone: 1185, baronAt: 1200, baronGap: 360, inhib: 300 };
function objectives(game, t) {
  const ev = (game.events && game.events.Events) || [];
  const last = (name) => ev.filter((e) => e.EventName === name).pop();
  const out = [];
  const dk = last('DragonKill');
  const dNext = dk ? dk.EventTime + OBJ.dragonGap : OBJ.dragonFirst;
  out.push({ n: 'Dragon', cls: 'dr', left: dNext - t, up: t >= dNext, note: dk ? 'prochain' : '1er' });
  if (!ev.some((e) => e.EventName === 'HeraldKill') && t < OBJ.heraldGone) out.push({ n: 'Héraut', cls: 'he', left: OBJ.heraldAt - t, up: t >= OBJ.heraldAt, note: t >= OBJ.heraldAt ? 'jusqu\'à ' + fmtMS(OBJ.heraldGone) : '' });
  const bk = last('BaronKill');
  const bNext = bk ? bk.EventTime + OBJ.baronGap : OBJ.baronAt;
  out.push({ n: 'Baron', cls: 'ba', left: bNext - t, up: t >= bNext, note: bk ? 'réapparition' : '' });
  // inhibiteurs : detruit a T, revient apres 5 min (sauf si League annonce deja qu'il est revenu)
  const back = new Set(ev.filter((e) => e.EventName === 'InhibRespawned').map((e) => e.InhibRespawned + '@' + e.EventTime));
  const dead = {};
  ev.forEach((e) => {
    if (e.EventName === 'InhibKilled') dead[e.InhibKilled] = e.EventTime;
    if (e.EventName === 'InhibRespawned') delete dead[e.InhibRespawned];
  });
  Object.keys(dead).forEach((id) => {
    const left = dead[id] + OBJ.inhib - t;
    if (left > 0) {
      const side = /_T1_/.test(id) ? 'bleu' : /_T2_/.test(id) ? 'rouge' : '';
      const lane = /_L1/.test(id) ? 'bot' : /_C1/.test(id) ? 'mid' : /_R1/.test(id) ? 'top' : '';
      out.push({ n: `Inhib ${side} ${lane}`.trim(), cls: 'in', left, up: false, note: '' });
    }
  });
  void back;
  return out;
}
let lastTimersHtml = '';
function renderTimers(game, t) {
  const el = document.getElementById('timers');
  const gm = (game && game.gameData && game.gameData.gameMode) || '';
  if (!game || !featOn('timers') || /CHERRY|KIWI|ARAM|TUTORIAL/i.test(gm)) { if (lastTimersHtml) { el.innerHTML = ''; lastTimersHtml = ''; } return; }
  const f = prefs.features || {};
  const from = Number(f.obj_from || 0) * 60;
  const hide = new Set(Array.isArray(f.obj_hide) ? f.obj_hide : []);
  const list = t < from ? [] : objectives(game, t).filter((o) => !hide.has(o.cls));
  const h = list.map((o) => {
    const state = o.up ? 'up' : o.left <= 30 ? 'soon' : '';
    const txt = o.up ? 'disponible' : fmtMS(o.left);
    return `<span class="tm ${o.cls} ${state}"><i></i>${esc(o.n)} <b>${txt}</b>${o.note && !o.up ? `<small>${esc(o.note)}</small>` : ''}</span>`;
  }).join('');
  if (h !== lastTimersHtml) { el.innerHTML = h; lastTimersHtml = h; }
}

// ---------------------------------------------------------------- Alerte d'achat
const buyShown = new Set();
function buyAlert(game, me, myP) {
  if (!featOn('buy') || !myP || !builds || !builds.champs) return;
  const gm = (game.gameData && game.gameData.gameMode) || '';
  if (/CHERRY|KIWI/.test(gm)) return;
  const gold = game.activePlayer && game.activePlayer.currentGold;
  const d = builds.champs[champKey(myP)];
  if (typeof gold !== 'number' || !d || !d.items || d.g < 10) return;
  const owned = new Set((myP.items || []).map((i) => i.itemID));
  const byId = {};
  if (itemNames) Object.entries(itemNames).forEach(([n, id]) => { byId[id] = n; });
  // premier objet du build populaire que tu n'as pas encore
  const next = d.items.find((x) => !owned.has(Number(x.k)) && itemGold[x.k] > 0);
  if (!next) return;
  const price = itemGold[next.k];
  const id = 'b' + next.k;
  if (gold >= price) {
    if (!buyShown.has(id)) { buyShown.add(id); pushAlert(`Tu peux acheter ${titleCase(byId[next.k] || 'un objet du build')} (${price} or) · ${Math.floor(gold)} or`, 'item'); }
  } else buyShown.delete(id); // il faudra de nouveau l'alerte si tu redescends sous le prix
}

// ---------------------------------------------------------------- Historique : enregistrement pendant la partie
let cur = null;
function extrasOnGame(game, me, myP, t) {
  renderTimers(game, t);
  if (typeof plusOnGame === 'function') { try { plusOnGame(game, me, myP, t); } catch (e) { /* ignore */ } }
  if (typeof dpmOnGame === 'function') { try { dpmOnGame(game, me, myP, t); } catch (e) { /* ignore */ } }
  if (myP) buyAlert(game, me, myP);
  if (!featOn('history') || !myP) return;
  const gm = (game.gameData && game.gameData.gameMode) || '';
  const id = champKey(myP) + '|' + gm;
  if (!cur || cur.id !== id || t < cur.t - 30) cur = { id, champ: champKey(myP), name: myP.championName, mode: gm, samples: [], t: 0, k: 0, d: 0, a: 0, cs: 0 };
  cur.t = t;
  const sc = myP.scores || {};
  cur.k = sc.kills || 0; cur.d = sc.deaths || 0; cur.a = sc.assists || 0; cur.cs = sc.creepScore || 0;
  const mine = game.allPlayers.filter((p) => p.team === myP.team).reduce((n, p) => n + itemValue(p), 0);
  const foe = game.allPlayers.filter((p) => p.team !== myP.team);
  if (!/CHERRY/.test(gm) && foe.length) {
    const lastS = cur.samples[cur.samples.length - 1];
    if (!lastS || t - lastS[0] >= 30) { cur.samples.push([Math.round(t), mine - foe.reduce((n, p) => n + itemValue(p), 0)]); if (cur.samples.length > 120) cur.samples.shift(); }
  }
}
function extrasOnEnd() {
  if (typeof dpmOnEnd === 'function') dpmOnEnd();
  { const w = document.getElementById('wp'); if (w) w.innerHTML = ''; if (typeof wpSamples !== 'undefined') { wpSamples = []; lastWpHtml = ''; } }
  if (!cur) return;
  const g = cur; cur = null;
  if (!featOn('history') || !(g.t > 120)) return;
  window.api.saveGame({ champ: g.champ, name: g.name, mode: g.mode, dur: Math.round(g.t), k: g.k, d: g.d, a: g.a, cs: g.cs, lead: g.samples });
}

// ---------------------------------------------------------------- Historique : affichage
function spark(samples) {
  if (!samples || samples.length < 3) return '<span class="muted">pas de courbe</span>';
  const w = 150, h = 34, mx = Math.max(500, ...samples.map((s) => Math.abs(s[1]))), n = samples.length;
  const pts = samples.map((s, i) => `${(i / (n - 1) * w).toFixed(1)},${(h / 2 - (s[1] / mx) * (h / 2 - 2)).toFixed(1)}`).join(' ');
  return `<svg class="spark" viewBox="0 0 ${w} ${h}"><line x1="0" y1="${h / 2}" x2="${w}" y2="${h / 2}"/><polyline points="${pts}"/></svg>`;
}
function renderHistory() {
  const el = document.getElementById('hist');
  window.api.history().then((rows) => {
    const head = '<h2>Historique de tes parties <small>enregistré sur ce PC (history.json) · le résultat officiel arrive environ 1 minute après la fin</small></h2>';
    if (!rows || !rows.length) { el.innerHTML = head + '<p class="muted">Aucune partie enregistrée pour l\'instant : elle apparaît ici dès que ta prochaine partie se termine.</p>'; return; }
    // moyenne par champion sur l'historique (comparaison avec ta partie)
    const avg = {};
    rows.forEach((x) => { const a = (avg[x.champ] = avg[x.champ] || { n: 0, k: 0, d: 0, a: 0, cs: 0, win: 0, res: 0 }); a.n++; a.k += x.k; a.d += x.d; a.a += x.a; a.cs += x.cs / Math.max(1, x.dur / 60); if (x.res) { a.res++; a.win += x.res.win ? 1 : 0; } });
    histRows = rows;
    el.innerHTML = head + '<div class="hl">' + rows.slice(0, 25).map((x, i) => {
      const r = x.res, a = avg[x.champ];
      const kda = (v) => ((v.k + v.a) / Math.max(1, v.d)).toFixed(2);
      const me = r ? { k: r.k, d: r.d, a: r.a } : x;
      const outcome = r ? (r.q === 1700 ? `<b class="${r.pl <= 4 ? 'pos' : 'neg'}">${ORD[r.pl] || r.pl + 'e'} place</b>` : `<b class="${r.win ? 'pos' : 'neg'}">${r.win ? 'Victoire' : 'Défaite'}</b>`) : '<small class="muted">résultat en attente</small>';
      const cmp = a.n > 1 ? `<small>moy. sur ${esc(x.name)} : ${(a.k / a.n).toFixed(1)}/${(a.d / a.n).toFixed(1)}/${(a.a / a.n).toFixed(1)} · ${a.n} parties${a.res ? ' · ' + Math.round(a.win / a.res * 100) + ' % win' : ''}</small>` : '<small class="muted">première partie sur ce champion</small>';
      const extra = r ? `<small>${Math.round(r.dm / 1000 * 10) / 10}k dégâts · ${r.cs} CS · vision ${r.v}</small>` : '';
      const d = new Date(x.t);
      return `<div class="hr${r && r.players ? ' open' : ''}"${r && r.players ? ' data-a=sb' : ''} data-i="${i}" title="${r && r.players ? 'Clique pour le tableau des scores' : ''}"><img src="${CDN}${ver}/img/champion/${esc(x.champ)}.png" alt=""><div class="hm"><b>${esc(x.name)}</b><small>${d.toLocaleDateString('fr-FR')} ${d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })} · ${fmtMS(x.dur)}</small></div>
        <div class="hk"><b>${me.k}<s> / </s><r>${me.d}</r><s> / </s>${me.a}</b><small>KDA ${kda(me)}</small></div><div class="ho">${outcome}${extra}</div>
        <div class="hs">${spark(x.lead)}<small>écart d'or en objets</small></div><div class="hc">${cmp}</div></div>`;
    }).join('') + '</div>';
    setTimeout(updateScrollbar, 0);
  }).catch(() => {});
}
window.api.onHistoryUpdated(() => { if (document.body.classList.contains('histon')) renderHistory(); });
document.getElementById('btn-hist').addEventListener('click', () => toggleView2('histon', renderHistory));

// ---------------------------------------------------------------- Selection des champions
let lobbyPlayers = [], lobbyData = [], lobbyActive = false, lobbyState = null, draftData = null, draftKey = '', ownedNames = null, importState = '', autoDone = '';
function champById(id) { const e = Object.values(champInfo || {}).find((c) => c.k === id); return e ? e.n : ''; }
const ROLE_UP = { top: 'TOP', jungle: 'JUNGLE', middle: 'MIDDLE', bottom: 'BOTTOM', utility: 'UTILITY' };
const ROLE_LBL = { TOP: 'top', JUNGLE: 'jungle', MIDDLE: 'mid', BOTTOM: 'ADC', UTILITY: 'support' };
const SHARD = { 5008: 'Force adaptative', 5005: 'Vitesse d\'attaque', 5007: 'Accélération', 5010: 'Vitesse de déplacement', 5001: 'PV évolutifs', 5011: 'PV', 5013: 'Ténacité', 5002: 'Armure', 5003: 'Résistance magique' };
const runeImgUrl = (id) => (runeIcon[id] ? `${CDN.replace('cdn/', 'cdn/img/')}${runeIcon[id]}` : '');
const spellImgUrl = (k) => (spellKeyName[k] ? `${CDN}${ver}/img/spell/${spellKeyName[k]}.png` : '');
const itemImgUrl = (id) => `${CDN}${ver}/img/item/${id}.png`;
const champImgUrl = (n) => `${CDN}${ver}/img/champion/${n}.png`;
function myLobbyPlayer() { const s = lobbyState; return s && (s.players || []).find((p) => p.cell === s.me); }

// AD / AP d'une equipe (notes d'attaque et de magie de Data Dragon)
function dmgMix(names) {
  let ad = 0, ap = 0;
  names.forEach((n) => { const c = champInfo[(n || '').toLowerCase()]; if (c) { const t = (c.a + c.m) || 1; ad += c.a / t; ap += c.m / t; } });
  const s = ad + ap;
  return s ? Math.round((ad / s) * 100) : null;
}

async function refreshDraft() {
  const s = lobbyState;
  if (!s || s.phase === 'LOADING') return;
  const me = myLobbyPlayer();
  const allies = (s.players || []).map((p) => champById(p.championId)).filter(Boolean);
  const enemies = (s.enemies || []).map(champById).filter(Boolean);
  const myName = me ? champById(me.championId) : '';
  const role = me ? ROLE_UP[(me.pos || '').toLowerCase()] || '' : '';
  const key = [myName, role, allies.join(','), enemies.join(','), (s.bans || []).join(',')].join('|');
  if (key === draftKey) return;
  draftKey = key;
  if (ownedNames == null) { ownedNames = []; window.api.owned().then((ids) => { ownedNames = (ids || []).map(champById).filter(Boolean); draftKey = ''; refreshDraft(); }); }
  const taken = enemies.concat((s.bans || []).map(champById).filter(Boolean));
  draftData = await window.api.draft({ me: myName, role, allies, enemies: taken.length ? enemies : enemies, owned: ownedNames || [] });
  // les champions bannis ne sont pas proposes
  if (draftData && draftData.suggestions) {
    const pool = poolFor(role);
    if (pool.length) { const inPool = draftData.suggestions.filter((x) => pool.includes(x.champ.toLowerCase())); if (inPool.length) draftData.suggestions = inPool; draftData.pool = true; }
  }
  if (draftData && draftData.suggestions) { const banned = new Set((s.bans || []).map(champById).filter(Boolean).map((x) => x.toLowerCase())); draftData.suggestions = draftData.suggestions.filter((x) => !banned.has(x.champ.toLowerCase())); }
  renderLobby();
  // import automatique (option) une fois le champion verrouille
  if ((prefs.features || {}).autoimport === true && me && me.locked && myName && autoDone !== myName && draftData && draftData.build) { autoDone = myName; importBuild(); }
}

function buildBlocks(b) {
  const items = (b.items || []).map((x) => Number(x.k));
  const core = items.filter((id) => completeSet.has(id) && !bootSet.has(id)).slice(0, 6);
  const boots = items.filter((id) => bootSet.has(id)).slice(0, 2);
  const it = (ids) => ids.map((id) => ({ id: String(id), count: 1 }));
  const blocks = [];
  if (core.length) blocks.push({ type: `Objets principaux (ATM, ${b.wr} % de victoire)`, items: it(core) });
  if (boots.length) blocks.push({ type: 'Bottes', items: it(boots) });
  blocks.push({ type: 'Consommables', items: it([2003, 2055]) });
  return { core, boots, blocks };
}
function bestSpells(b, me) {
  const k = b.spells && b.spells[0] ? b.spells[0].k.split('-').map(Number) : null;
  if (!k) return null;
  // Saut eclair sur la touche choisie dans les reglages (D ou F), sinon la ou tu l'as deja
  if (k.includes(4)) {
    const other = k.find((x) => x !== 4) || k[0];
    const pref = (prefs.features || {}).flash;
    const onD = pref === 'D' ? true : pref === 'F' ? false : !!(me && me.s1 === 4);
    return onD ? [4, other] : [other, 4];
  }
  return k;
}
// pool de champions du role (reglages d'ATM) : les suggestions s'y limitent quand il est rempli
function poolFor(role) {
  const pool = (prefs.features || {}).pool || {};
  const list = (pool[role] && pool[role].length ? pool[role] : pool.ALL) || [];
  return list.map((x) => String(x).toLowerCase());
}
async function importBuild() {
  const me = myLobbyPlayer();
  const b = draftData && draftData.build;
  if (!b) return;
  const info = champInfo[b.champ.toLowerCase()] || {};
  importState = 'Import en cours…'; renderLobby();
  const r = await window.api.importBuild({ champKey: info.k || 0, champName: info.n || b.champ, page: (b.pages && b.pages[0]) || null, spells: bestSpells(b, me), blocks: buildBlocks(b).blocks });
  const lab = { runes: 'Runes', spells: 'Sorts', items: 'Objets' };
  importState = r ? Object.entries(r).map(([k, ok]) => `${lab[k]} ${ok ? '✓' : '✗'}`).join(' · ') : 'Client League introuvable';
  renderLobby();
}

function buildPanel() {
  const d = draftData, b = d && d.build, me = myLobbyPlayer();
  if (!me || !me.championId) return `<div class="cs-build empty"><b>Choisis ton champion</b><small>Le build complet (runes, sorts, objets) s'affiche ici, prêt à être importé dans le client.</small></div>`;
  if (!b) return `<div class="cs-build empty"><b>${esc(champById(me.championId))}</b><small>Pas encore assez de parties collectées sur ce champion pour proposer un build.</small></div>`;
  const pg = b.pages && b.pages[0];
  const runes = pg
    ? `<div class="rp"><img class="ks" src="${runeImgUrl(pg.perks[0])}" alt="">${pg.perks.slice(1, 4).map((id) => `<img src="${runeImgUrl(id)}" alt="">`).join('')}<span class="sep"></span><img class="st" src="${runeImgUrl(pg.sub)}" alt="">${pg.perks.slice(4, 6).map((id) => `<img src="${runeImgUrl(id)}" alt="">`).join('')}</div>
       <div class="shards">${pg.perks.slice(6, 9).map((id) => `<span>${esc(SHARD[id] || id)}</span>`).join('')}<small>${pg.pick} % des parties · ${pg.wr} % de victoires</small></div>`
    : `<div class="rp">${b.keys[0] ? `<img class="ks" src="${runeImgUrl(Number(b.keys[0].k))}" alt="">` : ''}${b.sec[0] ? `<span class="sep"></span><img class="st" src="${runeImgUrl(Number(b.sec[0].k))}" alt="">` : ''}</div><small class="muted">Page de runes complète disponible quand la collecte aura vu assez de parties (elle les enregistre depuis cette version).</small>`;
  const sp = bestSpells(b, me);
  const { core, boots } = buildBlocks(b);
  const sk = b.skills[0] ? b.skills[0].k.split('') : [];
  return `<div class="cs-build"><div class="cs-h"><img src="${champImgUrl(b.champ)}" alt=""><div><b>${esc((champInfo[b.champ.toLowerCase()] || {}).n || b.champ)}</b><small>${ROLE_LBL[ROLE_UP[(me.pos || '').toLowerCase()]] || ''} · ${b.wr} % de victoires sur ${b.g} parties</small></div>
      <button type="button" id="imp" class="imp">Importer dans le client</button></div>
    <div class="cs-sec"><span>Runes</span>${runes}</div>
    <div class="cs-row"><div class="cs-sec"><span>Sorts</span><div class="sps">${(sp || []).map((k) => `<img src="${spellImgUrl(k)}" alt="">`).join('')}</div></div>
      <div class="cs-sec"><span>Compétences</span><div class="sk">${sk.map((k, i) => `<kbd>${k}</kbd>${i < sk.length - 1 ? '<i>›</i>' : ''}`).join('')}</div></div></div>
    <div class="cs-sec"><span>Objets</span><div class="its">${core.map((id) => `<img src="${itemImgUrl(id)}" alt="">`).join('')}${boots.length ? '<span class="sep"></span>' + boots.map((id) => `<img src="${itemImgUrl(id)}" alt="">`).join('') : ''}</div></div>
    <div class="imp-st">${esc(importState)}</div></div>`;
}
function draftPanel() {
  const s = lobbyState, d = draftData;
  const allies = (s.players || []).map((p) => champById(p.championId)).filter(Boolean);
  const enemies = (s.enemies || []).map(champById).filter(Boolean);
  const mix = (names, lbl) => { const ad = dmgMix(names); return ad == null ? '' : `<div class="mix"><small>${lbl}</small><div class="bar"><i class="ad" style="width:${ad}%"></i><i class="ap" style="width:${100 - ad}%"></i></div><small>${ad} % AD · ${100 - ad} % AP</small></div>`; };
  const pr = d && d.draft;
  const sugg = d && d.suggestions && d.suggestions.length
    ? `<div class="sg-l">${d.suggestions.map((x) => `<div class="sgc" title="${esc(x.vs.map((v) => `contre ${v.foe} : ${v.d > 0 ? '+' : ''}${v.d} pts`).join(' · '))}"><img src="${champImgUrl(x.champ)}" alt=""><b>${esc((champInfo[x.champ.toLowerCase()] || {}).n || x.champ)}</b><small>${x.wr} %</small>${x.vs.length ? `<em class="${x.adj >= 0 ? 'pos' : 'neg'}">${x.adj >= 0 ? '+' : ''}${x.adj} vs compo</em>` : ''}</div>`).join('')}</div>`
    : '<small class="muted">Suggestions dès que ton rôle est connu.</small>';
  return `<div class="cs-side">
    ${pr ? `<div class="dp"><small>Draft (estimation)</small><b class="${pr.p >= 50 ? 'pos' : 'neg'}">${pr.p} %</b><small>de victoire pour ton équipe</small><div class="bar"><i style="width:${pr.p}%"></i></div></div>` : ''}
    ${mix(allies, 'Ton équipe')}${mix(enemies, 'Adversaires')}
    <div class="cs-sec"><span>Suggestions ${d && d.role ? 'en ' + (ROLE_LBL[d.role] || d.role) : ''}${d && d.pool ? ' · ton pool' : ''}</span>${sugg}</div>${banHtml()}</div>`;
}

// bans proposes : ta liste (reglages d'ATM), puis les champions qui gagnent le plus dans ton role
function banHtml() {
  const s = lobbyState, me = myLobbyPlayer();
  if (!s || (me && me.championId)) return '';
  const taken = new Set([...(s.bans || []), ...(s.players || []).map((p) => p.championId), ...(s.enemies || [])].map(champById).filter(Boolean).map((x) => x.toLowerCase()));
  const mine = ((prefs.features || {}).bans || []).map(String).filter((c) => !taken.has(c.toLowerCase()));
  const strong = (draftData && draftData.suggestions ? draftData.suggestions.slice().sort((a, b) => b.wr - a.wr).map((x) => x.champ) : []).filter((c) => !taken.has(c.toLowerCase()) && !mine.some((m) => m.toLowerCase() === c.toLowerCase()));
  const list = mine.concat(strong).slice(0, 5);
  if (!list.length) return '';
  return `<div class="cs-sec"><span>Bans proposés</span><div class="bans-l">${list.map((c) => `<span title="${esc(c)}"><img src="${champImgUrl((champInfo[c.toLowerCase()] || {}).n || c)}" alt=""><small>${esc((champInfo[c.toLowerCase()] || {}).n || c)}</small></span>`).join('')}</div></div>`;
}
// Allie au pseudo masque (Classee Solo/Duo) : pas de profil, seulement son champion (degats, solidite, role)
function anonCard(x, ch) {
  const role = ROLE_LBL[ROLE_UP[(x.pos || '').toLowerCase()]] || '';
  const info = ch ? champInfo[ch.toLowerCase()] || {} : {};
  const a = info.a || 0, m = info.m || 0;
  const dmg = !ch ? '' : Math.abs(a - m) <= 1 && a >= 5 && m >= 5 ? 'Dégâts mixtes' : m > a ? 'AP' : 'AD';
  const solid = (info.tags || []).some((t) => t === 'Tank') || ((info.tags || [])[0] === 'Fighter' && a <= 7) ? '<span class="tg warn">Solide</span>' : '';
  return `<div class="card ${x.side === 'enemy' ? 'CHAOS' : 'ORDER'} anon"><div class="c-head"><div class="champ">${ch ? `<img src="${CDN}${ver}/img/champion/${esc(ch)}.png" alt="">` : '<span class="ai"></span>'}</div>
    <div class="c-id"><div class="nm">${ch ? esc(info.n || ch) : 'Allié'}<small>${role ? ' · ' + esc(role) : ''}</small></div><small class="muted">Pseudo masqué par le client</small></div></div>
    <div class="c-stats">${dmg ? `<span class="tg ${dmg === 'AP' ? 'info' : 'good'}">${dmg}</span>` : '<small class="muted">Pas encore de champion</small>'}${solid}</div></div>`;
}
function renderLobby() {
  const el = document.getElementById('lobby');
  const head = '<h2>Sélection des champions <small>lecture du client League · « Importer » écrit tes runes, sorts et objets dans le client</small></h2>';
  // etat en direct (champions) + profils charges, dans le meme ordre ; un allie anonyme reste anonyme
  const livePs = lobbyPlayers.length ? lobbyPlayers : lobbyData;
  const list = livePs.map((p, i) => {
    const l = lobbyData[i] && (lobbyData[i].puuid || '') === (p.puuid || '') ? lobbyData[i] : {};
    return Object.assign({}, p, { name: l.name || p.name, tag: l.tag || p.tag, prof: l.prof || (p.visible === false || !p.puuid ? { hidden: true } : { loading: true }) });
  });
  if (!list.length) { el.innerHTML = head + '<p class="muted">En attente de la sélection…</p>'; return; }
  const loading = lobbyState && lobbyState.phase === 'LOADING';
  const top = lobbyState && !loading ? `<div class="cs-top">${buildPanel()}${draftPanel()}</div>` : '';
  const card = (x) => {
    const pr = x.prof || {};
    const ch = champById(x.championId);
    if (pr.hidden) return anonCard(x, ch);
    const nm = x.name ? `${esc(x.name)}<small>#${esc(x.tag || '')}</small>` : '<small>chargement…</small>';
    const stat = pr.n ? `<div class="c-line"><small>${pr.n} parties</small><b class="${pr.wr >= 50 ? 'pos' : 'neg'}">${pr.wr} %</b><small>· KDA ${pr.kda.toFixed(2)}</small></div>
      <div class="c-line"><small>MVP</small><b class="gold">×${pr.mvp}</b><small>ACE</small><b class="blue">×${pr.ace}</b></div>` : `<div class="c-line"><small class="muted">${pr.loading !== false ? 'Chargement des parties…' : 'Pas de partie classée récente'}</small></div>`;
    const champs = (pr.champs || []).map((c) => `<div class="cc"><img src="${CDN}${ver}/img/champion/${esc(c.name)}.png" alt=""><b class="${c.wr >= 50 ? 'pos' : 'neg'}">${c.wr} %</b><small>${c.g}p</small></div>`).join('');
    return `<div class="card ${x.side === 'enemy' ? 'CHAOS' : 'ORDER'}"><div class="c-head"><div class="champ">${ch ? `<img src="${CDN}${ver}/img/champion/${esc(ch)}.png" alt="">` : '<span class="ai"></span>'}</div><div class="c-id"><div class="c-name">${nm}</div><div class="c-champ">${esc(ch || 'pas encore choisi')}${x.pos ? ' · ' + esc(x.pos.toLowerCase()) : ''}</div></div></div>
      ${rankBlock(Object.assign({}, pr))}<div class="c-stats">${stat}</div><div class="c-champs">${champs}</div></div>`;
  };
  if (loading) {
    const h2 = '<h2>Écran de chargement <small>rang, forme récente et meilleurs champions des 10 joueurs</small></h2>';
    const side = (sd) => list.filter((x) => x.side === sd).map(card).join('');
    el.innerHTML = h2 + `<h3 class="ld-h ally">Ton équipe</h3><div class="cardrow">${side('ally')}</div><h3 class="ld-h enemy">Adversaires</h3><div class="cardrow">${side('enemy')}</div>`;
    setTimeout(updateScrollbar, 0);
    return;
  }
  el.innerHTML = head + top + '<div class="cardrow">' + list.map(card).join('') + '</div>';
  const ib = document.getElementById('imp');
  if (ib) ib.addEventListener('click', importBuild);
  setTimeout(updateScrollbar, 0);
}
window.api.onLobbyState((s) => {
  if (!featOn('lobby')) return;
  if (!s || !s.active) { lobbyActive = false; lobbyPlayers = []; lobbyData = []; lobbyState = null; draftData = null; draftKey = ''; ownedNames = null; importState = ''; autoDone = ''; document.body.classList.remove('lobbyon'); updateScrollbar(); return; }
  lobbyPlayers = s.players || [];
  lobbyState = s;
  if (!lobbyActive) { lobbyActive = true; closeViews('lobbyon'); document.body.classList.add('lobbyon'); }
  renderLobby();
  refreshDraft();
});
window.api.onLobby((list) => { if (!featOn('lobby')) return; lobbyData = list || []; renderLobby(); });

// ---------------------------------------------------------------- Reglages
function renderSettings() {
  const el = document.getElementById('settings');
  el.innerHTML = `<h2>Réglages <small>enregistrés sur ce PC</small></h2>
    <div class="set">${FEATURES.map(([k, label]) => `<label class="sw"><input type="checkbox" data-f="${k}" ${featOn(k) ? 'checked' : ''}><span>${esc(label)}</span></label>`).join('')}</div>
    <div class="set btns"><button type="button" data-a="reset">Remettre l'overlay en haut à gauche</button><button type="button" data-a="screen" hidden>Envoyer sur l'écran suivant</button><button type="button" data-a="view">Cartes / tableau</button></div>
    <p class="muted">Raccourcis fixes : Ctrl+X masquer / afficher · Ctrl+P déplacer · Ctrl+Maj+Q quitter · PgUp / PgDn ou Ctrl+↑ / ↓ pour défiler. Leur personnalisation n'est pas encore disponible.</p>`;
  // le bouton "ecran suivant" n'apparait que si au moins 2 ecrans sont branches
  if (window.api.displayCount) window.api.displayCount().then((n) => { const b = el.querySelector('[data-a=screen]'); if (b) b.hidden = !(n > 1); });
}
document.getElementById('settings').addEventListener('change', (e) => {
  const k = e.target && e.target.dataset && e.target.dataset.f;
  if (!k) return;
  prefs.features = Object.assign({}, prefs.features, { [k]: e.target.checked });
  window.api.setPrefs(prefs);
  if (!e.target.checked && k === 'timers') { lastTimersHtml = ''; document.getElementById('timers').innerHTML = ''; }
});
document.getElementById('settings').addEventListener('click', (e) => {
  const a = e.target && e.target.dataset && e.target.dataset.a;
  if (a === 'reset') window.api.resetPos();
  if (a === 'screen') window.api.nextDisplay();
  if (a === 'view') toggleView();
});
document.getElementById('btn-set').addEventListener('click', () => toggleView2('seton', renderSettings));
