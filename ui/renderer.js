const CDN = 'https://ddragon.leagueoflegends.com/cdn/';
let ver = '14.24.1';
let runeIcon = {};
let last = null;
let live = false;
let moveMode = false;
let nullCount = 0;
let lastBoardHtml = '';
let lastFeedHtml = '';

// Horloge de partie : on repart de l'heure donnee par League et on la fait avancer entre deux mises a jour
const clock = { api: -1, base: 0, at: 0 };
function syncClock(t) {
  if (t !== clock.api) { clock.api = t; clock.base = t; clock.at = performance.now(); }
}
function liveTime() {
  if (clock.api < 0) return 0;
  return clock.base + Math.min((performance.now() - clock.at) / 1000, 3); // se fige si League ne repond plus (pause)
}

// Suivi des achats en direct
const prevItems = new Map(); // joueur -> Map(itemID -> {count, name, price})
const freshItems = new Map(); // "joueur:itemID" -> fin de surbrillance (ms)
let feed = [];
let lastTime = 0;

// League n'envoie le CS que par paliers de 10 (0, 10, 20...) : on estime les CS intermediaires
// d'apres le rythme recent de chaque joueur. Le vrai CS est toujours entre le palier et palier + 9.
const csTrack = new Map(); // joueur -> { v, tStep, rate }
const DEFAULT_RATE = 7 / 60; // CS par seconde si on ne sait pas encore
function trackCs(p, time) {
  const key = pkey(p);
  const cs = (p.scores && p.scores.creepScore) || 0;
  const tr = csTrack.get(key);
  const since = Math.max(30, time - 65); // les sbires arrivent a 1:05
  const avg = cs > 0 ? Math.min(0.4, (cs + 5) / since) : DEFAULT_RATE;
  if (!tr || cs < tr.v || time < tr.tStep) {
    // arrivee en cours de partie : la vraie valeur est entre cs et cs+9, on prend le milieu
    csTrack.set(key, { v: cs, base: cs > 0 && time > 90 ? 5 : 0, tStep: time, rate: avg, exact: false });
  } else if (cs > tr.v) {
    const dt = Math.max(1, time - tr.tStep);
    const steps = (cs - tr.v) / 10;
    const measured = (10 * steps) / dt;
    // a chaque palier la valeur reelle vaut exactement cs : l'estimation est recalee
    tr.rate = Math.min(0.4, tr.exact ? tr.rate * 0.5 + measured * 0.3 + avg * 0.2 : measured * 0.4 + avg * 0.6);
    tr.v = cs; tr.base = 0; tr.tStep = time; tr.exact = true;
  }
}
function estimateCs(key, t) {
  const tr = csTrack.get(key);
  if (!tr) return 0;
  return tr.v + Math.min(9, tr.base + Math.max(0, tr.rate * (t - tr.tStep)));
}

// n'ecrit dans la page que si le texte change (evite de redessiner pour rien 4 fois par seconde)
const setText = (el, s) => { if (el && el.textContent !== s) el.textContent = s; };
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
const champKey = (p) => (p.rawChampionName || '').split('_').pop() || p.championName.replace(/[^A-Za-z]/g, '');
const pname = (p) => p.riotIdGameName || p.summonerName || '?';
const pkey = (p) => pname(p) + '|' + p.championName;
const fmtK = (n) => (n >= 1000 ? (n / 1000).toFixed(1) + 'k' : String(Math.round(n)));
const fmtT = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
const pct = (v) => v + t(' %', '%'); // 52 % / 52%
const wl = (w, l) => t(`${w}V ${l}D`, `${w}W ${l}L`);
const unreachable = () => t('Serveur ATMapp injoignable', 'ATMapp server unreachable');
const retryBtn = () => `<button type="button" data-a="retry">${t('Réessayer', 'Retry')}</button>`;
const errText = (e) => (e === 'notfound' ? t('Joueur introuvable', 'Player not found') : e === 'down' ? unreachable() : String(e));
const itemValue = (p) => (p.items || []).reduce((n, i) => n + (i.price || 0) * (i.count || 1), 0);

function spellKey(s) {
  const m = ((s && s.rawDisplayName) || '').match(/SummonerSpell_(\w+?)_DisplayName/);
  return m ? m[1] : '';
}
// Chronos des sorts d'invocateur : clic sur l'icone = lancer / annuler ; clic droit = Perspicacite cosmique (+18)
const BASE_CD = { SummonerFlash: 300, SummonerTeleport: 300, SummonerHeal: 240, SummonerHaste: 240, SummonerBoost: 240, SummonerExhaust: 240, SummonerMana: 240, SummonerBarrier: 180, SummonerDot: 180, SummonerSnowball: 80 }; // Faille de l'invocateur, d'apres le wiki officiel
let spellCd = {};
let completeSet = new Set();
let itemNames = null;
let bootSet = new Set(); // bottes (objets a part dans le build)
let spellKeyName = {};    // numero de sort -> nom d'image (4 -> SummonerFlash)
let champInfo = {};
const spellEnd = new Map(); // "joueur|slot" -> fin du chrono (temps de jeu)
let isAram = false;
// Perspicacite cosmique (rune 8347) : lue pour toi dans la partie, pour les autres via l'API Riot, sinon on suppose qu'ils l'ont ; clic droit pour corriger a la main
// Choix de l'utilisateur : tout le monde est considere comme ayant la Perspicacite cosmique (+18 de hate)
function hasCosmic() { return true; }
const manualCosmic = new Map();
const hasBoots = (p) => (p.items || []).some((i) => i.itemID === 3158);
function baseCd(key) {
  if (/Smite/.test(key)) return 90;
  if (key === 'SummonerTeleport' && !isAram && liveTime() >= 600) return 240; // Teleportation dechainee a partir de 10:00
  return BASE_CD[key] || spellCd[key] || 300;
}
function cdFor(p, key) {
  const haste = (isAram ? 70 : 0) + (hasBoots(p) ? 10 : 0) + (hasCosmic(p) ? 18 : 0);
  return Math.round((baseCd(key) * 100) / (100 + haste));
}
// regle Riot : pas de suivi des temps de recharge des sorts d'invocateur adverses (ni chrono manuel)
function cdText() { return ''; }
function spellImg(s, p, slot) {
  const key = spellKey(s);
  if (!key) return '<i></i>';
  const k = `${pkey(p)}|${slot}`;
  const txt = cdText(k, liveTime());
  return `<div class="sp${txt ? ' on' : ''}" data-k="${esc(k)}" data-sp="${key}"><img src="${CDN}${ver}/img/spell/${key}.png" alt=""><span class="cd">${txt}</span></div>`;
}
function runeImg(r) {
  return r && runeIcon[r.id] ? `<img src="${CDN.replace('cdn/', 'cdn/img/')}${runeIcon[r.id]}" alt="">` : '<i></i>';
}
function itemsHtml(p) {
  const bySlot = {};
  (p.items || []).forEach((i) => (bySlot[i.slot] = i));
  const now = Date.now();
  return [0, 1, 2, 6, 3, 4, 5, null].map((s) => {
    const it = s !== null ? bySlot[s] : null;
    if (!it) return '<i></i>';
    const fresh = (freshItems.get(pkey(p) + ':' + it.itemID) || 0) > now;
    return `<img class="${fresh ? 'new' : ''}" src="${CDN}${ver}/img/item/${it.itemID}.png" alt="">`;
  }).join('');
}

// Compare les objets d'une mise a jour a l'autre pour reperer les achats
let alerts = []; // { exp, txt, cls }
const lvlPrev = new Map();
function pushAlert(txt, cls) { alerts.unshift({ exp: Date.now() + 15000, txt, cls }); alerts = alerts.slice(0, 3); }
const ORD = ['', '1er', '2e', '3e', '4e', '5e', '6e'];
function trackPurchases(players, time, myTeam) {
  if (time < lastTime - 5) { alerts = []; lvlPrev.clear(); prevItems.clear(); freshItems.clear(); csTrack.clear(); feed = []; } // nouvelle partie
  lastTime = time;
  players.forEach((p) => {
    const key = pkey(p);
    const cur = new Map();
    (p.items || []).forEach((i) => {
      const e = cur.get(i.itemID) || { count: 0, name: i.displayName, price: i.price || 0 };
      e.count += i.count || 1;
      cur.set(i.itemID, e);
    });
    const old = prevItems.get(key);
    if (old) {
      cur.forEach((v, id) => {
        const before = old.has(id) ? old.get(id).count : 0;
        if (v.count > before && v.price > 0 && p.team !== myTeam && completeSet.has(id)) {
          const n = [...cur.keys()].filter((x) => completeSet.has(x)).length;
          pushAlert(t(`${p.championName} : ${ORD[n] || n + 'e'} item complet (${v.name})`, `${p.championName}: ${n}${['th', 'st', 'nd', 'rd'][n] || 'th'} completed item (${v.name})`), 'warn');
        }
        if (v.count > before && v.price > 0) {
          feed.unshift({ t: time, who: p.championName, team: p.team, item: v.name, price: v.price });
          freshItems.set(key + ':' + id, Date.now() + 8000);
        }
      });
    }
    prevItems.set(key, cur);
    const pl = lvlPrev.get(key);
    // pas d'alerte de niveau des ennemis : regles Riot, pas de suivi des ultimes adverses
    lvlPrev.set(key, p.level || 0);
  });
  feed = feed.slice(0, 4);
}

const profKey = (p) => `${p.riotIdGameName || p.summonerName || ''}#${p.riotIdTagLine || ''}`.toLowerCase();
let profiles = {}, serverDown = false;
window.api.onProfiles((d) => { profiles = d.profiles || {}; serverDown = !!d.down; refreshTip(); });
const TIER_NAMES = { IRON: ['Fer', 'Iron'], BRONZE: ['Bronze', 'Bronze'], SILVER: ['Argent', 'Silver'], GOLD: ['Or', 'Gold'], PLATINUM: ['Platine', 'Platinum'], EMERALD: ['Émeraude', 'Emerald'], DIAMOND: ['Diamant', 'Diamond'], MASTER: ['Maître', 'Master'], GRANDMASTER: ['Grand maître', 'Grandmaster'], CHALLENGER: ['Challenger', 'Challenger'], UNRANKED: ['Sans classement', 'Unranked'] };
const tierName = (k) => (TIER_NAMES[k] ? t(TIER_NAMES[k][0], TIER_NAMES[k][1]) : k);
const tipEl = document.getElementById('tip');
let tipKey = '', tipChamp = '';
// Etiquettes facon Porofessor, calculees sur les dernieres parties classees du joueur
const TIER_ORDER = ['IRON', 'BRONZE', 'SILVER', 'GOLD', 'PLATINUM', 'EMERALD', 'DIAMOND', 'MASTER', 'GRANDMASTER', 'CHALLENGER'];
function tagsFor(prof, champ) {
  if (!prof || !prof.n) return [];
  const out = [];
  const add = (txt, cls, tip) => out.push({ txt, cls, tip });
  let streak = 0;
  for (const x of prof.seq || []) { if (x === (prof.seq[0])) streak++; else break; }
  const won = (prof.seq || [])[0] === 1;
  if (prof.n >= 5 && streak >= 3 && won) add(t(`${streak} victoires d'affilée`, `${streak}-game win streak`), 'good');
  if (prof.n >= 8 && prof.wr >= 70) add(t('En feu', 'On fire'), 'good', t(`${prof.wr} % de victoires`, `${prof.wr}% win rate`));
  if (prof.n >= 6 && prof.d <= 3.2 && prof.kda >= 3.5) add(t('Laner intuable', 'Hard to kill'), 'good', t(`Seulement ${prof.d.toFixed(1)} morts par partie`, `Only ${prof.d.toFixed(1)} deaths per game`));
  if (prof.n >= 6 && prof.csPm >= 8) add(t('Gros farmeur', 'Big farmer'), 'good', `${prof.csPm.toFixed(1)} CS/min`);
  if (prof.n >= 6 && prof.dmShare >= 0.27) add(t('Gros dégâts', 'High damage'), 'good', t(`${Math.round(prof.dmShare * 100)} % des dégâts de l'équipe`, `${Math.round(prof.dmShare * 100)}% of team damage`));
  if (prof.n >= 6 && prof.visPm >= 1.6) add(t('Bonne vision', 'Good vision'), 'info', t(`${prof.visPm.toFixed(1)} de vision/min`, `${prof.visPm.toFixed(1)} vision/min`));
  if (prof.mvp >= 3) add(`MVP ×${prof.mvp}`, 'good', t('Meilleur de sa partie, victoire', 'Best in the game, win'));
  if (prof.ace >= 3) add(`ACE ×${prof.ace}`, 'info', t('Meilleur de sa partie, défaite', 'Best in the game, loss'));
  if (champ && prof.champCount) {
    const g = prof.champCount[champ] || 0;
    if (prof.n >= 6 && g >= 7) add('OTP', 'good', t(`${g} parties sur ${prof.n} avec ce champion`, `${g} of ${prof.n} games on this champion`));
    else if (prof.n >= 6 && g >= 4) add(t('Main du champion', 'Champion main'), 'good', t(`${g} parties sur ${prof.n} avec ce champion`, `${g} of ${prof.n} games on this champion`));
    else if (prof.n >= 6 && g === 0) add(t('Peu d\'expérience', 'Little experience'), 'warn', t('Aucune partie récente avec ce champion', 'No recent games on this champion'));
  }
  const ti = TIER_ORDER.indexOf(prof.tier);
  if (prof.wins != null && prof.wins + prof.losses < 60 && prof.n >= 5) add(t('Peu de parties', 'Few games'), 'info', t(`${prof.wins + prof.losses} parties classées cette saison`, `${prof.wins + prof.losses} ranked games this season`));
  return out;
}
const tagHtml = (t) => `<span class="tag ${t.cls}" title="${esc(t.tip || '')}">${esc(t.txt)}</span>`;

function tipHtml(k) {
  if (serverDown) return `<div class="t-note">${unreachable()} ${retryBtn()}</div>`;
  const p = profiles[k];
  if (!p) return `<div class="t-note">${t('Chargement…', 'Loading…')}</div>`;
  if (p.error) return `<div class="t-note">${esc(errText(p.error))}</div>`;
  const tier = p.tier ? `${tierName(p.tier)}${p.div && !/MASTER|CHALLENGER/.test(p.tier) ? ' ' + p.div : ''}${p.lp != null ? ' · ' + p.lp + ' LP' : ''}` : '…';
  const tot = (p.wins || 0) + (p.losses || 0);
  let h = `<div class="t-head"><b>${esc(p.name || '')}</b><span class="t-rank">${esc(tier)}</span></div>`;
  if (tot) h += `<div class="t-sub">${t(`${p.wins}V – ${p.losses}D`, `${p.wins}W – ${p.losses}L`)} (${pct(Math.round((p.wins / tot) * 100))}) ${t('en classée solo', 'in solo queue')}</div>`;
  const tg = tagsFor(p, tipChamp);
  if (tg.length) h += `<div class="t-tags">${tg.map(tagHtml).join('')}</div>`;
  if (!p.n) return h + `<div class="t-note">${p.loading ? t('Chargement des parties…', 'Loading games…') : t('Aucune partie classée récente', 'No recent ranked games')}</div>`;
  h += `<div class="t-title">${t(`${p.n} dernières parties`, `Last ${p.n} games`)}</div>
  <div class="t-grid">
    <div><b class="${p.wr >= 50 ? 'pos' : 'neg'}">${pct(p.wr)}</b><small>${t('winrate', 'win rate')}</small></div>
    <div><b>${p.kda.toFixed(2)}</b><small>KDA</small><em>${p.k.toFixed(1)} / ${p.d.toFixed(1)} / ${p.a.toFixed(1)}</em></div>
    <div><b>${p.place.toFixed(1)}<i>/10</i></b><small>${t('place moy.', 'avg. place')}</small></div>
    <div><span class="badge mvp">MVP ×${p.mvp}</span><span class="badge ace">ACE ×${p.ace}</span></div>
  </div>`;
  h += (p.champs || []).map((c) => `<div class="t-champ"><img src="${CDN}${ver}/img/champion/${esc(c.name)}.png" alt=""><span class="${c.wr >= 50 ? 'pos' : 'neg'}">${pct(c.wr)}</span><span>${c.g} ${t('partie', 'game')}${c.g > 1 ? 's' : ''}</span><span class="dim">${c.kda.toFixed(1)} KDA</span></div>`).join('');
  return h + `<div class="t-foot">${t('MVP/ACE et place : estimations ATM App', 'MVP/ACE and placement: ATM App estimates')}</div>`;
}
function refreshTip() { if (tipKey && !tipEl.hidden) tipEl.innerHTML = tipHtml(tipKey); }
const boardEl = document.getElementById('board');
boardEl.addEventListener('mousemove', (e) => {
  const w = e.target.closest && e.target.closest('.who');
  if (!w) { tipEl.hidden = true; tipKey = ''; return; }
  const k = w.dataset.pk;
  tipChamp = w.dataset.ch || '';
  if (k !== tipKey || tipEl.hidden) { tipKey = k; tipEl.hidden = false; tipEl.innerHTML = tipHtml(k); }
  const r = w.getBoundingClientRect();
  const top = Math.min(window.innerHeight - tipEl.offsetHeight - 8, r.bottom + 6);
  tipEl.style.left = Math.max(8, Math.min(r.left, window.innerWidth - 340)) + 'px';
  tipEl.style.top = Math.max(8, top) + 'px';
});
boardEl.addEventListener('mouseleave', () => { tipEl.hidden = true; tipKey = ''; });

function row(p, me, teamKills) {
  const s = p.scores || {};
  const kp = teamKills ? Math.round(((s.kills || 0) + (s.assists || 0)) / teamKills * 100) : 0;
  const isMe = me && pname(p) === me;
  const sp = p.summonerSpells || {};
  return `<div class="row${isMe ? ' me' : ''}${p.isDead ? ' dead' : ''}" data-rk="${esc(pkey(p))}">
    <div class="champ"><img src="${CDN}${ver}/img/champion/${champKey(p)}.png" alt=""><span class="lvl">${p.level ?? 1}</span></div>
    <div class="who" data-pk="${esc(profKey(p))}" data-ch="${esc(champKey(p))}"><div class="name">${esc(pname(p))}<span class="tags">${tagsFor(profiles[profKey(p)], champKey(p)).slice(0, 3).map(tagHtml).join('')}</span></div><div class="sub">${esc(p.championName)}</div></div>
    <div class="stack">${spellImg(sp.summonerSpellOne, p, 1)}${spellImg(sp.summonerSpellTwo, p, 2)}</div>
    <div class="stack runes">${runeImg(p.runes && p.runes.keystone)}${runeImg(p.runes && p.runes.secondaryRuneTree)}</div>
    <div class="items">${itemsHtml(p)}</div>
    <div class="kda">${s.kills ?? 0}<s> / </s><r>${s.deaths ?? 0}</r><s> / </s>${s.assists ?? 0}</div>
    <div class="stat gold">${fmtK(itemValue(p))}<small>${t('objets', 'items')}</small></div>
    <div class="stat">${pct(kp)}<small>KP</small></div>
    <div class="stat"><span class="cspm" data-k="${esc(pkey(p))}">–</span></div>
  </div>`;
}

// Resume de composition (donnees des champions : roles et type de degats)
function draftHtml(ps) {
  let ad = 0, ap = 0;
  const roles = {};
  ps.forEach((p) => {
    const ci = champInfo[champKey(p).toLowerCase()] || champInfo[(p.championName || '').replace(/[^A-Za-z]/g, '').toLowerCase()];
    if (!ci) return;
    const tot = (ci.a + ci.m) || 1;
    ad += ci.a / tot; ap += ci.m / tot;
    const role = (ci.tags || [])[0] || '?';
    roles[role] = (roles[role] || 0) + 1;
  });
  const sum = ad + ap;
  if (!sum) return '';
  const adP = Math.round((ad / sum) * 100);
  const FR = { Tank: 'tank', Fighter: 'combattant', Assassin: 'assassin', Mage: 'mage', Marksman: 'tireur', Support: 'support' };
  const EN = { Tank: 'tank', Fighter: 'fighter', Assassin: 'assassin', Mage: 'mage', Marksman: 'marksman', Support: 'support' };
  const chips = Object.entries(roles).filter(([k]) => FR[k]).map(([k, n]) => `<span class="dc">${n} ${n > 1 && LANG === 'en' && k === 'Marksman' ? 'marksmen' : t(FR[k], EN[k]) + (n > 1 ? 's' : '')}</span>`).join('');
  const warns = [];
  const front = (roles.Tank || 0) + (roles.Fighter || 0);
  if (!roles.Tank && front < 2) warns.push(t('Peu de frontline', 'Little frontline'));
  if (adP >= 75) warns.push(t('Surtout dégâts physiques', 'Mostly physical damage'));
  else if (adP <= 25) warns.push(t('Surtout dégâts magiques', 'Mostly magic damage'));
  if ((roles.Assassin || 0) >= 3) warns.push(t('Beaucoup d\'assassins', 'Many assassins'));
  if (!roles.Marksman && !roles.Mage) warns.push(t('Peu de dégâts à distance', 'Little ranged damage'));
  return `<div class="draft"><span class="dmg" title="${t(`${adP} % physique / ${100 - adP} % magique`, `${adP}% physical / ${100 - adP}% magic`)}"><i class="ad" style="width:${adP}%"></i><i class="ap" style="width:${100 - adP}%"></i></span><span class="dp">${pct(adP)} AD · ${pct(100 - adP)} AP</span>${chips}${warns.map((w) => `<span class="dw">${w}</span>`).join('')}</div>`;
}
// ---- Vue "cartes" (facon Porofessor) aux couleurs de DPM ----
const TIER_STYLE = {
  IRON: ['#7a716b', 'I'], BRONZE: ['#b0714a', 'B'], SILVER: ['#a6b0bd', 'S'], GOLD: ['#f3c969', 'G'], PLATINUM: ['#4fb3a9', 'P'],
  EMERALD: ['#3fcf8e', 'E'], DIAMOND: ['#6aa7ff', 'D'], MASTER: ['#b46bff', 'M'], GRANDMASTER: ['#ff5560', 'GM'], CHALLENGER: ['#5fd7ff', 'C']
};
const DIV_NUM = { I: 1, II: 2, III: 3, IV: 4 };
// Badges de rang dessines par DPMapp : ailes a lames anguleuses, anneau biseaute, gemme taillee (formes originales, couleurs de rang)
function rankBadgeSvg(tier, num) {
  const st = TIER_STYLE[tier];
  if (!st) return '';
  const c = st[0], i = Object.keys(TIER_STYLE).indexOf(tier), id = 'k' + i;
  const rows = [0, 1, 1, 2, 2, 2, 3, 3, 3, 3][i];
  const perRow = [0, 5, 5, 6, 6, 7, 7, 8, 8, 9][i];
  const f = (v) => v.toFixed(2);
  // une plume : lame courbe, degrade racine->pointe, nervure et barbes fines
  const feather = (ang, len, w, k) => `<g transform="rotate(${f(ang)})"><path d="M0 0 L${f(len * .42)} ${f(-w * 1.3)} L${f(len)} ${f(-w * .15)} L${f(len * .38)} ${f(w * .7)}Z" fill="url(#${id}f${k % 2})" stroke="${c}" stroke-opacity=".95" stroke-width=".55" stroke-linejoin="miter"/><path d="M0 0 L${f(len)} ${f(-w * .15)} L${f(len * .38)} ${f(w * .7)}Z" fill="#000" fill-opacity=".28"/><path d="M${f(len * .06)} ${f(-w * .1)} L${f(len * .9)} ${f(-w * .15)}" stroke="#fff" stroke-opacity=".6" stroke-width=".4"/></g>`;
  let wing = '';
  for (let k = rows - 1; k >= 0; k--) {
    const n = perRow - (k ? 1 : 0), L0 = 31 - k * 6.5, W = 3.1 - k * .35;
    for (let j = n - 1; j >= 0; j--) {
      const t = n > 1 ? j / (n - 1) : 0;
      wing += feather(-74 + t * 96 + k * 3, (L0 - t * 9) * (1 - Math.abs(t - .25) * .15), W, k);
    }
  }
  const side = `<g transform="translate(52 32)">${wing}</g>`;
  const wings = rows ? side + `<g transform="translate(80 0) scale(-1 1)">${side}</g>` : '';
  const crown = i >= 7 ? `<g><path d="M29.5 14.5 L28 6.5 L33.5 10.5 L37 4.5 L40 9 L43 4.5 L46.5 10.5 L52 6.5 L50.5 14.5 Q40 17 29.5 14.5Z" fill="url(#${id}m)" stroke="${c}" stroke-width=".7" stroke-linejoin="round"/><path d="M31 13 Q40 15.2 49 13" stroke="#fff" stroke-opacity=".5" stroke-width=".5" fill="none"/><circle cx="37" cy="4.3" r="1.1" fill="#fff"/><circle cx="43" cy="4.3" r="1.1" fill="#fff"/><circle cx="28" cy="6.3" r="1" fill="#fff" fill-opacity=".85"/><circle cx="52" cy="6.3" r="1" fill="#fff" fill-opacity=".85"/></g>` : '';
  const halo = i >= 9 ? `<circle cx="40" cy="30" r="24" fill="url(#${id}h)"/><path d="M40 -3 L41.6 3 L40 8 L38.4 3Z" fill="#fff" fill-opacity=".95"/>` : '';
  const roman = ['', 'I', 'II', 'III', 'IV'][num] || '';
  const ribbon = i <= 6 && roman ? `<path d="M25 50.5 L55 50.5 L58.5 54.5 L55 58.5 L25 58.5 L21.5 54.5Z" fill="#0a0c12" stroke="url(#${id}m)" stroke-width="1.1" stroke-linejoin="round"/><text x="40" y="57.1" text-anchor="middle" font-size="7.8" font-weight="800" fill="${c}" font-family="Jakarta, Segoe UI, sans-serif" letter-spacing=".6">${roman}</text>` : '';
  return `<svg viewBox="0 0 80 62" width="80" height="62" overflow="visible"><defs>
    <linearGradient id="${id}m" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".8"/><stop offset=".35" stop-color="${c}"/><stop offset=".7" stop-color="${c}" stop-opacity=".85"/><stop offset="1" stop-color="#000" stop-opacity=".65"/></linearGradient>
    <linearGradient id="${id}f0" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#000" stop-opacity=".55"/><stop offset=".35" stop-color="${c}" stop-opacity=".85"/><stop offset="1" stop-color="#fff" stop-opacity=".75"/></linearGradient>
    <linearGradient id="${id}f1" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#000" stop-opacity=".65"/><stop offset=".4" stop-color="${c}" stop-opacity=".6"/><stop offset="1" stop-color="${c}"/></linearGradient>
    <radialGradient id="${id}r" cx=".35" cy=".28" r=".95"><stop offset="0" stop-color="#fff"/><stop offset=".3" stop-color="${c}"/><stop offset="1" stop-color="#000" stop-opacity=".7"/></radialGradient>
    <radialGradient id="${id}h"><stop offset="0" stop-color="${c}" stop-opacity=".35"/><stop offset="1" stop-color="${c}" stop-opacity="0"/></radialGradient></defs>
    ${halo}${wings}${crown}
    <circle cx="40" cy="30" r="17.4" fill="#06070b"/>
    <circle cx="40" cy="30" r="16.2" fill="#0b0d14" stroke="url(#${id}m)" stroke-width="2.6"/>
    <circle cx="40" cy="30" r="14.6" fill="none" stroke="#fff" stroke-opacity=".35" stroke-width=".4"/>
    <circle cx="40" cy="30" r="13" fill="none" stroke="${c}" stroke-opacity=".55" stroke-width=".6"/>
    <polygon points="40,16 47.5,19.5 50.5,27 47,38 40,45 33,38 29.5,27 32.5,19.5" fill="url(#${id}r)" stroke="${c}" stroke-width=".7" stroke-linejoin="round"/>
    <polygon points="40,16 47.5,19.5 40,27 32.5,19.5" fill="#fff" fill-opacity=".28"/>
    <polygon points="47.5,19.5 50.5,27 40,27" fill="#fff" fill-opacity=".1"/>
    <polygon points="32.5,19.5 40,27 29.5,27" fill="#000" fill-opacity=".08"/>
    <polygon points="29.5,27 40,27 33,38" fill="#000" fill-opacity=".16"/>
    <polygon points="50.5,27 40,27 47,38" fill="#000" fill-opacity=".26"/>
    <polygon points="33,38 40,27 47,38 40,45" fill="#000" fill-opacity=".34"/>
    <path d="M40 16 L40 45 M29.5 27 L50.5 27 M32.5 19.5 L40 27 L47.5 19.5 M33 38 L40 27 L47 38" stroke="#fff" stroke-opacity=".3" stroke-width=".35" fill="none"/>
    <path d="M35.5 19.2 L38 21.4 L35 22.6Z" fill="#fff" fill-opacity=".9"/><circle cx="44.2" cy="21.6" r=".7" fill="#fff" fill-opacity=".7"/>
    ${ribbon}</svg>`;
}
// Badges de rang : images fournies dans le dossier ranks/ (une par rang), division en chiffres romains
function rankBadge(tier, num) {
  if (!TIER_STYLE[tier]) return '';
  const roman = ['', 'I', 'II', 'III', 'IV'][num] || '';
  const hi = ['MASTER', 'GRANDMASTER', 'CHALLENGER'].includes(tier);
  return `<span class="rbi"><img src="ranks/${tier}.png" alt="" data-t="${tier}" data-n="${num || ''}">${roman && !hi ? `<i>${roman}</i>` : ''}</span>`;
}
document.addEventListener('error', (e) => { const el = e.target; if (el && el.tagName === 'IMG' && el.dataset && el.dataset.t) el.outerHTML = rankBadgeSvg(el.dataset.t, el.dataset.n); }, true);
function rankBlock(prof) {
  if (serverDown) return `<div class="c-rank"><span class="rb off">!</span><div class="rt"><b>${unreachable()}</b><small>${retryBtn()}</small></div></div>`;
  if (!prof) return `<div class="c-rank"><span class="rb off">…</span><div class="rt"><b>${t('Chargement…', 'Loading…')}</b><small>&nbsp;</small></div></div>`;
  if (prof.error) return `<div class="c-rank"><span class="rb off">!</span><div class="rt"><b>${esc(errText(prof.error))}</b><small>&nbsp;</small></div></div>`;
  const st = TIER_STYLE[prof.tier];
  if (!st) return `<div class="c-rank"><span class="rb off">${prof.tier === 'UNRANKED' ? '–' : '…'}</span><div class="rt"><b>${prof.tier === 'UNRANKED' ? tierName('UNRANKED') : t('Chargement…', 'Loading…')}</b><small>&nbsp;</small></div></div>`;
  const tot = (prof.wins || 0) + (prof.losses || 0);
  const wr = tot ? Math.round((prof.wins / tot) * 100) : 0;
  const div = /MASTER|CHALLENGER/.test(prof.tier) ? '' : ` ${prof.div || ''}`;
  return `<div class="c-rank"><span class="rb" style="--c:${st[0]}">${rankBadge(prof.tier, DIV_NUM[prof.div] || '')}</span>
    <div class="rt"><b style="color:${st[0]}">${tierName(prof.tier)}${div} <i>${prof.lp} LP</i></b>
    <div class="wrbar"><i class="${wr >= 50 ? 'pos' : 'neg'}" style="width:${wr}%"></i></div>
    <small><span class="${wr >= 50 ? 'pos' : 'neg'}">${pct(wr)}</span> · ${wl(prof.wins, prof.losses)}</small></div></div>`;
}
function statBlock(prof, p) {
  if (!prof || prof.error) return '<div class="c-stats"><div class="muted">–</div></div>';
  if (!prof.n) return `<div class="c-stats"><div class="muted">${prof.loading !== false && !prof.tier ? t('Chargement des parties…', 'Loading games…') : t('Pas de partie classée récente', 'No recent ranked games')}</div></div>`;
  const ca = (prof.champAll || {})[champKey(p)];
  const onChamp = ca
    ? `<b class="${ca.w / ca.g >= 0.5 ? 'pos' : 'neg'}">${pct(Math.round((ca.w / ca.g) * 100))}</b> <small>(${ca.w}/${ca.g}) · ${((ca.k + ca.a) / Math.max(1, ca.d)).toFixed(1)} KDA</small>`
    : `<small class="muted">${t('0 partie récente', '0 recent games')}</small>`;
  return `<div class="c-stats">
    <div class="c-k"><b>${prof.k.toFixed(1)}</b> / <b class="neg">${prof.d.toFixed(1)}</b> / <b>${prof.a.toFixed(1)}</b><small>KDA ${prof.kda.toFixed(2)}</small></div>
    <div class="c-line"><small>${t('Sur', 'On')} ${esc(p.championName)}</small>${onChamp}</div>
    <div class="c-line"><small>${prof.n} ${t('parties', 'games')}</small><b class="${prof.wr >= 50 ? 'pos' : 'neg'}">${pct(prof.wr)}</b><small>· ${t('place', 'placement')} ${prof.place.toFixed(1)}/10</small></div>
    <div class="c-line"><small>MVP</small><b class="gold">×${prof.mvp}</b><small>ACE</small><b class="blue">×${prof.ace}</b></div>
  </div>`;
}
let arenaMode = false;
function arenaCardHtml(p, me, teamKills) {
  const s = p.scores || {};
  const kp = teamKills ? Math.round(((s.kills || 0) + (s.assists || 0)) / teamKills * 100) : 0;
  const isMe = me && pname(p) === me;
  const sp = p.summonerSpells || {};
  const prof = profiles[profKey(p)];
  const a = prof && prof.arena;
  const may = prof && prof.special === 2400;
  const good = (c) => (may ? c.wr >= 50 : c.pl <= 4);
  let stat;
  if (!prof || prof.error) stat = '<span class="muted">–</span>';
  else if (a && a.n) stat = may
    ? `<b class="${a.wr >= 50 ? 'pos' : 'neg'}">${pct(a.wr)}</b><small>${t('victoires', 'wins')}</small><small>· ${a.n} ${t('parties', 'games')}</small>`
    : `<b class="${a.pl <= 4 ? 'pos' : 'neg'}">${a.pl}</b><small>${t('place moy.', 'avg. place')}</small><b class="gold">${pct(a.f)}</b><small>${t('1er', '1st')}</small><small>· ${a.n} ${t('parties', 'games')}</small>`;
  else stat = `<small class="muted">${prof.loading !== false ? t('Chargement des parties…', 'Loading games…') : t('Aucune partie récente dans ce mode', 'No recent games in this mode')}</small>`;
  const champs = ((a && a.champs) || []).map((c) => `<div class="cc"><img src="${CDN}${ver}/img/champion/${esc(c.name)}.png" alt=""><b class="${good(c) ? 'pos' : 'neg'}">${may ? pct(c.wr) : c.pl}</b><small>${c.g}${t('p', 'g')}</small></div>`).join('');
  return `<div class="card arena ${p.team}${isMe ? ' me' : ''}${p.isDead ? ' dead' : ''}" data-rk="${esc(pkey(p))}">
    <div class="c-head">
      <div class="champ"><img src="${CDN}${ver}/img/champion/${champKey(p)}.png" alt=""><span class="lvl">${p.level ?? 1}</span></div>
      <div class="c-id"><div class="c-name">${esc(pname(p))}</div><div class="c-champ">${esc(p.championName)}</div></div>
      <div class="c-sp"><div class="stack">${spellImg(sp.summonerSpellOne, p, 1)}${spellImg(sp.summonerSpellTwo, p, 2)}</div></div>
    </div>
    <div class="c-live"><span class="kda">${s.kills ?? 0}<s> / </s><r>${s.deaths ?? 0}</r><s> / </s>${s.assists ?? 0}</span><span>KP ${pct(kp)}</span></div>
    <div class="c-arena">${stat}</div>
    <div class="c-champs">${champs}</div>
    <div class="c-items"><div class="items">${itemsHtml(p)}</div></div>
  </div>`;
}
function cardHtml(p, me, teamKills) {
  if (arenaMode) return arenaCardHtml(p, me, teamKills);
  const s = p.scores || {};
  const kp = teamKills ? Math.round(((s.kills || 0) + (s.assists || 0)) / teamKills * 100) : 0;
  const isMe = me && pname(p) === me;
  const sp = p.summonerSpells || {};
  const prof = profiles[profKey(p)];
  const tg = tagsFor(prof, champKey(p));
  const champs = ((prof && prof.champs) || []).map((c) => `<div class="cc"><img src="${CDN}${ver}/img/champion/${esc(c.name)}.png" alt=""><b class="${c.wr >= 50 ? 'pos' : 'neg'}">${pct(c.wr)}</b><small>${c.g}${t('p', 'g')}</small></div>`).join('');
  return `<div class="card ${p.team}${isMe ? ' me' : ''}${p.isDead ? ' dead' : ''}" data-rk="${esc(pkey(p))}">
    <div class="c-head">
      <div class="champ"><img src="${CDN}${ver}/img/champion/${champKey(p)}.png" alt=""><span class="lvl">${p.level ?? 1}</span></div>
      <div class="c-id"><div class="c-name">${esc(pname(p))}</div><div class="c-champ">${esc(p.championName)}</div></div>
      <div class="c-sp"><div class="stack">${spellImg(sp.summonerSpellOne, p, 1)}${spellImg(sp.summonerSpellTwo, p, 2)}</div><div class="stack runes">${runeImg(p.runes && p.runes.keystone)}${runeImg(p.runes && p.runes.secondaryRuneTree)}</div></div>
    </div>
    <div class="c-live"><span class="kda">${s.kills ?? 0}<s> / </s><r>${s.deaths ?? 0}</r><s> / </s>${s.assists ?? 0}</span><span>KP ${pct(kp)}</span><span class="cspm" data-k="${esc(pkey(p))}">–</span></div>
    ${rankBlock(prof)}
    ${statBlock(prof, p)}
    <div class="c-champs">${champs}</div>
    <div class="c-items"><div class="items">${itemsHtml(p)}</div><div class="stat gold">${fmtK(itemValue(p))}<small>${t('objets', 'items')}</small></div></div>
    <div class="c-tags">${tg.map(tagHtml).join('')}</div>
  </div>`;
}

// ---- Conseils d'objets selon ton champion et la composition ennemie (regles, pas des winrates) ----
const HEALERS = new Set(['soraka', 'aatrox', 'vladimir', 'warwick', 'drmundo', 'sylas', 'swain', 'yuumi', 'nami', 'sona', 'seraphine', 'milio', 'olaf', 'briar', 'fiddlesticks', 'zac', 'trundle', 'gwen', 'kayn']);
const ADV_AD = {
  Tank: ['Plated Steelcaps', 'Frozen Heart', 'Thornmail', 'Randuin\'s Omen', 'Sunfire Aegis'],
  Fighter: ['Plated Steelcaps', 'Death\'s Dance', 'Frozen Heart', 'Sterak\'s Gage'],
  Marksman: ['Plated Steelcaps', 'Guardian Angel', 'Death\'s Dance'],
  Assassin: ['Plated Steelcaps', 'Death\'s Dance', 'Guardian Angel'],
  Mage: ['Plated Steelcaps', 'Zhonya\'s Hourglass', 'Frozen Heart'],
  Support: ['Plated Steelcaps', 'Frozen Heart', 'Locket of the Iron Solari', 'Knight\'s Vow']
};
const ADV_AP = {
  Tank: ['Mercury\'s Treads', 'Force of Nature', 'Spirit Visage', 'Kaenic Rookern'],
  Fighter: ['Mercury\'s Treads', 'Maw of Malmortius', 'Spirit Visage', 'Force of Nature'],
  Marksman: ['Mercury\'s Treads', 'Maw of Malmortius', 'Mercurial Scimitar'],
  Assassin: ['Mercury\'s Treads', 'Maw of Malmortius', 'Edge of Night'],
  Mage: ['Mercury\'s Treads', 'Banshee\'s Veil', 'Zhonya\'s Hourglass'],
  Support: ['Mercury\'s Treads', 'Banshee\'s Veil', 'Force of Nature']
};
function champData(p) { return champInfo[champKey(p).toLowerCase()] || champInfo[(p.championName || '').replace(/[^A-Za-z]/g, '').toLowerCase()]; }
function adviceFor(game, me) {
  const mine = game.allPlayers.find((p) => pname(p) === me);
  if (!mine || !itemNames || !Object.keys(champInfo).length) return null;
  const ci = champData(mine);
  if (!ci) return null;
  const foes = game.allPlayers.filter((p) => p.team !== mine.team);
  let ad = 0, ap = 0, tanks = 0, assassins = 0;
  const healers = [];
  foes.forEach((p) => {
    const c = champData(p);
    if (!c) return;
    const tot = (c.a + c.m) || 1; ad += c.a / tot; ap += c.m / tot;
    const role = (c.tags || [])[0];
    if (role === 'Tank') tanks++; if (role === 'Assassin') assassins++;
    if (HEALERS.has(champKey(p).toLowerCase())) healers.push(p.championName);
  });
  const sum = ad + ap || 1, adP = Math.round((ad / sum) * 100);
  const role = (ci.tags || [])[0] || 'Fighter';
  const phys = ci.a >= ci.m; // mon champion fait surtout des degats physiques
  const picks = [];
  const add = (name, why) => { if (!picks.some((x) => x.name === name)) picks.push({ name, why }); };
  const pool = adP >= 55 ? ADV_AD[role] : adP <= 45 ? ADV_AP[role] : [...(ADV_AD[role] || []).slice(0, 2), ...(ADV_AP[role] || []).slice(0, 2)];
  (pool || []).forEach((n, i) => add(n, adP >= 55 ? t(`${adP} % physique`, `${adP}% physical`) : adP <= 45 ? t(`${100 - adP} % magique`, `${100 - adP}% magic`) : t('Dégâts mixtes', 'Mixed damage')));
  if (healers.length) (phys ? ['Executioner\'s Calling', 'Mortal Reminder', 'Chempunk Chainsword'] : ['Morellonomicon', 'Oblivion Orb']).concat(role === 'Tank' ? ['Thornmail'] : []).slice(0, 2).forEach((n) => add(n, t('Anti-soins : ', 'Anti-heal: ') + healers.slice(0, 2).join(', ')));
  if (tanks >= 2) (phys ? ['Lord Dominik\'s Regards', 'Black Cleaver', 'Serylda\'s Grudge'] : ['Void Staff', 'Liandry\'s Torment']).slice(0, 2).forEach((n) => add(n, t(`${tanks} tanks en face`, `${tanks} enemy tanks`)));
  if (assassins >= 2 && (role === 'Mage' || role === 'Marksman' || role === 'Support')) add(role === 'Mage' ? 'Zhonya\'s Hourglass' : 'Guardian Angel', t(`${assassins} assassins en face`, `${assassins} enemy assassins`));
  const owned = new Set((mine.items || []).map((i) => i.itemID));
  const out = picks.map((x) => ({ ...x, id: itemNames[x.name.toLowerCase()] })).filter((x) => x.id && !owned.has(x.id)).slice(0, 6);
  const chips = [t(`${adP} % dégâts physiques`, `${adP}% physical damage`)];
  if (healers.length) chips.push(t('Soins : ', 'Healing: ') + healers.slice(0, 2).join(', '));
  if (tanks) chips.push(`${tanks} tank${tanks > 1 ? 's' : ''}`);
  if (assassins) chips.push(`${assassins} assassin${assassins > 1 ? 's' : ''}`);
  return { champ: mine.championName, chips, items: out };
}
let augMap = {};
window.api.augments().then((m) => { augMap = m || {}; lastAdviceHtml = ''; if (last) renderAdvice(last, lastMe); }).catch(() => {});
function augChip(x, mode) {
  const a = augMap[x.k] || {};
  // regles Riot : pas de resultats (winrate, place, tier) pour les augments, seulement le nombre de parties
  const stat = `${x.g} ${t('parties', 'games')}`, good = true, tier = '';
  return `<div class="aug r${a.r || 0}" title="${esc(a.n || 'Augment ' + x.k)} · ${stat}">${a.i ? `<img src="${esc(a.i)}" alt="">` : '<span class="ai"></span>'}<span class="an">${esc(a.n || 'Augment #' + x.k)}</span><small class="${good ? 'pos' : 'neg'}">${stat} · ${x.g}</small></div>`;
}
function arenaHtml(mine) {
  const d = builds && builds.arena;
  const label = d && d.mode === 'mayhem' ? 'ARAM Mayhem' : 'Arena';
  if (!d || d.g < 5) {
    const champ = esc(mine.championName), n = d ? d.matches : 0;
    return `<div class="adv-row adv-b"><div class="adv-l"><small class="muted">${t(`Pas encore assez de parties ${label} sur ${champ} ce patch (${n} parties analysées).`, `Not enough ${label} games on ${champ} this patch yet (${n} games analysed).`)}</small></div></div>`;
  }
  const head = d.mode === 'arena' ? t(`place moyenne ${d.pl} · ${d.f} % de 1res places`, `avg. place ${d.pl} · ${d.f}% 1st places`) : t(`${d.f} % de victoires`, `${d.f}% wins`);
  // regles Riot : pas de winrate d'objet en Arena / ARAM Mayhem, seulement le nombre de parties
  const items = (d.items || []).map((x) => `<div class="bi" title="${x.g} ${t('parties', 'games')}"><img src="${CDN}${ver}/img/item/${x.k}.png" alt=""><small>${x.g} ${t('p.', 'g.')}</small></div>`).join('');
  return `<div class="adv-row adv-b arena"><div class="adv-l"><b>${label} · ${esc(mine.championName)}</b><div class="adv-c"><span class="dc">${d.g} ${t('parties', 'games')} · ${head} · patch ${esc(d.patch)}</span></div></div></div>
    <div class="adv-row arena"><div class="adv-l"><b>${t('Augments les plus pris', 'Most picked augments')}</b><div class="augs">${(d.aug.pop || []).map((x) => augChip(x, d.mode)).join('')}</div></div></div>
    <div class="adv-i bset">${items}</div>`;
}
let lastAdviceHtml = '';
let builds = null, collectSt = null, lastMe = '';
const SPELL_ID = { 1: 'SummonerBoost', 3: 'SummonerExhaust', 4: 'SummonerFlash', 6: 'SummonerHaste', 7: 'SummonerHeal', 11: 'SummonerSmite', 12: 'SummonerTeleport', 14: 'SummonerDot', 21: 'SummonerBarrier', 32: 'SummonerSnowball' };
const runeUrl = (id) => (runeIcon[id] ? `${CDN.replace('cdn/', 'cdn/img/')}${runeIcon[id]}` : '');
function buildHtml(game, me) {
  const mine = game.allPlayers.find((p) => pname(p) === me);
  if (!mine) return '';
  if (builds && builds.down) return `<div class="adv-row adv-b"><div class="adv-l"><small class="muted">${t('Stats ATMapp indisponibles : serveur injoignable.', 'ATMapp stats unavailable: server unreachable.')} ${retryBtn()}</small></div></div>`;
  const gm = (game.gameData && game.gameData.gameMode) || '';
  if (/CHERRY|KIWI/.test(gm)) return arenaHtml(mine);
  const key = champKey(mine);
  const d = builds && builds.champs && builds.champs[key];
  if (!d || d.g < 10) {
    const n = collectSt ? collectSt.matches : 0;
    return `<div class="adv-row adv-b"><div class="adv-l"><small class="muted">${t(`${n} parties de haut rang analysées`, `${n} high-rank games analysed`)}${builds && builds.patch ? ' (patch ' + esc(builds.patch) + ')' : ''}. ${t('Pas encore assez de données sur', 'Not enough data yet on')} ${esc(mine.championName)}.</small></div></div>`;
  }
  const G = t('parties', 'games');
  const items = d.items.slice(0, 6).map((x) => `<div class="bi" title="${x.g} ${G}"><img src="${CDN}${ver}/img/item/${x.k}.png" alt=""><small class="${x.wr >= 50 ? 'pos' : 'neg'}">${pct(x.wr)}</small></div>`).join('');
  const keystone = d.keys[0] ? `<div class="bi" title="${d.keys[0].g} ${G}"><img class="rn" src="${runeUrl(d.keys[0].k)}" alt=""><small class="${d.keys[0].wr >= 50 ? 'pos' : 'neg'}">${pct(d.keys[0].wr)}</small></div>` : '';
  const sp = d.spells[0] ? (() => { const [x, y] = d.spells[0].k.split('-').map(Number); return `<div class="bi" title="${d.spells[0].g} ${G}"><span class="bs"><img src="${CDN}${ver}/img/spell/${SPELL_ID[x] || 'SummonerFlash'}.png" alt=""><img src="${CDN}${ver}/img/spell/${SPELL_ID[y] || 'SummonerFlash'}.png" alt=""></span><small class="${d.spells[0].wr >= 50 ? 'pos' : 'neg'}">${pct(d.spells[0].wr)}</small></div>`; })() : '';
  const sk = d.skills[0] ? `<div class="bi" title="${d.skills[0].g} ${G}"><b class="sk">${d.skills[0].k.split('').join(' › ')}</b><small class="${d.skills[0].wr >= 50 ? 'pos' : 'neg'}">${pct(d.skills[0].wr)}</small></div>` : '';
  const foe = game.allPlayers.find((p) => p.team !== mine.team && mine.position && p.position === mine.position);
  const vs = foe && d.vs && d.vs[champKey(foe)];
  const vsTxt = vs && vs.g >= 20 ? `<span class="dc">${t(`Face à ${esc(foe.championName)} :`, `Vs ${esc(foe.championName)}:`)} <b class="${vs.wr >= 50 ? 'pos' : 'neg'}">${pct(vs.wr)}</b> (${vs.g})</span>` : '';
  return `<div class="adv-row adv-b"><div class="adv-l"><b>${t('Build populaire', 'Popular build')} · ${esc(mine.championName)}</b><div class="adv-c"><span class="dc">${d.g} ${G} · ${pct(d.wr)} win · patch ${esc(builds.patch)}</span>${vsTxt}</div></div>
    <div class="adv-i bset">${keystone}${sp}${sk}<span class="sep"></span>${items}</div></div>`;
}
function renderAdvice(game, me) {
  const el = document.getElementById('advice');
  lastMe = me || lastMe;
  const a = game ? adviceFor(game, me) : null;
  let h = a && a.items.length
    ? `<div class="adv-row"><div class="adv-l"><b>${t('Contre cette équipe', 'Against this team')} · ${esc(a.champ)}</b><div class="adv-c">${a.chips.map((c) => `<span class="dc">${esc(c)}</span>`).join('')}</div></div>
       <div class="adv-i">${a.items.map((x) => `<div class="adv-it" title="${esc(x.name)} · ${esc(x.why)}"><img src="${CDN}${ver}/img/item/${x.id}.png" alt=""><span>${esc(x.name)}</span><small>${esc(x.why)}</small></div>`).join('')}</div></div>`
    : '';
  if (game) h += buildHtml(game, me);
  if (h !== lastAdviceHtml) { el.innerHTML = h; lastAdviceHtml = h; setTimeout(updateScrollbar, 0); }
}
let lastStruct = '';
function patchDom(oldP, newP) {
  const o = oldP.childNodes, n = newP.childNodes;
  if (o.length !== n.length) { oldP.replaceChildren(...[...n].map((x) => x.cloneNode(true))); return; }
  for (let i = 0; i < n.length; i++) {
    const a = o[i], b = n[i];
    if (a.nodeType !== b.nodeType || a.nodeName !== b.nodeName) { a.replaceWith(b.cloneNode(true)); continue; }
    if (a.nodeType === 3) { if (a.nodeValue !== b.nodeValue) a.nodeValue = b.nodeValue; continue; }
    if (a.nodeType !== 1) continue;
    if (a.isEqualNode(b)) continue;
    if (a.cloneNode(false).outerHTML !== b.cloneNode(false).outerHTML) { a.replaceWith(b.cloneNode(true)); continue; }
    patchDom(a, b);
  }
}
function render(game) {
  const panel = document.getElementById('panel');
  // quelques reponses vides de suite = la partie est finie ; une seule = simple coup de lag
  if (!game || !game.allPlayers || !game.allPlayers.length) {
    nullCount += 1;
    if (nullCount < 6) return;
    last = null; live = false; clock.api = -1;
    panel.classList.remove('live');
    document.getElementById('board').innerHTML = '';
    lastBoardHtml = ''; lastStruct = '';
    if (typeof extrasOnEnd === 'function') { try { extrasOnEnd(); } catch (e) { /* ignore */ } }
    renderAdvice(null);
    if (typeof layoutOnGame === 'function') layoutOnGame(null);
    document.getElementById('mygold').textContent = '';
    updateHeader(0);
    return;
  }
  nullCount = 0;
  last = game; live = true;
  isAram = !!(game.gameData && /ARAM/i.test(game.gameData.gameMode || ''));
  const time = (game.gameData && game.gameData.gameTime) || 0;
  syncClock(time);
  const me = game.activePlayer && (game.activePlayer.riotIdGameName || game.activePlayer.summonerName);
  const myP = game.allPlayers.find((p) => pname(p) === me);
  trackPurchases(game.allPlayers, time, myP && myP.team);
  game.allPlayers.forEach((p) => trackCs(p, time));
  // overlay masque (Ctrl+X) : on continue de suivre la partie (achats, CS, historique) sans rien redessiner
  if (window.__atmHidden) {
    lastMe = me || lastMe;
    if (typeof extrasOnGame === 'function') { try { extrasOnGame(game, me, myP, time); } catch (e) { /* ignore */ } }
    return;
  }

  // equipes : bleue/rouge, ou plusieurs duos en Arena (plus de 10 joueurs)
  const keys = ['ORDER', 'CHAOS'].concat([...new Set(game.allPlayers.map((p) => p.team))].filter((t) => t !== 'ORDER' && t !== 'CHAOS'));
  const isArena = /CHERRY|ARENA/i.test((game.gameData && game.gameData.gameMode) || '') || keys.length > 2;
  const present = keys.filter((t) => game.allPlayers.some((p) => p.team === t));
  const teams = present.map((tk, qi) => {
    const ps = game.allPlayers.filter((p) => p.team === tk);
    return {
      t: tk, ps,
      cls: isArena ? 'X' + (qi % 4) : tk,
      label: isArena ? `Duo ${qi + 1}` : tk === 'ORDER' ? t('Équipe bleue', 'Blue team') : t('Équipe rouge', 'Red team'),
      kills: ps.reduce((n, p) => n + ((p.scores && p.scores.kills) || 0), 0),
      gold: ps.reduce((n, p) => n + itemValue(p), 0)
    };
  }).filter((tm) => tm.ps.length);
  arenaMode = isArena;
  const many = game.allPlayers.length > 10;
  document.body.classList.toggle('many', many);
  const diff = teams.length === 2 ? teams[0].gold - teams[1].gold : 0;
  const boardHtml = teams.map((tm, i) => {
    const lead = (i === 0 ? diff : -diff);
    const leadTxt = teams.length === 2 && lead > 0 ? ` <b>+${fmtK(lead)}</b>` : '';
    const body = prefs.view === 'cards'
      ? `<div class="cardrow">${tm.ps.map((p) => cardHtml(p, me, tm.kills)).join('')}</div>`
      : tm.ps.map((p) => row(p, me, tm.kills)).join('');
    return `<section class="team ${tm.cls}"><h2>${tm.label} <small>${tm.kills} kills · ${fmtK(tm.gold)} ${t('en objets', 'in items')}${leadTxt}</small></h2>${many ? '' : draftHtml(tm.ps)}${body}</section>`;
  }).join('');
  // on ne reconstruit l'affichage que si quelque chose a change (evite le scintillement)
  if (boardHtml !== lastBoardHtml) {
    const boardEl2 = document.getElementById('board');
    const struct = teams.map((tm) => tm.t + ':' + tm.ps.map(pkey).join(',')).join('|') + prefs.view + many + isArena;
    if (struct === lastStruct && boardEl2.childNodes.length) {
      // meme composition : on ne remplace que les morceaux qui ont change (pas de scintillement, le defilement reste en place)
      const tpl = document.createElement('template');
      tpl.innerHTML = boardHtml;
      patchDom(boardEl2, tpl.content);
      setTimeout(updateScrollbar, 0);
    } else { boardEl2.innerHTML = boardHtml; lastStruct = struct; fitToWindow(); }
    lastBoardHtml = boardHtml;
  }
  if (typeof extrasOnGame === 'function') { try { extrasOnGame(game, me, myP, time); } catch (e) { /* ignore */ } }
  if (typeof layoutOnGame === 'function') { try { layoutOnGame(game, me); } catch (e) { /* ignore */ } }

  const feedHtml = feed.length
    ? feed.map((f) => `<div class="ev ${f.team}"><b>${esc(f.who)}</b> ${t('achète', 'buys')} ${esc(f.item)}<span>${f.price} ${t('or', 'gold')}</span><em class="ago" data-t="${f.t}"></em></div>`).join('')
    : `<div class="ev">${t('Les achats de tous les joueurs s\'affichent ici en direct.', 'Every player\'s purchases show up here live.')}</div>`;
  if (feedHtml !== lastFeedHtml) { document.getElementById('feed').innerHTML = feedHtml; lastFeedHtml = feedHtml; }

  const gold = game.activePlayer && game.activePlayer.currentGold;
  document.getElementById('mygold').textContent = typeof gold === 'number' ? t(`Ton or : ${Math.floor(gold)}`, `Your gold: ${Math.floor(gold)}`) : '';
  renderAdvice(game, me);
  panel.classList.add('live');
  tick();
}

function updateHeader(s) {
  const el = document.getElementById('mode');
  if (moveMode) setText(el, t('Mode déplacement', 'Move mode'));
  else setText(el, live ? `${t('Partie en cours', 'Game in progress')} · ${fmtT(s)}${canScroll ? t(' · molette (Ctrl enfoncé ou bord droit) ou PgUp/PgDn pour défiler', ' · mouse wheel (hold Ctrl or right edge) or PgUp/PgDn to scroll') : ''}` : t("En attente d'une partie", 'Waiting for a game'));
}

// Tout ce qui depend du temps est recalcule 4 fois par seconde, sans reconstruire l'affichage
let lastAlertHtml = '';
const ALERT_IC = {
  def: '<svg viewBox="0 0 24 24"><path d="M6 16V11a6 6 0 0 1 12 0v5l2 2H4z"/><path d="M10 21h4"/></svg>',
  bad: '<svg viewBox="0 0 24 24"><path d="M12 3 2 20h20z"/><path d="M12 10v4M12 17.5v.5"/></svg>',
  obj: '<svg viewBox="0 0 24 24"><path d="M5 21V4M5 4h11l-2 4 2 4H5"/></svg>',
  item: '<svg viewBox="0 0 24 24"><path d="M5 8h14l-1 12H6z"/><path d="M9 8a3 3 0 0 1 6 0"/></svg>',
  good: '<svg viewBox="0 0 24 24"><path d="m5 12 4 4 10-10"/></svg>',
};
function renderAlerts() {
  alerts = alerts.filter((a) => a.exp > Date.now());
  const key = alerts.map((a) => `${a.cls}|${a.txt}|${a.exp}`).join('\n');
  if (key === lastAlertHtml) return;
  lastAlertHtml = key;
  const now = Date.now();
  document.getElementById('alerts').innerHTML = alerts.map((a) => {
    if (!a.t0) a.t0 = now;
    const ic = ALERT_IC[(a.cls || '').split(' ').find((c) => ALERT_IC[c])] || ALERT_IC.def;
    return `<div class="al ${a.cls}" style="--d:${Math.max(500, a.exp - a.t0)}ms;--dl:-${now - a.t0}ms"><i>${ic}</i><span>${esc(a.txt)}</span></div>`;
  }).join('');
}
function tick() {
  if (window.__atmHidden) return; // overlay masque : rien a afficher
  renderAlerts();
  if (!live && !moveMode) { updateHeader(0); return; } // hors partie : seuls l'en-tete et les alertes comptent
  const gt = liveTime();
  document.querySelectorAll('.cspm').forEach((el) => {
    const tr = csTrack.get(el.dataset.k);
    const est = tr ? tr.v : 0;
    setText(el, gt >= 30 ? `${(est / (gt / 60)).toFixed(1)}/min` : '–');
  });
  document.querySelectorAll('.csn').forEach((el) => {
    setText(el, `${Math.floor(estimateCs(el.dataset.k, gt))} CS`);
  });
  document.querySelectorAll('.sp').forEach((el) => {
    const txt = cdText(el.dataset.k, gt);
    if (!txt && spellEnd.has(el.dataset.k)) spellEnd.delete(el.dataset.k);
    if (el.classList.contains('on') !== !!txt) el.classList.toggle('on', !!txt);
    setText(el.lastElementChild, txt);
  });
  document.querySelectorAll('.ago').forEach((el) => {
    const ago = Math.max(0, Math.round(gt - Number(el.dataset.t)));
    setText(el, t(`il y a ${ago} s`, `${ago}s ago`));
  });
  updateHeader(gt);
}
setInterval(tick, 500);

window.api.onMode((m) => {
  moveMode = m === 'deplacement';
  document.body.classList.toggle('move', moveMode);
  updateHeader(liveTime());
});
let itemGold = {};
window.api.onGame((g) => {
  if (g && g.allPlayers && Object.keys(itemGold).length) {
    g.allPlayers.forEach((p) => (p.items || []).forEach((i) => { const t = itemGold[i.itemID]; if (t != null) i.price = t; }));
  }
  render(g);
});
let lastShortcuts = null;
function showShortcuts(s) {
  lastShortcuts = s;
  const nice = (a) => (a ? a.replace('Control', 'Ctrl').replace('Shift', t('Maj', 'Shift')) : t('non disponible', 'unavailable'));
  document.getElementById('hint').textContent = t(
    `${nice(s.toggle)} masquer · ${nice(s.move)} déplacer · ${nice(s.quit)} quitter · ou clic droit sur l'icône ATM App près de l'horloge`,
    `${nice(s.toggle)} hide · ${nice(s.move)} move · ${nice(s.quit)} quit · or right-click the ATM App icon near the clock`);
}
window.api.onShortcuts(showShortcuts);

// Deplacement a la souris + boutons du mode deplacement
const panelEl = document.getElementById('panel');
let drag = null;
panelEl.addEventListener('pointerdown', (e) => {
  if (document.body.classList.contains('hud')) return; // facon DPM : on deplace les widgets un par un (hud.js)
  if (!moveMode || e.target.closest('button, input, label, select, textarea, a, [data-a], [data-f]')) return; // les controles restent cliquables
  drag = { x: e.screenX, y: e.screenY };
  panelEl.setPointerCapture(e.pointerId);
  window.api.dragStart();
});
panelEl.addEventListener('pointermove', (e) => { if (drag) window.api.dragMove(e.screenX - drag.x, e.screenY - drag.y); });
const endDrag = () => { if (drag) { drag = null; window.api.dragEnd(); } };
panelEl.addEventListener('pointerup', endDrag);
panelEl.addEventListener('pointercancel', endDrag);
const grip = document.getElementById('grip');
grip.addEventListener('mouseenter', () => window.api.capture(true));
grip.addEventListener('mouseleave', () => window.api.capture(false));
grip.addEventListener('click', () => window.api.toggleMove());
document.getElementById('btn-lock').addEventListener('click', () => window.api.lock());
document.getElementById('btn-hide').addEventListener('click', () => window.api.hide());
document.getElementById('btn-quit').addEventListener('click', () => window.api.quit());

window.api.ddragon().then((d) => {
  if (!d) return;
  ver = d.version;
  itemGold = d.itemGold || {};
  spellCd = d.spellCd || {};
  completeSet = new Set(d.completeItems || []);
  champInfo = d.champInfo || {};
  itemNames = d.itemNames || null;
  bootSet = new Set(d.boots || []);
  spellKeyName = d.spellKeys || {};
  d.runes.forEach((t) => {
    runeIcon[t.id] = t.icon;
    t.slots.forEach((s) => s.runes.forEach((r) => (runeIcon[r.id] = r.icon)));
  });
  lastBoardHtml = '';
  if (last) render(last);
});

// ---- Mode demo : partie fictive avec des achats et du CS qui arrivent en direct ----
window.api.isDemo().then(async (demo) => {
  if (!demo) return;
  const demoKind = await window.api.demoMode();
  const SP = (k) => ({ rawDisplayName: `GeneratedTip_SummonerSpell_${k}_DisplayName` });
  const IT = {
    3020: ["Sorcerer's Shoes", 1100], 3089: ["Rabadon's Deathcap", 3600], 3157: ["Zhonya's Hourglass", 3250],
    3340: ['Stealth Ward', 0], 3006: ["Berserker's Greaves", 1100], 3031: ['Infinity Edge', 3450],
    3116: ["Rylai's Crystal Scepter", 2600], 3153: ['Blade of the Ruined King', 3300], 3047: ['Plated Steelcaps', 1100],
    6653: ["Liandry's Torment", 3000], 3071: ['Black Cleaver', 3000], 3068: ['Sunfire Aegis', 2700], 1055: ["Doran's Blade", 450]
  };
  const mkItems = (ids) => ids.map((id, i) => ({ itemID: id, displayName: IT[id][0], price: IT[id][1], count: 1, slot: id === 3340 ? 6 : i }));
  const mk = (team, n, champ, raw, k, d, a, cs, ids, key, tree) => ({
    team, riotIdGameName: n, championName: champ, rawChampionName: 'game_character_displayname_' + raw,
    level: 9 + (k % 6), isDead: false, trueCs: cs, scores: { kills: k, deaths: d, assists: a, creepScore: Math.floor(cs / 10) * 10 },
    summonerSpells: { summonerSpellOne: SP('SummonerFlash'), summonerSpellTwo: SP('SummonerDot') },
    runes: { keystone: { id: key }, secondaryRuneTree: { id: tree } }, items: mkItems(ids)
  });
  const ME = t('Moi', 'Me'); // nom fige au lancement de la demo
  if (demoKind === 'arena') {
    // Apercu Arena : 8 duos de 2 joueurs, avec stats Arena et donnees de collecte factices
    const champs = [['Ahri', 'Ahri', 8112, 8200], ["Kai'Sa", 'Kaisa', 8008, 8300], ['Leona', 'Leona', 8439, 8300], ['Wukong', 'MonkeyKing', 8010, 8400], ['Ornn', 'Ornn', 8437, 8300], ['Zed', 'Zed', 8112, 8300], ['Jinx', 'Jinx', 8008, 8200], ['Thresh', 'Thresh', 8439, 8300]];
    const itemSets = [[3020, 3089, 3157], [3006, 3031], [3047, 3068], [3153, 3006, 3071], [3047, 3068, 3071], [3153, 3071], [3006, 3031, 3116], [3047]];
    const ps = [];
    for (let i = 0; i < 16; i++) {
      const c = champs[i % 8];
      ps.push(mk('T' + Math.floor(i / 2), i ? t('Joueur ', 'Player ') + (i + 1) : ME, c[0], c[1], (i * 3) % 9, (i * 2) % 6, (i * 5) % 11, 0, itemSets[i % 8], c[2], c[3]));
      ps[i].team = 'T' + Math.floor(i / 2);
    }
    serverDown = false;
    ps.forEach((p, i) => {
      const may = false;
      profiles[profKey(p)] = i % 6 === 5
        ? { special: 1700, loading: false, n: 0, arena: { n: 0 } }
        : { special: 1700, loading: false, n: 0, arena: { n: 3 + (i % 4) * 2, pl: +(2.1 + (i * 0.37) % 4.2).toFixed(1), f: (i * 7) % 40, wr: 45, champs: [{ name: champs[i % 8][1] === 'MonkeyKing' ? 'MonkeyKing' : champs[i % 8][1], g: 3, pl: +(2.5 + (i % 3)).toFixed(1), wr: 50 }, { name: 'Ahri', g: 2, pl: 4.5, wr: 0 }, { name: 'Zed', g: 1, pl: 1, wr: 100 }] } };
      void may;
    });
    showCollect({ matches: 18420, patch: '16.23', modes: { arena: 3715 }, active: true });
    builds = { patch: '16.23', matches: 18420, champs: {}, arena: { mode: 'arena', patch: '16.23', matches: 3715, g: 41, pl: 3.6, f: 19,
      aug: { pop: [{ k: 20, g: 30, pl: 3.2, f: 25 }, { k: 10, g: 22, pl: 3.9, f: 15 }, { k: 30, g: 18, pl: 4.4, f: 10 }, { k: 11, g: 12, pl: 3.1, f: 30 }], best: [{ k: 11, g: 12, pl: 3.1, f: 30 }, { k: 20, g: 30, pl: 3.2, f: 25 }, { k: 10, g: 22, pl: 3.9, f: 15 }] },
      items: [{ k: 3089, g: 20, pl: 3.3, f: 20 }, { k: 3157, g: 18, pl: 3.9, f: 12 }, { k: 3031, g: 15, pl: 3.5, f: 18 }] } };
    let tt = 420;
    const g = () => ({ activePlayer: { riotIdGameName: ME, currentGold: 900 }, gameData: { gameTime: tt, gameMode: 'CHERRY' }, allPlayers: ps });
    render(g());
    setInterval(() => { tt += 1; render(g()); }, 1000);
    return;
  }
  const players = [
    mk('ORDER', ME, 'Ahri', 'Ahri', 5, 2, 7, 132, [3020, 3089, 3340], 8112, 8200),
    mk('ORDER', t('Allié 2', 'Ally 2'), "Kai'Sa", 'Kaisa', 3, 4, 5, 150, [3006, 3031, 3340], 8008, 8300),
    mk('ORDER', t('Allié 3', 'Ally 3'), 'Leona', 'Leona', 1, 3, 11, 28, [3047, 3340], 8439, 8300),
    mk('ORDER', t('Allié 4', 'Ally 4'), 'Wukong', 'MonkeyKing', 6, 1, 4, 98, [3153, 3006, 3340], 8010, 8400),
    mk('ORDER', t('Allié 5', 'Ally 5'), 'Ornn', 'Ornn', 2, 2, 6, 140, [3047, 3340], 8437, 8300),
    mk('CHAOS', t('Ennemi 1', 'Enemy 1'), 'Zed', 'Zed', 8, 3, 2, 160, [3153, 3340], 8112, 8300),
    mk('CHAOS', t('Ennemi 2', 'Enemy 2'), 'Jinx', 'Jinx', 4, 5, 3, 171, [3006, 3031, 3340], 8008, 8200),
    mk('CHAOS', t('Ennemi 3', 'Enemy 3'), 'Thresh', 'Thresh', 0, 4, 9, 22, [3047, 3340], 8439, 8300),
    mk('CHAOS', t('Ennemi 4', 'Enemy 4'), 'Lee Sin', 'LeeSin', 3, 5, 5, 88, [3153, 3340], 8010, 8400),
    mk('CHAOS', t('Ennemi 5', 'Enemy 5'), 'Garen', 'Garen', 2, 3, 1, 135, [3153, 3006, 3340], 8010, 8400)
  ];
  const script = [[0, 3157], [6, 3071], [2, 6653], [5, 3068], [1, 3116], [8, 3031], [0, 3116], [3, 3071]];
  let time = 1260, gold = 350, step = 0;
  // un rang different par joueur pour voir tous les badges
  const DEMO_RANKS = [['IRON', 'IV'], ['BRONZE', 'III'], ['SILVER', 'II'], ['GOLD', 'I'], ['PLATINUM', 'IV'], ['EMERALD', 'II'], ['DIAMOND', 'III'], ['MASTER', ''], ['GRANDMASTER', ''], ['CHALLENGER', '']];
  // chaque joueur a des stats differentes (lp, victoires, % de victoire, KDA, MVP...)
  const D = [
    { lp: 12, W: 48, L: 61, w: 3, kda: 1.4, k: 4.2, d: 6.1, a: 5.0, place: 6.2, mvp: 0, ace: 0, cs: 4.1, dm: .17, vis: .6 },
    { lp: 87, W: 132, L: 119, w: 5, kda: 2.3, k: 5.6, d: 5.4, a: 6.8, place: 5.4, mvp: 1, ace: 0, cs: 5.0, dm: .19, vis: 1.0 },
    { lp: 45, W: 210, L: 187, w: 6, kda: 2.9, k: 6.1, d: 4.7, a: 7.4, place: 4.9, mvp: 2, ace: 1, cs: 5.9, dm: .21, vis: 1.3 },
    { lp: 3, W: 96, L: 71, w: 7, kda: 3.6, k: 7.4, d: 4.1, a: 7.5, place: 4.1, mvp: 3, ace: 1, cs: 6.6, dm: .24, vis: 1.1 },
    { lp: 68, W: 305, L: 322, w: 4, kda: 1.9, k: 3.1, d: 5.8, a: 8.2, place: 5.6, mvp: 1, ace: 0, cs: 1.8, dm: .12, vis: 2.4 },
    { lp: 29, W: 177, L: 140, w: 6, kda: 3.1, k: 6.6, d: 4.4, a: 7.1, place: 4.5, mvp: 2, ace: 2, cs: 7.0, dm: .26, vis: 1.0 },
    { lp: 91, W: 410, L: 352, w: 8, kda: 4.4, k: 8.9, d: 3.2, a: 5.3, place: 3.4, mvp: 5, ace: 2, cs: 7.8, dm: .29, vis: .9 },
    { lp: 154, W: 520, L: 473, w: 5, kda: 3.0, k: 5.8, d: 4.5, a: 7.9, place: 4.6, mvp: 3, ace: 1, cs: 6.1, dm: .22, vis: 1.7 },
    { lp: 410, W: 688, L: 604, w: 2, kda: 2.2, k: 4.9, d: 6.0, a: 8.4, place: 5.8, mvp: 0, ace: 1, cs: 5.2, dm: .18, vis: 1.5 },
    { lp: 1126, W: 902, L: 690, w: 9, kda: 5.1, k: 9.8, d: 2.9, a: 6.2, place: 2.9, mvp: 6, ace: 3, cs: 8.4, dm: .31, vis: 1.2 }
  ];
  const SEQ = (w) => Array.from({ length: 10 }, (_, q) => ((q * 7 + w * 3) % 10) < w ? 1 : 0);
  players.forEach((p, i) => {
    const s = D[i], nm = p.championName.replace(/[^A-Za-z]/g, '');
    profiles[profKey(p)] = { name: p.riotIdGameName, tier: DEMO_RANKS[i][0], div: DEMO_RANKS[i][1], lp: s.lp, wins: s.W, losses: s.L, n: 10, w: s.w, wr: Math.round(s.w * 10), kda: s.kda, k: s.k, d: s.d, a: s.a, place: s.place, mvp: s.mvp, ace: s.ace,
      seq: SEQ(s.w), champCount: { [nm]: (i * 3) % 11 }, csPm: s.cs, dmShare: s.dm, visPm: s.vis,
      champs: [{ name: nm, g: 2 + (i % 5) * 2, wr: 35 + (i * 11) % 60, kda: +(1.2 + (i % 4) * .9).toFixed(1) }, { name: ['Fiora', 'Ahri', 'Jinx', 'Zed'][i % 4], g: 2 + (i % 3), wr: 25 + (i * 17) % 70, kda: +(1 + (i % 3) * .7).toFixed(1) }, { name: ['Ahri', 'Lux', 'Yasuo', 'Sett'][i % 4], g: 2, wr: 50, kda: 1.1 }] };
  });
  showCollect({ matches: 18420, patch: '16.23', modes: { arena: 3715 }, active: true });
  const game = () => ({ activePlayer: { riotIdGameName: ME, currentGold: gold }, gameData: { gameTime: time }, allPlayers: players });
  render(game());
  setInterval(() => {
    time += 1; gold += 4;
    // un last-hit de temps en temps ; comme dans le vrai jeu, seule la dizaine est visible
    players.forEach((p, i) => { if (i !== 2 && i !== 7 && Math.random() < 0.12) p.trueCs += 1; p.scores.creepScore = Math.floor(p.trueCs / 10) * 10; });
    render(game());
  }, 1000);
  setInterval(() => {
    const [who, id] = script[step % script.length];
    step += 1;
    const p = players[who];
    const slot = [0, 1, 2, 3, 4, 5].find((s) => !p.items.some((i) => i.slot === s));
    if (slot === undefined) p.items.shift();
    p.items.push({ itemID: id, displayName: IT[id][0], price: IT[id][1], count: 1, slot: slot === undefined ? 0 : slot });
    if (who === 0) gold = Math.max(0, gold - IT[id][1]);
    render(game());
  }, 4000);
});

// Clics sur les icones de sorts (l'overlay laisse passer la souris sauf au-dessus d'une icone)
let capOn = false;
const setCap = (on) => { if (on !== capOn) { capOn = on; window.api.capture(on); } };
boardEl.addEventListener('mousemove', (e) => setCap(!!(e.target.closest && e.target.closest('.sp'))));
boardEl.addEventListener('mouseleave', () => setCap(false));
function findPlayer(k) { return last && last.allPlayers ? last.allPlayers.find((p) => pkey(p) === k) : null; }

// F6 = flash du joueur survole, F7 = son autre sort (touches lues meme pendant la partie)
let hoverRow = '';
boardEl.addEventListener('mousemove', (e) => { const row = e.target.closest && e.target.closest('.row, .card'); hoverRow = row ? row.dataset.rk : ''; });
boardEl.addEventListener('mouseleave', () => { hoverRow = ''; });
window.api.onHotSpell((n) => {
  if (n === 9) { toggleView(); return; }
  if (n === 10) { toggleLadder(); return; }
  return; // F6 / F7 (chrono des sorts adverses) retires : interdit par les regles Riot
  const p = hoverRow && findPlayer(hoverRow);
  if (!p) return;
  const sp = p.summonerSpells || {};
  const keys = [spellKey(sp.summonerSpellOne), spellKey(sp.summonerSpellTwo)];
  let slot = n;
  const fl = keys.indexOf('SummonerFlash');
  if (fl >= 0) slot = n === 1 ? fl + 1 : 2 - fl;
  const k = `${pkey(p)}|${slot}`;
  const t = liveTime();
  if (cdText(k, t)) spellEnd.delete(k); else spellEnd.set(k, t + cdFor(p, keys[slot - 1]));
  lastBoardHtml = '';
  if (last) render(last);
  tick();
});

// Taille et transparence (boutons visibles en mode deplacement, Ctrl+P)
let prefs = { scale: 1, opacity: 1, view: 'cards', features: {} };
// La fenetre ne peut pas defiler (elle laisse passer la souris) : avec plus de 10 joueurs, on reduit tout pour que ca tienne
let autoFit = 1; // plus de reduction automatique : au-dela de 10 joueurs on defile (PgUp / PgDn ou molette en mode deplacement)
let canScroll = false;
function updateScrollbar() {
  const de = document.documentElement, vh = window.innerHeight, h = de.scrollHeight;
  const cs = h > vh + 4;
  if (cs !== canScroll) window.api.canScroll(cs);
  canScroll = cs;
  let bar = document.getElementById('sbar');
  if (!bar) { bar = document.createElement('div'); bar.id = 'sbar'; document.body.appendChild(bar); }
  if (!canScroll) { bar.style.display = 'none'; return; }
  const th = Math.max(30, (vh * vh) / h);
  bar.style.display = 'block'; bar.style.height = th + 'px';
  bar.style.top = (de.scrollTop / (h - vh)) * (vh - th) + 'px';
}
function fitToWindow() { autoFit = 1; document.body.style.zoom = document.body.classList.contains('hud') ? 1 : prefs.scale; setTimeout(updateScrollbar, 0); }
// Defilement fluide : chaque cran de molette (ou PgUp/PgDn) deplace une cible, et la page glisse vers elle image par image
let scrollPos = 0, scrollTarget = 0, scrollRaf = 0;
function scrollStep() {
  const de = document.documentElement;
  if (Math.abs(de.scrollTop - Math.round(scrollPos)) > 2) scrollPos = de.scrollTop; // la page a bouge d'elle-meme (changement de vue)
  const diff = scrollTarget - scrollPos;
  if (Math.abs(diff) < 0.5) { scrollPos = scrollTarget; window.scrollTo(0, scrollPos); scrollRaf = 0; updateScrollbar(); return; }
  scrollPos += diff * 0.2; // ralentit en arrivant
  window.scrollTo(0, scrollPos);
  updateScrollbar();
  scrollRaf = requestAnimationFrame(scrollStep);
}
function scrollBoard(d, px) {
  const de = document.documentElement;
  const max = Math.max(0, de.scrollHeight - window.innerHeight);
  if (!scrollRaf) { scrollPos = de.scrollTop; scrollTarget = scrollPos; }
  scrollTarget = Math.max(0, Math.min(max, scrollTarget + (px != null ? px : d * 90)));
  if (!scrollRaf) scrollRaf = requestAnimationFrame(scrollStep);
}
// molette : on garde l'amplitude reelle (pave tactile = petits pas, molette = ~100 px par cran)
window.addEventListener('wheel', (e) => { scrollBoard(0, Math.max(-240, Math.min(240, e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY))); }, { passive: true });
window.addEventListener('scroll', updateScrollbar);
window.api.onScroll((d) => scrollBoard(d));
function applyPrefs() {
  const hud = !prefs.features || prefs.features.hud !== false;
  document.body.style.zoom = hud ? 1 : prefs.scale * autoFit; // facon DPM : la taille s'applique a chaque widget
  document.body.style.setProperty('--hs', prefs.scale);
  document.getElementById('panel').style.opacity = prefs.opacity;
  document.body.classList.toggle('cards', prefs.view === 'cards');
  lastBoardHtml = '';
  if (last) render(last);
}
window.api.onPrefs((p) => { prefs = Object.assign(prefs, p); applyPrefs(); });
const changePref = (k, d, lo, hi) => { prefs[k] = Math.round(Math.min(hi, Math.max(lo, prefs[k] + d)) * 100) / 100; applyPrefs(); window.api.setPrefs(prefs); };
document.getElementById('sz-').addEventListener('click', () => changePref('scale', -0.1, 0.6, 1.4));
document.getElementById('sz+').addEventListener('click', () => changePref('scale', 0.1, 0.6, 1.4));
document.getElementById('op-').addEventListener('click', () => changePref('opacity', -0.1, 0.4, 1));
document.getElementById('op+').addEventListener('click', () => changePref('opacity', 0.1, 0.4, 1));

function toggleView() { prefs.view = prefs.view === 'cards' ? 'table' : 'cards'; applyPrefs(); window.api.setPrefs(prefs); }
document.getElementById('btn-view').addEventListener('click', toggleView);
applyPrefs();

// Etat de la collecte et donnees de build
function showCollect(s) {
  collectSt = s;
  const el = document.getElementById('collect');
  if (!s) { el.textContent = ''; return; }
  if (s.down) { el.innerHTML = `${unreachable()} ${retryBtn()}`; return; }
  const m = s.modes || {};
  const counts = `<span class="cb">${t('Classées', 'Ranked')} <b>${nf(s.matches)}</b></span> <span class="cb ar">Arena <b>${nf(m.arena)}</b></span>${m.mayhem ? ` <span class="cb">Mayhem <b>${nf(m.mayhem)}</b></span>` : ''}`;
  // PC joueur : stats lues sur le serveur ATMapp, pas de collecte locale
  if (s.remote) { el.innerHTML = `<span class="cl">${t('Stats ATMapp', 'ATMapp stats')}</span>${s.patch ? ` <span class="cb">patch <b>${esc(s.patch)}</b></span>` : ''} ${counts}`; return; }
  el.innerHTML = s.matches || m.arena || m.mayhem
    ? `<span class="cl">${t('Collecte', 'Collector')}${s.active ? '' : t(' (en pause)', ' (paused)')}</span> ${counts}`
    : (s.active ? t('Collecte…', 'Collecting…') : '');
}
window.api.onCollect(showCollect);
// des l'ouverture : on affiche les totaux deja enregistres, sans attendre la premiere mise a jour
if (window.api.collectStatus) window.api.collectStatus().then((s) => { if (s && !collectSt) showCollect(s); }).catch(() => {});
window.api.onBuilds((d) => { builds = d; lastAdviceHtml = ''; if (last) renderAdvice(last, lastMe); });

// Classement des meilleurs joueurs (Challenger), calcule par DPMapp
let ladderOn = false, ladderTimer = null;
async function loadLadder() {
  const rows = await window.api.ladder().catch(() => null);
  const el = document.getElementById('ladder');
  const head = `<h2>${t('Classement Challenger', 'Challenger ladder')} <small>${t('Données Riot via le serveur ATMapp', 'Riot data via the ATMapp server')}</small></h2>`;
  if (!rows) { el.innerHTML = head + `<p class="muted">${unreachable()} ${retryBtn()}</p>`; return; }
  if (!rows.length) { el.innerHTML = head + `<p class="muted">${t('Classement indisponible pour le moment.', 'Ladder not available right now.')}</p>`; return; }
  el.innerHTML = head + `<div class="lad">${rows.slice(0, 50).map((x) => `<div class="lr${x.rank <= 3 ? ' top' : ''}"><span class="lk">${x.rank}</span><span class="ln">${x.name ? esc(x.name) + (x.tag ? '<small>#' + esc(x.tag) + '</small>' : '') : '—'}</span><span class="lp">${x.lp} LP</span><span class="lw ${x.wr >= 50 ? 'pos' : 'neg'}">${pct(x.wr)}<small>${wl(x.w, x.l)}</small></span><span class="lc">${(x.champs || []).map((c) => `<img src="${CDN}${ver}/img/champion/${esc(c.n)}.png" title="${esc(c.n)} · ${c.g}" alt="">`).join('')}</span></div>`).join('')}</div>`;
}
function toggleLadder() {
  ladderOn = !ladderOn;
  document.body.classList.toggle('ladder', ladderOn);
  clearInterval(ladderTimer);
  if (ladderOn) { loadLadder(); ladderTimer = setInterval(loadLadder, 30000); }
}
document.getElementById('btn-ladder').addEventListener('click', toggleLadder);

document.addEventListener('click', (e) => { if (e.target.closest('[data-a="retry"]')) window.api.retry(); });
// changement de langue : on vide les caches et on redessine tout ce qui contient du texte
window.addEventListener('langchange', () => {
  lastBoardHtml = ''; lastFeedHtml = ''; lastAdviceHtml = ''; lastAlertHtml = '';
  if (last) render(last);
  showCollect(collectSt);
  if (ladderOn) loadLadder();
  if (lastShortcuts) showShortcuts(lastShortcuts);
  refreshTip();
  updateHeader(liveTime());
});
