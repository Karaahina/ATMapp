// Overlays en jeu facon DPM : buffs d'objectifs (Baron / Ancien), montee de competence, benchmarking,
// ecart d'or par voie (touche Tab), rappels d'objectifs, suggestion d'objet (Alt+I).
// Tout est calcule ici a partir des donnees que League donne deja a l'overlay : aucune requete en plus pendant la partie.

const ROLE_TARGET = { // objectifs par minute d'un joueur Emeraude+ (reperes, pas des moyennes exactes)
  TOP: { cs: 7.2, gold: 400, kp: 45, vis: 0.8 }, JUNGLE: { cs: 5.8, gold: 390, kp: 60, vis: 1.0 },
  MIDDLE: { cs: 7.6, gold: 410, kp: 55, vis: 0.8 }, BOTTOM: { cs: 8.0, gold: 430, kp: 55, vis: 0.7 }, UTILITY: { cs: 1.2, gold: 270, kp: 65, vis: 2.2 },
};
const dpmHtml = {};
function setHtml(id, h) { const el = document.getElementById(id); if (!el) return; if (dpmHtml[id] !== h) { el.innerHTML = h; dpmHtml[id] = h; } }
const champImgOf = (p) => `<img src="${CDN}${ver}/img/champion/${champKey(p)}.png" alt="">`;
const nameOf = (p) => p.riotIdGameName || (p.summonerName || '').split('#')[0];

// ---------------------------------------------------------------- buffs d'objectifs
function renderBuffs(game, myP, gt) {
  if (!featOn('buffs')) return setHtml('buffs', '');
  const ev = (game.events && game.events.Events) || [];
  const team = {};
  (game.allPlayers || []).forEach((p) => { [p.riotIdGameName, p.summonerName, nameOf(p), p.championName].forEach((n) => { if (n) team[n] = p.team; }); });
  const out = [];
  [['BaronKill', 'Nashor', 180, 'ba'], ['DragonKill', t('Ancien', 'Elder'), 150, 'el']].forEach(([evn, lab, dur, cls]) => {
    const k = ev.filter((e) => e.EventName === evn && (evn === 'BaronKill' || e.DragonType === 'Elder')).pop();
    if (!k) return;
    const left = k.EventTime + dur - gt;
    if (left <= 0) return;
    const tm = team[k.KillerName] || '';
    const holders = (game.allPlayers || []).filter((p) => p.team === tm && !p.isDead); // le buff se perd a la mort
    if (!holders.length) return;
    const mine = myP && tm === myP.team;
    out.push(`<div class="bf ${cls} ${mine ? 'ally' : 'enemy'}"><b>${fmtMS(left)}</b><small>${lab} · ${mine ? t('allié', 'ally') : t('ennemi', 'enemy')}</small><span>${holders.map(champImgOf).join('')}</span></div>`);
  });
  setHtml('buffs', out.join(''));
}

// ---------------------------------------------------------------- montee de competence
function nextSkill(order, lv, lvl) {
  // lv = niveaux actuels {Q,W,E,R} ; ult aux niveaux 6, 11, 16 ; une competence ne depasse pas ceil(niveau / 2)
  const cap = (k) => (k === 'R' ? (lvl >= 16 ? 3 : lvl >= 11 ? 2 : lvl >= 6 ? 1 : 0) : Math.min(5, Math.ceil(lvl / 2)));
  if (lv.R < cap('R')) return 'R';
  const pr = (order || 'QWE').split('').filter((k) => 'QWE'.includes(k));
  ['Q', 'W', 'E'].forEach((k) => { if (!pr.includes(k)) pr.push(k); });
  // trois premiers niveaux : une de chaque, dans l'ordre de priorite
  if (lvl <= 3) { const first = pr.find((k) => lv[k] === 0); if (first) return first; }
  return pr.find((k) => lv[k] < cap(k)) || null;
}
function renderSkill(game, myP) {
  const a = game.activePlayer;
  if (!featOn('skillup') || !a || !a.abilities || !myP) return setHtml('skillup', '');
  const lv = { Q: 0, W: 0, E: 0, R: 0 };
  Object.keys(lv).forEach((k) => { lv[k] = (a.abilities[k] && a.abilities[k].abilityLevel) || 0; });
  const lvl = a.level || myP.level || 1;
  const spent = lv.Q + lv.W + lv.E + lv.R;
  if (spent >= lvl) return setHtml('skillup', '');
  const d = builds && builds.champs && builds.champs[champKey(myP)];
  const order = d && d.skills && d.skills[0] ? d.skills[0].k : '';
  const k = nextSkill(order, lv, lvl);
  if (!k) return setHtml('skillup', '');
  setHtml('skillup', `<div class="su">${['Q', 'W', 'E', 'R'].map((x) => `<span class="${x === k ? 'on' : ''}"><kbd>${x}</kbd><i>${'•'.repeat(lv[x])}</i></span>`).join('')}<small>${t('Monte', 'Level up')} <b>${k}</b>${order ? ` · ${t('ordre', 'order')} ${order.split('').join(' › ')}` : ''}</small></div>`);
}

// ---------------------------------------------------------------- benchmarking
function renderBench(game, myP, gt) {
  if (!featOn('bench') || !myP || gt < 120) return setHtml('bench', '');
  const gm = (game.gameData && game.gameData.gameMode) || '';
  if (!/CLASSIC|SWIFTPLAY|PRACTICETOOL/.test(gm)) return setHtml('bench', '');
  const mins = gt / 60;
  const pos = (myP.position || '').toUpperCase();
  const tg = ROLE_TARGET[pos] || ROLE_TARGET.MIDDLE;
  const s = myP.scores || {};
  const teamK = (game.allPlayers || []).filter((p) => p.team === myP.team).reduce((n, p) => n + ((p.scores || {}).kills || 0), 0);
  const foe = (game.allPlayers || []).find((p) => p.team !== myP.team && pos && (p.position || '').toUpperCase() === pos);
  const a = game.activePlayer || {};
  const gold = itemValue(myP) + (a.currentGold || 0);
  const rows = [
    ['CS/min', (s.creepScore || 0) / mins, tg.cs, foe ? ((foe.scores || {}).creepScore || 0) / mins : null, 1],
    [t('Or/min', 'Gold/min'), gold / mins, tg.gold, foe ? itemValue(foe) / mins : null, 0],
    ['KP', teamK ? (((s.kills || 0) + (s.assists || 0)) * 100) / teamK : 0, tg.kp, null, 0, ' %'],
    ['Vision/min', (s.wardScore || 0) / mins, tg.vis, foe ? ((foe.scores || {}).wardScore || 0) / mins : null, 1],
    [t('Niveau', 'Level'), myP.level || 1, null, foe ? foe.level : null, 0],
  ];
  const cmp = (prefs.features || {}).bench_cmp || 'both'; // 'rank' | 'opp' | 'both'
  rows.forEach((r) => { if (cmp === 'opp') r[2] = null; if (cmp === 'rank') r[3] = null; });
  setHtml('bench', `<div class="bm"><b class="bm-t">Benchmark</b>${rows.map(([lab, v, goal, opp, dec, unit = '']) => {
    const ref = goal != null ? goal : opp;
    const ok = ref == null || v >= ref * 0.95;
    return `<div><small>${lab}</small><b class="${ok ? 'pos' : 'neg'}">${v.toFixed(dec)}${unit}</b><em>${goal != null ? t('obj. ', 'target ') + goal + unit : ''}${opp != null ? `${goal != null ? ' · ' : ''}vs ${opp.toFixed(dec)}` : ''}</em></div>`;
  }).join('')}</div>`);
}

// ---------------------------------------------------------------- ecart d'or par voie (Tab)
// Facon DPM : une ligne par voie, calee sous chaque ligne du tableau des scores de League (sans rien cacher) :
// « 0.7k G < 1.2k G », vert pour celui qui mene, rouge pour celui qui est derriere, jaune si egalite.
// Touche reglable (Tab par defaut), a maintenir ou a basculer (reglages de la fenetre ATM).
let tabHeld = false;
const kG = (n) => (Math.abs(n) >= 1000 ? `${(n / 1000).toFixed(1)}k` : `${Math.round(n)}`);
// fleche vers celui qui a le plus d'or (ton equipe a gauche dans le tableau de League)
const ARW = { up: '<svg viewBox="0 0 12 12"><path d="M8 1 3 6l5 5"/></svg>', dn: '<svg viewBox="0 0 12 12"><path d="m4 1 5 5-5 5"/></svg>', eq: '<svg viewBox="0 0 12 12"><path d="M2 4h8M2 8h8"/></svg>' };
function renderLanes(game, myP) {
  const f = prefs.features || {};
  const on = featOn('lanes') && myP && (tabHeld || f.lanes_always === true);
  if (!on) return setHtml('lanes', '');
  const ps = game.allPlayers || [];
  const mine = ps.filter((p) => p.team === myP.team), foes = ps.filter((p) => p.team !== myP.team);
  const ROLES = ['TOP', 'JUNGLE', 'MIDDLE', 'BOTTOM', 'UTILITY'];
  // ordre des lignes du tableau : par poste quand League le donne, sinon dans l'ordre de la liste
  const order = (list) => { const byRole = ROLES.map((r) => list.find((p) => (p.position || '').toUpperCase() === r)); return byRole.every(Boolean) ? byRole : list; };
  const a = order(mine), b = order(foes);
  const gap = Number(f.lanes_gap || 6.84); // hauteur d'une ligne du tableau, en % de l'ecran
  const rows = [];
  for (let i = 0; i < Math.max(a.length, b.length) && i < 5; i++) {
    const x = a[i] ? itemValue(a[i]) : 0, y = b[i] ? itemValue(b[i]) : 0;
    const d = x - y, st = Math.abs(d) < 100 ? 'eq' : d > 0 ? 'up' : 'dn';
    rows.push(`<div class="ln2" style="height:${gap}vh"><span class="g ${st}" title="${kG(x)} ${t('contre', 'vs')} ${kG(y)}">${ARW[st]}<b>${st === 'eq' ? t('égal', 'even') : kG(Math.abs(d))}</b></span></div>`);
  }
  setHtml('lanes', `<small class="ln2-t">${t('Écart d\'or', 'Gold lead')}</small>` + rows.join(''));
}

// ---------------------------------------------------------------- rappels d'objectifs (30 s avant)
const remindShown = new Set();
let remindT = -1;
function reminders(game, gt) {
  if (!featOn('reminders')) return;
  if (gt < remindT - 5) remindShown.clear();
  remindT = gt;
  const gm = (game.gameData && game.gameData.gameMode) || '';
  if (!/CLASSIC|SWIFTPLAY|PRACTICETOOL/.test(gm) || typeof objectives !== 'function') return;
  objectives(game, gt).forEach((o) => {
    if (o.left > 0 && o.left <= 30 && !/Inhib/.test(o.n)) {
      const k = o.n + '@' + Math.round(gt + o.left);
      if (!remindShown.has(k)) { remindShown.add(k); pushAlert(t(`${o.n} dans ${Math.round(o.left)} s`, `${o.n} in ${Math.round(o.left)}s`), 'obj'); }
    }
  });
  // larves du Neant : 6:00 (puis rien apres le Heraut)
  if (gt >= 330 && gt < 360 && !remindShown.has('grubs')) { remindShown.add('grubs'); pushAlert(t(`Larves du Néant dans ${Math.round(360 - gt)} s`, `Voidgrubs in ${Math.round(360 - gt)}s`), 'obj'); }
}

// ---------------------------------------------------------------- suggestion d'objet (Alt+I)
function suggestItem(game, myP) {
  if (!myP) return;
  const d = builds && builds.champs && builds.champs[champKey(myP)];
  if (!d || !d.items) { pushAlert(t('Pas encore de build collecté pour ce champion', 'No build collected for this champion yet'), ''); return; }
  const have = new Set((myP.items || []).map((i) => String(i.itemID)));
  const next = d.items.map((x) => String(x.k)).find((k) => !have.has(k) && completeSet.has(Number(k)));
  if (!next) { pushAlert(t('Build terminé : pense aux éléments de situation', 'Build complete: think about situational items'), ''); return; }
  const name = (itemNames && itemNames[next]) || t('objet ', 'item ') + next;
  const a = game.activePlayer || {};
  const cost = itemGold[next] || 0;
  const miss = a.currentGold != null ? Math.max(0, Math.round(cost - a.currentGold)) : null;
  pushAlert(t(`Prochain objet : ${name}${cost ? ` (${cost} or${miss != null ? `, il te manque ${miss}` : ''})` : ''}`,
    `Next item: ${name}${cost ? ` (${cost} gold${miss != null ? `, ${miss} short` : ''})` : ''}`), 'item');
}

let dpmLast = null, dpmMe = null;
// probabilite de victoire : notification quand elle bascule fortement
let wpPrev = null, wpPrevT = -1;
function wpNotify(game, myP, t) {
  return; // alerte retiree : une notification selon l'etat de la partie n'est pas permise par Riot
  if (!featOn('wpnotif') || !myP || typeof winProb !== 'function' || t < 300) return;
  if (t < wpPrevT - 5) wpPrev = null;
  if (wpPrevT >= 0 && t - wpPrevT < 20) return;
  wpPrevT = t;
  const { p } = winProb(game, myP.team, t);
  if (wpPrev != null && Math.abs(p - wpPrev) >= 15) pushAlert(`Probabilité de victoire : ${wpPrev} % → ${p} %`, p > wpPrev ? 'good' : 'bad');
  wpPrev = p;
}
function dpmOnGame(game, me, myP, t) {
  wpNotify(game, myP, t);
  dpmLast = game; dpmMe = myP;
  renderBuffs(game, myP, t);
  renderSkill(game, myP);
  renderBench(game, myP, t);
  renderLanes(game, myP);
  reminders(game, t);
}
function dpmOnEnd() { ['buffs', 'skillup', 'bench', 'lanes'].forEach((id) => setHtml(id, '')); }
if (window.api.onTab) window.api.onTab((v) => {
  // maintenir (par defaut) : visible tant que la touche est enfoncee ; basculer : un appui affiche, un autre cache
  if ((prefs.features || {}).lanes_mode === 'toggle') { if (v) tabHeld = !tabHeld; } else tabHeld = !!v;
  if (dpmLast) renderLanes(dpmLast, dpmMe);
});
if (window.api.onHotkey) window.api.onHotkey((k) => { if (k === 'item' && dpmLast && featOn('suggest')) suggestItem(dpmLast, dpmMe); });

if (window.api.onRec) window.api.onRec((r) => {
  if (!r) return;
  if (r.on) pushAlert(t('Enregistrement de la partie lancé', 'Game recording started'), 'good');
  else if (r.error) {
    const msg = r.error === 'noffmpeg' ? t('FFmpeg introuvable : installe FFmpeg pour enregistrer tes parties.', 'FFmpeg not found: install FFmpeg to record your games.')
      : r.error === 'capture' ? t('FFmpeg n\'a pas pu capturer l\'écran.', 'FFmpeg could not capture the screen.') : r.error;
    pushAlert(t('Enregistrement impossible : ', 'Recording failed: ') + msg, 'bad');
  }
});
// les widgets se redessinent a la prochaine donnee de jeu (chaque seconde)
window.addEventListener('langchange', () => { Object.keys(dpmHtml).forEach((k) => { dpmHtml[k] = null; }); });
