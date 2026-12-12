// ATM : interface du site (sans framework). Pages : accueil, profil (bilan, matchups, parties, champions, Wrapped), duel, en direct.
const $ = (s, el = document) => el.querySelector(s);
const view = $('#view');
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const nf = (n, d = 0) => (n == null ? '–' : Number(n).toLocaleString('fr-FR', { minimumFractionDigits: d, maximumFractionDigits: d }).replace(/\u202f/g, '\u00a0'));
const sg = (n, d = 0) => (n == null ? '–' : (n > 0 ? '+' : n < 0 ? '−' : '') + nf(Math.abs(n), d));
const tone = (n) => (n == null ? '' : n > 0 ? 'win-t' : n < 0 ? 'loss-t' : '');
const img = (kind, id) => (id ? `/api/img/${kind}/${encodeURIComponent(id)}.png` : '');
const champImg = (id, cls = '') => `<img class="${cls}" src="${img('champion', id)}" alt="" loading="lazy">`;
document.addEventListener('error', (e) => { if (e.target.tagName === 'IMG') e.target.classList.add('broken'); }, true);

const TIER = { IRON: 'Fer', BRONZE: 'Bronze', SILVER: 'Argent', GOLD: 'Or', PLATINUM: 'Platine', EMERALD: 'Émeraude', DIAMOND: 'Diamant', MASTER: 'Maître', GRANDMASTER: 'Grand maître', CHALLENGER: 'Challenger' };
const TIER_N = { IRON: 0, BRONZE: 4, SILVER: 8, GOLD: 12, PLATINUM: 16, EMERALD: 20, DIAMOND: 24, MASTER: 28, GRANDMASTER: 29, CHALLENGER: 30 };
const DIV_N = { IV: 0, III: 1, II: 2, I: 3 };
const ARCH = { Tank: 'Tanks', Fighter: 'Combattants', Assassin: 'Assassins', Mage: 'Mages', Marksman: 'Tireurs', Support: 'Supports' };
const REG = { euw1: 'EUW', eun1: 'EUNE', na1: 'NA', kr: 'KR', br1: 'BR', la1: 'LAN', la2: 'LAS', oc1: 'OCE', tr1: 'TR', ru: 'RU', jp1: 'JP', me1: 'ME', sg2: 'SG', tw2: 'TW', vn2: 'VN' };
const apex = (t) => /MASTER|CHALLENGER/.test(t || '');
const rankTxt = (r) => (r && r.tier ? `${TIER[r.tier] || r.tier}${apex(r.tier) ? '' : ' ' + r.div} · ${nf(r.lp)} LP` : 'Non classé');
const rankImg = (t) => (t ? `<img src="/ranks/${t}.png" alt="">` : '');
const ago = (ts) => {
  const m = Math.max(1, Math.round((Date.now() - ts) / 60000));
  if (m < 60) return `il y a ${m} min`;
  const h = Math.round(m / 60);
  if (h < 48) return `il y a ${h} h`;
  return `il y a ${Math.round(h / 24)} j`;
};

let status = { demo: false, key: true, regions: Object.keys(REG) };
let region = localStorage.getItem('atm-region') || 'euw1';
try { region = localStorage.getItem('atm-region') || 'euw1'; } catch (e) { /* stockage indisponible */ }
const plur = (n, w) => `${nf(n || 0)} ${w}${(n || 0) > 1 ? 's' : ''}`;
const setRegion = (r) => { region = r; try { localStorage.setItem('atm-region', r); } catch (e) { /* ignore */ } };
const regionOptions = () => Object.keys(REG).map((r) => `<option value="${r}"${r === region ? ' selected' : ''}>${REG[r]}</option>`).join('');

// ---- chemins : #/p/euw1/Nom/TAG ----
const idPath = (id) => { const [n, t] = id.split('#'); return `${encodeURIComponent(n.trim())}/${encodeURIComponent((t || '').trim())}`; };
const go = (h) => { if (location.hash === h) route(); else location.hash = h; };
function readId(form) {
  const v = form.id.value.trim();
  if (!/^.{1,32}#.{1,8}$/.test(v)) { form.id.setCustomValidity('Écris le Riot ID complet : Pseudo#TAG'); form.id.reportValidity(); return null; }
  form.id.setCustomValidity('');
  return v;
}

// ---------------------------------------------------------------- profils consultes recemment (sur ce navigateur)
const RECENT_KEY = 'atm-recent';
function recents() { try { return JSON.parse(localStorage.getItem(RECENT_KEY) || '[]'); } catch (e) { return []; } }
function addRecent(p) {
  try {
    const k = (x) => `${x.region}|${x.name}#${x.tag}`.toLowerCase();
    const list = [p].concat(recents().filter((x) => k(x) !== k(p))).slice(0, 8);
    localStorage.setItem(RECENT_KEY, JSON.stringify(list));
  } catch (e) { /* stockage indisponible */ }
}
const avatar = (icon, name) => (icon != null ? `<img src="${img('profileicon', icon)}" alt="">` : `<span class="ini">${esc((name || '?').slice(0, 1).toUpperCase())}</span>`);
const rankShort = (t, d) => (t ? `${TIER[t] || t}${apex(t) ? '' : ' ' + (d || '')}` : '');

// ---------------------------------------------------------------- suggestions pendant la frappe
function attachSuggest(input, pick) {
  document.querySelectorAll('.sugg').forEach((b) => { if (!b.__input || !b.__input.isConnected) b.remove(); }); // listes des pages precedentes
  const box = document.createElement('div');
  box.__input = input;
  box.className = 'sugg'; box.hidden = true; box.setAttribute('role', 'listbox');
  document.body.appendChild(box);
  let items = [], active = -1, timer = 0, ctl = null, title = '';
  const place = () => { const r = (input.form || input).getBoundingClientRect(); box.style.left = r.left + 'px'; box.style.top = r.bottom + 6 + 'px'; box.style.width = Math.max(300, r.width) + 'px'; };
  const regionNow = () => (input.form && input.form.region ? input.form.region.value : region);
  const draw = () => {
    if (!items.length) { box.hidden = true; return; }
    place();
    box.innerHTML = (title ? `<div class="sg-t">${title}</div>` : '') + items.map((p, i) => p.kind === 'champ'
      ? `<button type="button" class="sg${i === active ? ' on' : ''}" data-i="${i}" role="option"><span class="av">${champImg(p.id)}</span><span class="nm"><b>${esc(p.name)}</b><small>champion · build et tierlist</small></span><span class="rk"></span></button>`
      : p.kind === 'pro'
        ? `<button type="button" class="sg${i === active ? ' on' : ''}" data-i="${i}" role="option"><span class="av pro">PRO</span><span class="nm"><b>${esc(p.name)}</b><small>${esc(p.team)}</small></span><span class="rk">${esc(p.role || '')}</span></button>`
        : `<button type="button" class="sg${i === active ? ' on' : ''}" data-i="${i}" role="option">
      <span class="av">${avatar(p.icon, p.name)}</span><span class="nm"><b>${esc(p.name)}</b><small>#${esc(p.tag)}</small></span>
      <span class="rk">${esc(rankShort(p.tier, p.div))}${p.level ? `<small>niv. ${nf(p.level)}</small>` : ''}</span></button>`).join('');
    box.hidden = false;
  };
  const showRecent = () => {
    const reg = regionNow();
    items = recents().filter((p) => !p.region || p.region === reg); title = items.length ? 'Consultés récemment' : ''; active = -1; draw();
  };
  const fetchList = async (q) => {
    if (ctl) ctl.abort();
    ctl = new AbortController();
    try {
      const r = await fetch(`/api/search?region=${regionNow()}&q=${encodeURIComponent(q)}`, { signal: ctl.signal });
      items = r.ok ? await r.json() : []; title = ''; active = -1;
      if (input.dataset.global && typeof globalExtras === 'function') items = globalExtras(q).concat(items);
      if (input.value.trim() === q) draw();
    } catch (e) { /* frappe suivante */ }
  };
  input.addEventListener('input', () => {
    const q = input.value.trim();
    clearTimeout(timer);
    if (!q) { showRecent(); return; }
    if (q.length < 2) { box.hidden = true; return; }
    timer = setTimeout(() => fetchList(q), 180);
  });
  input.addEventListener('focus', () => { if (!input.value.trim()) showRecent(); });
  input.addEventListener('blur', () => setTimeout(() => { box.hidden = true; }, 150));
  input.addEventListener('keydown', (e) => {
    if (box.hidden || !items.length) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); active = (active + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length; draw(); }
    else if (e.key === 'Enter' && active >= 0) { e.preventDefault(); choose(items[active]); }
    else if (e.key === 'Escape') box.hidden = true;
  });
  box.addEventListener('mousedown', (e) => {
    const b = e.target.closest('.sg');
    if (b) { e.preventDefault(); choose(items[Number(b.dataset.i)]); }
  });
  const choose = (p) => {
    box.hidden = true;
    if (p.kind === 'champ') { input.value = ''; go(`#/champion/${encodeURIComponent(p.id)}/ranked`); return; }
    if (p.kind === 'pro') { input.value = ''; go(`#/pros/${p.league}`); return; }
    input.value = `${p.name}#${p.tag}`; pick(p, p.region || regionNow());
  };
  addEventListener('resize', () => { if (!box.hidden) place(); });
  addEventListener('scroll', () => { if (!box.hidden) place(); }, { passive: true });
}

/** Banniere : splash art d'un skin au hasard du champion, qui apparait en fondu. */
async function banner(el, champ) {
  if (!el || !champ) return;
  el.classList.add('banner');
  try {
    const r = await fetch(`/api/splash/${encodeURIComponent(champ)}?r=${Date.now()}`);
    if (!r.ok || !el.isConnected) return;
    const url = URL.createObjectURL(await r.blob());
    const name = decodeURIComponent(r.headers.get('x-skin') || '');
    const img = new Image();
    img.className = 'bg'; img.alt = '';
    img.onload = () => { el.prepend(img); requestAnimationFrame(() => requestAnimationFrame(() => img.classList.add('in'))); if (name) el.insertAdjacentHTML('beforeend', `<span class="skin">${esc(name)}</span>`); };
    img.src = url;
  } catch (e) { /* pas de banniere : le degrade reste */ }
}

// Numero de la page affichee : une reponse qui arrive apres un changement de page est ignoree
// (sinon l'ancienne page s'ecrit par-dessus la nouvelle). `keep` : donnees partagees, toujours livrees.
let NAV = 0;
const STALE = () => new Promise(() => {});
// Reponses gardees en memoire 2 min : revenir sur une page (ou l'ouvrir apres un survol) est instantane.
const API_KEEP = /^\/api\/(tierlist|champion|matchup2|otp|videos|ladder|pros|studio|dd)\b/;
const apiMem = new Map(), apiFly = new Map();
function apiWarm(path) {
  if (!API_KEEP.test(path)) return null;
  const m = apiMem.get(path);
  if (m && Date.now() - m.at < 120000) return Promise.resolve(m.j);
  if (apiFly.has(path)) return apiFly.get(path);
  const p = fetch(path).then((r) => r.json()).then((j) => { if (j && !j.error) apiMem.set(path, { at: Date.now(), j }); return j; }).finally(() => apiFly.delete(path));
  apiFly.set(path, p);
  return p;
}
async function api(path, keep) {
  const my = NAV;
  if (API_KEEP.test(path)) {
    const m = apiMem.get(path);
    if (m && Date.now() - m.at < 120000) return m.j;
    if (apiFly.has(path)) {
      const j = await apiFly.get(path).catch(() => null);
      if (!keep && my !== NAV) return STALE();
      if (j && !j.error) return j;
    }
  }
  let r, j;
  try {
    r = await fetch(path);
    j = await r.json().catch(() => ({ error: `Le serveur ATMapp n'est pas à jour (erreur ${r.status}) : ferme sa fenêtre noire et relance site.bat.` }));
  } catch (e) {
    if (!keep && my !== NAV) return STALE();
    throw e;
  }
  if (!keep && my !== NAV) return STALE();
  if (!r.ok || j.error) throw new Error(j.error || `Erreur ${r.status}`);
  if (API_KEEP.test(path)) apiMem.set(path, { at: Date.now(), j });
  return j;
}
let navLoad = null;
function loading(title, line) {
  // changement de page : l'ancienne reste affichee ; on garde le message pour le cas ou ca dure
  if (navPending && view.childElementCount) { navLoad = [title, line]; return; }
  view.innerHTML = `<div class="loading"><h2>${esc(title)}</h2><p>${esc(line)}</p><div class="bar"><i></i></div></div>`;
}
function problem(title, msg, back = true) {
  view.innerHTML = `<div class="problem"><h2>${esc(title)}</h2><p>${esc(msg)}</p>${back ? '<p><a class="btn ghost" href="#/search">Faire une autre recherche</a></p>' : ''}</div>`;
}

// ---------------------------------------------------------------- accueil
function home() {
  document.body.classList.add('home');
  const ex = status.demo ? `<p class="examples">Mode démo, essaie : ${['Wardless#EUW', 'Faker du 93#EUW', 'Pingu Flash#EUW'].map((x) => `<button type="button" data-ex="${esc(x)}">${esc(x)}</button>`).join('')}</p>` : '';
  view.innerHTML = `<section class="hero">
    <h1 class="logo-h"><img src="/logo-full.png" alt="ATMapp"></h1>
    <form class="big-search" id="homeSearch" autocomplete="off">
      <select name="region" aria-label="Serveur">${regionOptions()}</select>
      <input name="id" placeholder="Rechercher un joueur : Pseudo#TAG" aria-label="Riot ID" autofocus>
      <button type="submit">Rechercher</button>
    </form>${ex}</section>
    <section class="widgets"><div class="widget" id="wRanked"></div><div class="widget" id="wArena"></div></section>`;
  const f = $('#homeSearch');
  attachSuggest(f.id, (p, reg) => { setRegion(reg); go(`#/p/${reg}/${idPath(p.name + '#' + p.tag)}`); });
  const rec = recents();
  if (rec.length) f.insertAdjacentHTML('afterend', `<div class="recent"><span>Consultés récemment</span>${rec.map((p) => `<a href="#/p/${p.region}/${idPath(p.name + '#' + p.tag)}"><span class="av">${avatar(p.icon, p.name)}</span>${esc(p.name)}<small>#${esc(p.tag)}</small></a>`).join('')}</div>`);
  f.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(f); if (id) { setRegion(f.region.value); go(`#/p/${region}/${idPath(id)}`); } });
  view.querySelectorAll('[data-ex]').forEach((b) => b.addEventListener('click', () => go(`#/p/${region}/${idPath(b.dataset.ex)}`)));
  tierData('ranked').then((d) => { if (d.champs[0]) banner($('.hero'), d.champs[0].champ); }).catch(() => {});
  widget($('#wRanked'), 'ranked');
  // Arena hors du jeu : la tierlist ARAM a la place
  widget($('#wArena'), status.modes && status.modes.arena && !status.modes.arena.current ? 'aram' : 'arena');
}
async function widget(el, mode) {
  let d;
  try { d = await tierData(mode); } catch (e) { el.innerHTML = `<p class="muted">${esc(e.message)}</p>`; return; }
  if (!d.champs.length) { el.innerHTML = `<a class="w-title" href="#/tierlist/${mode}">${MODES[mode]} : pas encore de données</a><p class="muted">La collecte d'ATMapp remplit cette liste au fil des parties.</p>`; return; }
  const arena = mode === 'arena';
  el.innerHTML = `<a class="w-title" href="#/tierlist/${mode}">${esc(d.patch || '')} ${arena ? 'Tierlist Arena' : 'Tierlist & Builds'} <span aria-hidden="true">›</span></a>
    <table class="tl small"><thead><tr><th>Champion</th><th>Tier</th><th>${arena ? 'Place moy.' : 'Winrate'}</th><th>Pickrate</th></tr></thead><tbody>
    ${d.champs.slice(0, 5).map((c) => `<tr data-href="${champLink(c, mode)}"><td class="ch"><a href="${champLink(c, mode)}">${champImg(c.champ)}<b>${esc(c.name)}</b>${roleIcon(c.role)}</a></td><td>${tierBadge(c.tier)}</td>
      <td>${arena ? `<b class="num">${nf(c.pl, 2)}</b><small>${nf(c.top1, 1)} % top 1</small>` : `<b class="num">${nf(c.wr, 1)} %</b><small>${dwr(c.dwr)}</small>`}</td><td><b class="num">${nf(c.pr, 1)} %</b></td></tr>`).join('')}
    </tbody></table>`;
  rowLinks(el);
}

// ---------------------------------------------------------------- tierlist & builds
const SPELL_FR = { SummonerFlash: 'Saut éclair', SummonerDot: 'Embrasement', SummonerTeleport: 'Téléportation', SummonerExhaust: 'Fatigue', SummonerHeal: 'Soins', SummonerSmite: 'Châtiment', SummonerBarrier: 'Barrière', SummonerHaste: 'Fantôme', SummonerBoost: 'Purge', SummonerSnowball: 'Boule de neige' };
const MODES = { ranked: 'Classé', aram: 'ARAM', arena: 'Arena', mayhem: 'Mayhem' };
// onglets des modes : seulement ceux qui ont des donnees (Mayhem / Arena disparaissent quand le mode n'est pas dans le jeu)
const modeTabs = () => Object.entries(MODES).filter(([k]) => k === 'ranked' || !status.modes || status.modes[k]);
const modeOld = (k) => status.modes && status.modes[k] && !status.modes[k].current ? status.modes[k].patch : '';
const ROLE_FR = { TOP: 'Top', JUNGLE: 'Jungle', MIDDLE: 'Mid', BOTTOM: 'ADC', UTILITY: 'Support' };
const ROLE_SVG = {
  TOP: '<path d="M3 3h13l-4 4H7v5l-4 4z"/><path d="M21 7v14H7l4-4h6v-6z" opacity=".45"/>',
  JUNGLE: '<path d="M5 3c4 3 6 7 6 13l-3-2c0-4-1-8-3-11zm14 0c-4 3-6 7-6 13l3-2c0-4 1-8 3-11zM12 9c1 3 1 7 0 12-1-5-1-9 0-12z"/>',
  MIDDLE: '<path d="M17 3h4v4L7 21H3v-4z"/><path d="M3 3h7l-7 7zm18 18h-7l7-7z" opacity=".45"/>',
  BOTTOM: '<path d="M21 21H8l4-4h5v-5l4-4z"/><path d="M3 17V3h14l-4 4H7v6z" opacity=".45"/>',
  UTILITY: '<path d="M12 4l3 3-3 4-3-4zm-9 4h6l2 3-3 3zm18 0h-6l-2 3 3 3zm-9 6l2 2v5h-4v-5z"/>',
};
const roleIcon = (r) => (ROLE_SVG[r] ? `<svg class="role" viewBox="0 0 24 24" aria-label="${ROLE_FR[r]}"><title>${ROLE_FR[r]}</title>${ROLE_SVG[r]}</svg>` : '');
const tierBadge = (t) => `<span class="tier t-${(t || 'D').replace('+', 'p')}">${esc(t || '?')}</span>`;
// evolution du winrate depuis le patch precedent ; moins de 0,05 point : stable
const dwr = (v) => (v == null ? '<span class="muted">–</span>' : Math.abs(v) < 0.05 ? '<span class="muted">stable</span>' : `<span class="${v > 0 ? 'win-t' : 'loss-t'}">${v > 0 ? '+' : '−'}${nf(Math.abs(v), 1)} %</span>`);
const champLink = (c, mode) => `#/champion/${encodeURIComponent(c.key)}/${mode}${c.role ? '/' + c.role : ''}`;
function rowLinks(el) { el.querySelectorAll('tr[data-href]').forEach((tr) => tr.addEventListener('click', (e) => { if (!e.target.closest('a')) go(tr.dataset.href); })); }
const tierCache = {};
// rang choisi pour la tierlist classee (garde d'une visite a l'autre)
const TL_RANKS = [['', 'Tous les rangs'], ['fer-bronze', 'Fer – Bronze'], ['argent', 'Argent'], ['or', 'Or'], ['platine', 'Platine'], ['emeraude', 'Émeraude'], ['diamant', 'Diamant'], ['master', 'Master et plus']];
let tlRank = (() => { try { return localStorage.getItem('atm-tlrank') || ''; } catch (e) { return ''; } })();
async function tierData(mode) {
  const rk = mode === 'ranked' ? tlRank : '';
  const ck = mode + '|' + rk;
  const c = tierCache[ck];
  if (c && Date.now() - c.at < 60000) return c.d;
  const d = await api(`/api/tierlist?mode=${mode}${rk ? '&rank=' + rk : ''}`);
  tierCache[ck] = { at: Date.now(), d };
  return d;
}

async function tierlist(mode, roleSel) {
  mode = MODES[mode] ? mode : 'ranked';
  let d;
  try { d = await tierData(mode); } catch (e) { problem('Tierlist indisponible', e.message); return; }
  const arena = mode === 'arena', ranked = mode === 'ranked';
  const hasBan = ranked && d.champs.some((c) => c.br != null);
  document.title = `Tierlist LoL${ranked ? '' : ' ' + MODES[mode]} patch ${d.patch} : meilleurs champions par rôle | ATMapp`;
  const st = { role: ranked && ROLE_FR[roleSel] ? roleSel : 'ALL', q: '', sort: 'score', dir: -1 };
  const upd = d.updated ? new Date(d.updated * 1000).toLocaleString('fr-FR', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' }) : '';
  view.innerHTML = `<section class="tl-head">
      <div><h1>Tierlist & Builds <span class="chip">${esc(ranked ? (TL_RANKS.find((r) => r[0] === tlRank) || TL_RANKS[0])[1] : d.rank)}${d.patch ? ', ' + esc(d.patch) : ''}</span></h1>
      <p>Parties ${ranked ? (tlRank ? 'classées en ' + (TL_RANKS.find((r) => r[0] === tlRank) || ['', ''])[1] : 'classées, tous rangs confondus') : MODES[mode]}, collectées sur ${esc(d.region)}. Le tier combine winrate et popularité, rôle par rôle.${upd ? ` Mis à jour le ${upd}.` : ''}</p></div>
      <div class="count"><small>Parties analysées</small><b class="num">${nf(d.matches)}</b></div>
    </section>
    <nav class="tabs">${modeTabs().map(([k, l]) => `<a href="#/tierlist/${k}" class="${k === mode ? 'on' : ''}">${l}</a>`).join('')}</nav>
    ${modeOld(mode) ? `<p class="muted mode-old">Le mode ${MODES[mode]} n'est plus dans le jeu depuis le patch ${esc(modeOld(mode))} : ce sont les données de ce patch-là.</p>` : ''}
    <div class="filters">${ranked ? `<div class="roles"><button type="button" data-role="ALL" title="Tous les rôles">Tous</button>${Object.keys(ROLE_FR).map((r) => `<button type="button" data-role="${r}" title="${ROLE_FR[r]}">${roleIcon(r)}</button>`).join('')}</div>` : ''}
      ${ranked ? `<select id="tlrank" aria-label="Rang">${TL_RANKS.map(([k, l]) => `<option value="${k}"${k === tlRank ? ' selected' : ''}>${l}</option>`).join('')}</select>` : ''}
      <input type="search" id="tlq" placeholder="Rechercher un champion" aria-label="Rechercher un champion"></div>
    <div class="tl-wrap"><table class="tl"><thead><tr>
      <th class="rk">#</th><th>Champion</th><th data-s="tier">Tier</th>
      ${arena ? '<th data-s="pl">Place moy.</th><th data-s="top1">Top 1</th>' : '<th data-s="wr">Winrate</th>'}
      <th data-s="pr">Pickrate</th>${hasBan ? '<th data-s="br" class="bn">Bans</th>' : ''}<th data-s="g">Parties</th></tr></thead><tbody id="tlb"></tbody></table></div>`;
  const rs = $('#tlrank');
  if (rs) rs.addEventListener('change', () => { tlRank = rs.value; try { localStorage.setItem('atm-tlrank', tlRank); } catch (e) { /* ignore */ } tierlist(mode, st.role === 'ALL' ? '' : st.role); });
  if (!d.champs.length) { $('#tlb').innerHTML = `<tr><td colspan="7" class="muted" style="padding:24px">Pas encore de données ${MODES[mode]} sur ce patch : la collecte d'ATMapp remplit cette liste au fil des parties.</td></tr>`; return; }
  const TORD = { 'S+': 6, S: 5, A: 4, B: 3, C: 2, D: 1 };
  const draw = () => {
    let list = d.champs.filter((c) => (st.role === 'ALL' || c.role === st.role) && (!st.q || c.name.toLowerCase().includes(st.q)));
    const key = st.sort;
    list = list.slice().sort((a, b) => {
      const va = key === 'tier' ? TORD[a.tier] * 1000 + a.score : key === 'pl' ? -a.pl : a[key];
      const vb = key === 'tier' ? TORD[b.tier] * 1000 + b.score : key === 'pl' ? -b.pl : b[key];
      return (vb - va) * (st.dir === -1 ? 1 : -1);
    });
    const row = (c, i) => `<tr data-href="${champLink(c, mode)}"><td class="rk">${i + 1}</td>
      <td class="ch"><a href="${champLink(c, mode)}">${champImg(c.champ)}<b>${esc(c.name)}</b>${roleIcon(c.role)}</a></td><td>${tierBadge(c.tier)}</td>
      ${arena ? `<td><b class="num">${nf(c.pl, 2)}</b></td><td><b class="num">${nf(c.top1, 1)} %</b></td>` : `<td><b class="num">${nf(c.wr, 1)} %</b><small>${dwr(c.dwr)}</small></td>`}
      <td><b class="num">${nf(c.pr, 1)} %</b></td>${hasBan ? `<td class="num bn">${c.br == null ? '–' : nf(c.br, 1) + ' %'}</td>` : ''}<td class="muted num">${nf(c.g)}</td></tr>`;
    const tb = $('#tlb'), tok = (tb.tok = (tb.tok || 0) + 1);
    tb.innerHTML = list.slice(0, 40).map(row).join('') || `<tr><td colspan="7" class="muted" style="padding:24px">Aucun champion ne correspond.</td></tr>`;
    rowLinks(tb);
    const rest = (from) => { if (tb.tok !== tok || from >= list.length || !tb.isConnected) return; const t = document.createElement('tbody'); t.innerHTML = list.slice(from, from + 60).map((c, j) => row(c, from + j)).join(''); rowLinks(t); tb.append(...t.children); requestAnimationFrame(() => rest(from + 60)); };
    requestAnimationFrame(() => rest(40));
    view.querySelectorAll('[data-role]').forEach((b) => b.classList.toggle('on', b.dataset.role === st.role));
    view.querySelectorAll('th[data-s]').forEach((th) => th.classList.toggle('on', th.dataset.s === st.sort));
  };
  view.querySelectorAll('[data-role]').forEach((b) => b.addEventListener('click', () => { st.role = b.dataset.role; history.replaceState(null, '', `#/tierlist/${mode}${st.role !== 'ALL' ? '/' + st.role : ''}`); draw(); }));
  $('#tlq').addEventListener('input', (e) => { st.q = e.target.value.trim().toLowerCase(); draw(); });
  view.querySelectorAll('th[data-s]').forEach((th) => th.addEventListener('click', () => { if (st.sort === th.dataset.s) st.dir *= -1; else { st.sort = th.dataset.s; st.dir = -1; } draw(); }));
  draw();
}

// Page de runes complete la plus jouee : rune cle, 3 runes, arbre secondaire, 2 runes, 3 fragments
function runePage(pg) {
  if (!pg) return '';
  const SH = { 5008: 'Force adaptative', 5005: "Vitesse d'attaque", 5007: 'Accélération', 5010: 'Vitesse de déplacement', 5001: 'PV évolutifs', 5011: 'PV', 5013: 'Ténacité', 5002: 'Armure', 5003: 'Résistance magique' };
  const ri = (id, i, cls = '') => `<img class="${cls}" src="${img('rune', id)}" alt="" title="${esc((pg.names || [])[i] || '')}">`;
  return `<div class="rpage"><div class="rp2-r">${ri(pg.perks[0], 0, 'ks')}<div>${pg.perks.slice(1, 4).map((x, i) => ri(x, i + 1)).join('')}</div><img class="st" src="${img('rune', pg.sub)}" alt=""><div>${pg.perks.slice(4, 6).map((x, i) => ri(x, i + 4)).join('')}</div></div>
    <div class="rp2-s">${pg.perks.slice(6, 9).map((x) => `<span>${esc(SH[x] || x)}</span>`).join('')}</div>
    <small class="muted">Page la plus jouée : ${nf(pg.pick, 1)} % des pages, ${nf(pg.wr, 1)} % de victoires</small></div>`;
}
// Montee des sorts niveau par niveau (1 a 11), comme sur les sites de builds
function lvlGrid(x) {
  const seq = x.seq.split('');
  return `<h3>Niveau par niveau <small class="muted">${nf(x.pick, 1)} % des parties</small></h3><table class="lvg"><tbody>${['Q', 'W', 'E', 'R'].map((k) => `<tr><th>${k}</th>${seq.map((s, i) => `<td class="${s === k ? 'on' : ''}">${s === k ? i + 1 : ''}</td>`).join('')}</tr>`).join('')}</tbody></table>`;
}
async function championPage(key, mode, role) {
  mode = MODES[mode] ? mode : 'ranked';
  loading(key, 'Chargement du build.');
  let d;
  try { d = await api(`/api/champion?key=${encodeURIComponent(key)}&mode=${mode}${role ? '&role=' + role : ''}`); } catch (e) { problem('Build indisponible', e.message); return; }
  const e = d.entry || {}, ranked = mode === 'ranked', arena = mode === 'arena';
  const pickRow = (icon, name, x, extra = '') => `<div class="pk">${icon}<div><b>${esc(name)}</b><small>${nf(x.pick, 1)} % des parties${x.g != null ? ` · ${nf(x.g)}` : ''}</small></div>${extra}<span class="num ${x.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(x.wr, 1)} %</span></div>`;
  const muRow = (m) => `<a class="pk" href="#/champion/${encodeURIComponent(m.key)}/ranked">${champImg(m.champ)}<div><b>${esc(m.name)}</b><small>${nf(m.g)} parties</small></div><span class="num ${m.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(m.wr, 1)} %</span></a>`;
  const img2 = (k, id, cls = '') => `<img class="${cls}" src="/api/img/${k}/${encodeURIComponent(id)}.png" alt="" loading="lazy">`;
  let body = '';
  if (ranked) {
    const sk = (d.skills[0] || {}).order || '';
    body = `<div class="bgrid">
      <section class="card"><h2>Runes</h2>${runePage(d.pages && d.pages[0])}${d.runes.keystones.map((r) => pickRow(img2('rune', r.id, 'rn'), r.name, r)).join('')}
        <h3>Arbre secondaire</h3>${d.runes.secondary.map((r) => pickRow(img2('rune', r.id, 'rn'), r.name, r)).join('')}</section>
      <section class="card"><h2>Sorts d'invocateur</h2>${d.spells.map((x) => pickRow(`<span class="sps">${x.spells.map((s) => img2('spell', s)).join('')}</span>`, x.spells.map((s) => SPELL_FR[s] || s.replace('Summoner', '')).join(' + '), x)).join('')}
        <h2 class="mt">Ordre des compétences</h2>${sk ? `<div class="skills">${sk.split('').map((k, i) => `<kbd>${k}</kbd>${i < 2 ? '<span>›</span>' : ''}`).join('')}</div>` : ''}
        ${d.skills.map((x) => pickRow(`<span class="skm">${esc(x.order.split('').join(' › '))}</span>`, `${x.order[0]} en premier, puis ${x.order[1]}`, x)).join('')}
        ${d.lvl && d.lvl[0] ? lvlGrid(d.lvl[0]) : ''}</section>
      ${(d.paths && d.paths.length) || (d.start && d.start.length) ? `<section class="card wide"><h2>Ordre de build</h2>
        ${d.start && d.start.length ? `<h3>Départ</h3>${d.start.map((x) => `<div class="pk"><span class="iset">${x.items.map((i) => img2('item', i.id)).join('')}</span><div><b>${esc(x.items.map((i) => i.name + (i.n > 1 ? ' x' + i.n : '')).join(' + '))}</b><small>${nf(x.pick, 1)} % des parties · ${nf(x.g)}</small></div><span class="num ${x.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(x.wr, 1)} %</span></div>`).join('')}` : ''}
        ${d.paths && d.paths.length ? `<h3>Trois premiers objets</h3>${d.paths.map((x) => `<div class="pk"><span class="iset path">${x.items.map((i) => img2('item', i.id)).join('<i>›</i>')}</span><div><b>${esc(x.items.map((i) => i.name).join(', '))}</b><small>${nf(x.pick, 1)} % des parties · ${nf(x.g)}</small></div><span class="num ${x.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(x.wr, 1)} %</span></div>`).join('')}` : ''}</section>` : ''}
      <section class="card wide"><h2>Objets principaux</h2><div class="items">${d.items.core.map((i) => `<div class="it">${img2('item', i.id)}<b>${esc(i.name)}</b><small>${nf(i.pick, 1)} % · <span class="${i.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(i.wr, 1)} %</span></small></div>`).join('')}</div>
        ${d.items.boots.length ? `<h3>Bottes</h3><div class="items">${d.items.boots.map((i) => `<div class="it">${img2('item', i.id)}<b>${esc(i.name)}</b><small>${nf(i.pick, 1)} % · <span class="${i.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(i.wr, 1)} %</span></small></div>`).join('')}</div>` : ''}</section>
      <section class="card"><h2>Bon contre</h2>${d.matchups.strong.map(muRow).join('') || '<p class="muted">Pas assez de parties.</p>'}</section>
      <section class="card"><h2>Contré par</h2>${d.matchups.weak.map(muRow).join('') || '<p class="muted">Pas assez de parties.</p>'}</section>
    </div><p class="legend">Matchups : winrate face au champion adverse du même poste, à partir de ${nf(d.matchups.min)} parties.</p>`;
  } else {
    // regles Riot : pas de winrate (ni place moyenne) pour les augments et les objets d'Arena, seulement la popularite
    const augRow = (a) => `<div class="pk">${img2('aug', a.id, 'aug r' + (a.rarity ?? 0))}<div><b>${esc(a.name)}</b><small>${nf(a.g)} parties</small></div>
      <span class="num">${nf(a.pick, 1)} %<small>des parties</small></span></div>`;
    body = `<div class="bgrid">
      ${mode === 'aram' ? '' : `<section class="card wide"><h2>Augments les plus pris</h2>${d.augments.popular.map(augRow).join('') || '<p class="muted">Pas assez de parties.</p>'}</section>`}
      <section class="card wide"><h2>Objets</h2><div class="items">${d.items.core.map((i) => `<div class="it">${img2('item', i.id)}<b>${esc(i.name)}</b><small>${nf(i.pick, 1)} %${arena ? ' des parties' : ` · ${nf(i.wr, 1)} %`}</small></div>`).join('')}</div></section></div>`;
  }
  const stats = ranked
    ? [['Winrate', `${nf(e.wr, 1)} %`], ['Pickrate', `${nf(e.pr, 1)} %`]].concat(e.br != null ? [['Bans', `${nf(e.br, 1)} %`]] : []).concat([['Parties', nf(e.g)]])
    : arena ? [['Place moyenne', nf(d.stats.pl, 2)], ['Top 1', `${nf(d.stats.top1, 1)} %`], ['Parties', nf(d.g)]] : [['Winrate', `${nf(d.stats.wr, 1)} %`], ['Pickrate', `${nf(e.pr, 1)} %`], ['Parties', nf(d.g)]];
  view.innerHTML = `<section class="ch-head">${champImg(d.champ, 'big')}<div><h1>${esc(d.name)} ${tierBadge(e.tier)}</h1>
      <p class="muted">Build ${MODES[mode]}${e.role ? ' ' + ROLE_FR[e.role] : ''}, patch ${esc(d.patch || '?')}</p>
      ${d.roles.length > 1 ? `<div class="roles">${d.roles.map((r) => `<a class="${r.role === e.role ? 'on' : ''}" href="#/champion/${encodeURIComponent(d.key)}/${mode}/${r.role}">${roleIcon(r.role)}${ROLE_FR[r.role]} <small>${nf(r.pr, 1)} %</small></a>`).join('')}</div>` : ''}</div>
      <div class="ch-stats">${stats.map(([l, v]) => `<div><b class="num">${v}</b><small>${l}</small></div>`).join('')}</div></section>
    <nav class="tabs">${modeTabs().map(([k, l]) => `<a href="#/champion/${encodeURIComponent(d.key)}/${k}" class="${k === mode ? 'on' : ''}">${l}</a>`).join('')}</nav>${body}`;
  document.title = ranked ? `${d.name} build ${ROLE_FR[e.role] || ''} : runes, objets et counters (patch ${d.patch}) | ATMapp` : `${d.name} ${MODES[mode]} : build et objets (patch ${d.patch}) | ATMapp`;
  banner($('.ch-head'), d.champ);
  if (ranked) await otpShelf(view, d.key, d.name);
  videoShelf(view, d.champ, d.name);
}
// ---- OTP : les meilleurs one-tricks EUW du champion (liste LegendsTracker), leur build et leurs parties ----
async function otpShelf(root, key, name) {
  let r; try { r = await api(`/api/otp?key=${encodeURIComponent(key)}`); } catch (e) { return; }
  if (!r || (!r.players.length && !r.games.length)) return;
  const i2 = (k, id, cls = '') => (id ? `<img class="${cls}" src="/api/img/${k}/${encodeURIComponent(id)}.png" alt="" loading="lazy">` : '');
  const b = r.build;
  const sk = b && b.skills[0] ? b.skills[0].order : '';
  const build = b ? `<div class="otp-build">
      <div class="otp-col"><small>Rune clé</small>${b.keystones.slice(0, 2).map((k) => `<span class="otp-pk">${i2('rune', k.id, 'rn')}<b>${esc(k.name)}</b><em>${nf(k.pick)} %</em></span>`).join('')}</div>
      <div class="otp-col"><small>Sorts</small>${b.spells.slice(0, 1).map((x) => `<span class="otp-pk sps">${x.spells.map((s) => i2('spell', s)).join('')}<em>${nf(x.pick)} %</em></span>`).join('')}
        ${sk ? `<small>Compétences</small><div class="skills sm">${sk.split('').map((k, i) => `<kbd>${k}</kbd>${i < 2 ? '<span>›</span>' : ''}`).join('')}</div>` : ''}</div>
      <div class="otp-col wide"><small>Objets</small><div class="otp-items">${b.items.core.map((it) => `<span title="${esc(it.name)} · ${nf(it.pick)} % des parties · ${nf(it.wr)} % de victoires">${i2('item', it.id)}</span>`).join('')}${b.items.boots.slice(0, 1).map((it) => `<span class="boots" title="${esc(it.name)}">${i2('item', it.id)}</span>`).join('')}</div></div>
    </div>
    ${b.starts && b.starts.length ? `<div class="otp-row"><small>Départ</small>${b.starts.slice(0, 2).map((x) => `<span class="otp-set">${x.items.map((i) => i2('item', i)).join('')}<em>${nf(x.g)} parties · ${nf(x.wr)} %</em></span>`).join('')}</div>` : ''}
    ${b.paths && b.paths.length ? `<div class="otp-row"><small>Ordre des objets</small>${b.paths.map((x) => `<span class="otp-set">${x.items.map((i) => i2('item', i)).join('<span class="arr">›</span>')}<em>${nf(x.g)} parties · ${nf(x.wr)} %</em></span>`).join('')}</div>` : ''}
    ${b.with ? `<div class="otp-team">
      ${[['Meilleurs alliés', b.with.best], ['Contre qui ça gagne', b.foes.easy], ['Contre qui ça perd', b.foes.hard]].map(([t, l]) => l.length ? `<div><small>${t}</small>${l.map((c) => `<a class="otp-c" href="#/champion/${encodeURIComponent(c.key)}/ranked" title="${esc(c.name)} : ${nf(c.g)} parties">${champImg(c.champ)}<em class="${c.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(c.wr)} %</em></a>`).join('')}</div>` : '').join('')}</div>` : ''}
    <p class="legend">D'après ${nf(b.g)} parties classées de one-tricks et de Challengers sur ${esc(name)}, ${nf(b.wr, 1)} % de victoires.</p>` : '<p class="muted">Leurs parties arrivent : Collector les lit petit à petit.</p>';
  const pl = r.players.map((o) => `<a class="otp-pl" href="#/p/${o.reg || 'euw1'}/${idPath(o.n + '#' + o.t)}"><b>${esc(o.n)}<small>#${esc(o.t)}</small></b>
      <span class="muted">${REG[o.reg] || 'EUW'} · ${esc(TIER[o.tier] || o.tier || '')}${o.lp ? ' · ' + nf(o.lp) + ' LP' : ''}</span>
      ${o.src === 'video' ? '<span class="muted">vu en vidéo</span><span></span>' : `<span class="num">${nf(o.share)} %<small>de ses parties</small></span><span class="num ${o.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(o.wr)} %</span>`}</a>`).join('');
  const gm = r.games.map((g) => `<div class="otp-g ${g.win ? 'w' : 'l'}"><span class="res">${g.win ? 'Victoire' : 'Défaite'}<small>${g.at ? ago(g.at) : ''}</small></span>
      <b class="who">${esc(g.n)}<small>${REG[g.reg] || 'EUW'}${g.dmg ? ' · ' + nf(g.dmg / 1000, 1) + 'k dégâts' : ''}</small></b><span class="num kda">${g.k}/${g.d}/${g.a}<small>${nf(g.cs)} cs</small></span>
      <span class="vs">${g.vsImg ? champImg(g.vsImg) + `<small>contre ${esc(g.vsName)}</small>` : ''}</span>
      <span class="ks">${i2('rune', g.key, 'rn')}${(g.spellIds || []).map((s) => i2('spell', s)).join('')}</span>
      <span class="otp-items">${(g.items || []).filter((x) => x).map((x) => i2('item', x)).join('')}</span></div>`).join('');
  root.insertAdjacentHTML('beforeend', `<section class="card otp"><h2>Build des OTP</h2>${build}
    ${pl ? `<h3>One-tricks et Challengers sur ${esc(name)}${r.nPlayers > r.players.length ? ` (${nf(r.nPlayers)} suivis)` : ''}</h3><div class="otp-pls">${pl}</div>` : ''}
    ${gm ? `<h3>Leurs dernières parties</h3><div class="otp-gs">${gm}</div>` : ''}
    <p class="legend">Joueurs qui jouent surtout ${esc(name)} (au moins 40 % de leurs parties) et joueurs Challenger des vidéos de la chaîne Challenger Replays. Toutes les parties viennent de l'API Riot.</p></section>`);
}
// ---- videos de Challengers (flux RSS publics des chaines YouTube, sans telechargement) ----
// Vignette d'abord ; le lecteur YouTube officiel ne se charge qu'au clic.
function videoCard(v) {
  const vs = v.vs ? ` <small>contre ${esc((typeof DDN !== 'undefined' && DDN && DDN.champs[v.vs] ? DDN.champs[v.vs].n : v.vs))}</small>` : '';
  return `<button class="vid" type="button" data-yt="${esc(v.id)}" title="${esc(v.title)}"><img src="https://i.ytimg.com/vi/${esc(v.id)}/mqdefault.jpg" alt="" loading="lazy">
    <span class="vt">${esc(v.title)}</span><small>${v.player ? esc(v.player) + (v.lp ? ' · ' + nf(v.lp) + ' LP' : '') : esc(v.channel || '')}${v.dur ? ' · ' + mmss2(v.dur) : ''}</small>${vs}
    ${v.kda ? `<small class="${v.win === true ? 'win-t' : v.win === false ? 'loss-t' : ''}">${v.win === true ? 'Victoire' : v.win === false ? 'Défaite' : ''} ${esc(v.kda.split(' |')[0])}</small>` : ''}
    ${v.build ? `<small class="vb" title="${esc(v.runes || '')}">${esc(v.build)}</small>` : ''}</button>`;
}
const mmss2 = (s) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, '0')}`;
function bindVideos(root) {
  root.querySelectorAll('.vid[data-yt]').forEach((b) => b.addEventListener('click', () => {
    b.outerHTML = `<div class="vid playing"><iframe src="https://www.youtube-nocookie.com/embed/${encodeURIComponent(b.dataset.yt)}?autoplay=1&rel=0" title="Vidéo" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen></iframe></div>`;
  }));
}
async function videoShelf(root, champ, name, vs) {
  let r; try { r = await api(`/api/videos?champ=${encodeURIComponent(champ)}${vs ? '&vs=' + encodeURIComponent(vs) : ''}&limit=8`); } catch (e) { return; }
  if (!r || !r.videos || !r.videos.length) return;
  root.insertAdjacentHTML('beforeend', `<section class="card vids"><h2>Vidéos de Challengers sur ${esc(name || champ)}</h2><div class="vgrid">${r.videos.map(videoCard).join('')}</div></section>`);
  bindVideos(root.lastElementChild);
}

// ---------------------------------------------------------------- profil
const cache = {};
const FRESH_MS = 60000;
const freshKey = (reg, id) => `atm-fresh|${reg}|${id}`.toLowerCase();
const freshLeft = (reg, id) => { try { return Math.max(0, FRESH_MS - (Date.now() - Number(localStorage.getItem(freshKey(reg, id)) || 0))); } catch (e) { return 0; } };
// Chargement rapide : le haut du profil (rangs) d'abord, puis 10 parties, puis 20 en arriere-plan.
const profUrl = (reg, id, n, extra = '') => `/api/profile?region=${reg}&id=${encodeURIComponent(id)}&count=${n}${extra}`;
const profHead = {};
function profileHead(reg, id, h) {
  const solo = h.ranks.find((r) => r.queue === 'Solo/Duo');
  view.innerHTML = `<section class="id">
      <div class="avatar"><img src="${img('profileicon', h.icon)}" alt=""><span>${nf(h.level)}</span></div>
      <div><h1>${esc(h.name)}<small>#${esc(h.tag)}</small></h1><div class="sub">${REG[h.region] || h.region} · analyse des parties…</div></div>
      <div class="acts"><a class="btn ghost" href="#/live/${reg}/${idPath(id)}">Partie en direct</a><a class="btn ghost" href="#/duel/${reg}/${idPath(id)}">Comparer</a></div>
    </section>
    <div class="ranks">${h.ranks.length ? h.ranks.map((x) => `<div class="rank">${rankImg(x.tier)}<div><b>${esc(rankTxt(x))}</b><small>${x.queue} · ${nf(x.w)} V ${nf(x.l)} D · ${Math.round((x.w / Math.max(1, x.w + x.l)) * 100)} %</small></div></div>`).join('') : '<div class="rank"><div><b>Non classé</b><small>cette saison</small></div></div>'}</div>
    <div class="loading"><div class="bar"><i></i></div><p class="muted">Lecture des dernières parties classées…</p></div>`;
  banner($('.id'), (h.mastery[0] && h.mastery[0].champ) || (solo ? null : null));
}
function profilePrefetch(reg, id) {
  const k = `${reg}|${id}|10`;
  if (cache[k] || cache[`${reg}|${id}|20`] || profHead[k]) return;
  profHead[k] = fetch(profUrl(reg, id, 10, '&head=1')).then((r) => r.json()).catch(() => null);
  fetch(profUrl(reg, id, 10)).then((r) => r.json()).then((j) => { if (j && !j.error) cache[k] = j; }).catch(() => {});
}
async function profile(reg, id, tab, count, fresh) {
  const quick = !count && !fresh;
  const key = `${reg}|${id}|${count || 20}`;
  let d = fresh ? null : (cache[key] || (quick ? cache[`${reg}|${id}|10`] : null));
  if (!d) {
    loading(id.split('#')[0], fresh ? 'Recherche des nouvelles parties…' : 'Chargement du profil…');
    try {
      if (quick) {
        const k10 = `${reg}|${id}|10`;
        const full = api(profUrl(reg, id, 10));
        const head = profHead[k10] || api(profUrl(reg, id, 10, '&head=1')).catch(() => null);
        const my = NAV;
        head.then((h) => { if (h && !h.error && !cache[k10] && my === NAV) profileHead(reg, id, h); });
        d = cache[k10] = await full;
      } else {
        d = cache[key] = await api(`/api/profile?region=${reg}&id=${encodeURIComponent(id)}${count ? '&count=' + count : ''}${fresh ? '&fresh=1' : ''}`);
      }
    } catch (e) { problem('Profil indisponible', e.message); return; }
  }
  // 10 parties affichees : les 20 arrivent en arriere-plan, la page se met a jour sans bouger
  if (quick && d.count < 20 && d.more) {
    const my = NAV, at = location.hash;
    api(profUrl(reg, id, 20)).then((d2) => {
      cache[key] = d2;
      if (my !== NAV || location.hash !== at) return;
      const y = scrollY;
      profile(reg, id, tab);
      requestAnimationFrame(() => scrollTo(0, y));
    }).catch(() => {});
  }
  const solo0 = d.ranks.find((r) => r.queue === 'Solo/Duo');
  addRecent({ name: d.name, tag: d.tag, region: d.region, icon: d.icon, tier: solo0 ? solo0.tier : '', div: solo0 ? solo0.div : '' });
  const base = `#/p/${reg}/${idPath(id)}`;
  const solo = d.ranks.find((r) => r.queue === 'Solo/Duo');
  const r = d.report;
  const tabs = [['bilan', 'Bilan'], ['matchups', 'Matchups'], ['parties', 'Parties'], ['champions', 'Champions'], ['wrapped', 'Wrapped']];
  view.innerHTML = `<section class="id">
      <div class="avatar"><img src="${img('profileicon', d.icon)}" alt=""><span>${nf(d.level)}</span></div>
      <div><h1>${esc(d.name)}<small>#${esc(d.tag)}</small></h1>
        <div class="sub">${REG[d.region] || d.region}${r.role ? ' · ' + esc(r.role_fr) : ''} · ${nf(r.games)} parties analysées${d.views ? `<span class="views"> · ${nf(d.views)} vue${d.views > 1 ? 's' : ''}</span>` : ''}</div></div>
      <div class="acts"><button class="btn ghost" id="fresh" type="button">Actualiser</button><a class="btn ghost" href="#/live/${reg}/${idPath(id)}">Partie en direct</a><a class="btn ghost" href="#/duel/${reg}/${idPath(id)}">Comparer</a><button class="btn" id="share" type="button">Copier le lien</button></div>
    </section>
    <div class="ranks">${d.ranks.length ? d.ranks.map((x) => `<div class="rank">${rankImg(x.tier)}<div><b>${esc(rankTxt(x))}</b><small>${x.queue} · ${nf(x.w)} V ${nf(x.l)} D · ${Math.round((x.w / Math.max(1, x.w + x.l)) * 100)} %</small></div></div>`).join('') : '<div class="rank"><div><b>Non classé</b><small>cette saison</small></div></div>'}</div>
    <nav class="tabs">${tabs.map(([k, l]) => `<a href="${base}/${k}" class="${k === tab ? 'on' : ''}">${l}</a>`).join('')}</nav>
    <section id="tab"></section>`;
  banner($('.id'), (r.champs[0] && r.champs[0].champ) || (d.mastery[0] && d.mastery[0].champ));
  const fb = $('#fresh');
  const tickFresh = () => {
    if (!fb.isConnected) return;
    const left = freshLeft(reg, id);
    fb.disabled = left > 0;
    fb.textContent = left > 0 ? `Actualiser (${Math.ceil(left / 1000)} s)` : 'Actualiser';
    if (left > 0) setTimeout(tickFresh, 1000);
  };
  tickFresh();
  fb.addEventListener('click', () => {
    if (freshLeft(reg, id) > 0) return;
    try { localStorage.setItem(freshKey(reg, id), String(Date.now())); } catch (e) { /* ignore */ }
    Object.keys(cache).filter((k) => k.startsWith(`${reg}|${id}|`)).forEach((k) => delete cache[k]);
    profile(reg, id, tab, count, true);
  });
  $('#share').addEventListener('click', async (e) => { try { await navigator.clipboard.writeText(location.href); e.target.textContent = 'Lien copié'; } catch (err) { e.target.textContent = location.href; } });
  const t = $('#tab');
  if (!d.games.length) { t.innerHTML = `<div class="problem"><h2>Aucune partie classée récente</h2><p>${esc(d.name)} n'a pas joué de partie classée récemment. Les autres modes ne sont pas analysés.</p></div>`; return; }
  ({ bilan: tabBilan, matchups: tabMatchups, parties: tabParties, champions: tabChamps, wrapped: tabWrapped }[tab] || tabBilan)(t, d, reg, id, solo);
}

function tabBilan(t, d) {
  const r = d.report, s = r.stats, tg = r.targets;
  const cellStat = (val, lab, tgt, cls = '') => `<div><span class="big ${cls}">${val}</span><span class="lab">${lab}</span>${tgt ? `<span class="tgt">${tgt}</span>` : ''}</div>`;
  const markNums = (txt) => esc(txt).replace(/([+\-−]?\d[\d.,]*(?:\s?(?:%|or|sbires?|morts?|défaites|victoires))?)/, '<mark>$1</mark>');
  const notes = (list, good) => list.map((n) => `<div class="note${good ? ' good' : ''}"><b>${esc(n.title)}</b><p>${markNums(n.fact)}</p>${n.tip ? `<p class="tip">${esc(n.tip)}</p>` : ''}</div>`).join('');
  t.innerHTML = `<h2 class="verdict">${esc(r.verdict)}</h2><p class="verdict-sub">${esc(r.verdict_sub)}</p>
    <div class="sheet">
      ${cellStat(sg(s.gd15), 'Or à 15 min', 'face à ton vis-à-vis', tone(s.gd15))}
      ${cellStat(sg(s.csd10, 1), 'Sbires à 10 min', 'face à ton vis-à-vis', tone(s.csd10))}
      ${cellStat(nf(s.early, 1), 'Morts avant 14 min', `objectif ${nf(tg.early, 1)} max`, s.early > tg.early ? 'loss-t' : '')}
      ${cellStat(nf(s.vpm, 2), 'Vision par minute', `objectif ${nf(tg.vpm, 1)}`, s.vpm < tg.vpm * 0.8 ? 'loss-t' : '')}
      ${cellStat(nf(s.kp) + ' %', 'Participation', `objectif ${nf(tg.kp)} %`, s.kp < tg.kp - 8 ? 'loss-t' : '')}
      ${cellStat(nf(s.wr) + ' %', 'Victoires', `${nf(s.wins)} sur ${nf(s.n)} · KDA ${nf(s.kda, 2)}`)}
    </div>
    <div class="cols">
      <div><h2>À corriger en premier</h2>${notes(r.weak, false) || '<p class="muted">Rien d\'alarmant sur ces parties.</p>'}
        ${r.strong.length ? `<h2 style="margin-top:34px">Ce qui marche</h2>${notes(r.strong, true)}` : ''}</div>
      <div>
        <h2>Avance ou retard à 15 min</h2>
        <div class="lead-split"><div><span class="big ${s.wr_ahead >= 50 ? 'win-t' : 'loss-t'} num">${s.wr_ahead == null ? '–' : nf(s.wr_ahead) + ' %'}</span><br>de victoires avec de l'avance à 15 min <span class="muted">(${plur(s.n_ahead, 'partie')})</span></div>
          <div><span class="big ${s.wr_behind >= 50 ? 'win-t' : 'loss-t'} num">${s.wr_behind == null ? '–' : nf(s.wr_behind) + ' %'}</span><br>de victoires en retard à 15 min <span class="muted">(${plur(s.n_behind, 'partie')})</span></div></div>
        <h2>Forme récente</h2><div class="form" aria-label="Résultats, du plus récent au plus ancien">${r.form.map((w) => `<i class="${w ? 'w' : ''}" title="${w ? 'Victoire' : 'Défaite'}"></i>`).join('')}</div>
        <h2>Maîtrise</h2><ul class="mast">${d.mastery.map((m) => `<li>${champImg(m.champ)}<b>${esc(m.name || '?')}</b><span><span class="num">${nf(m.points)}</span> <span class="muted">niv. ${nf(m.level)}</span></span></li>`).join('')}</ul>
        ${d.duo && d.duo.length ? `<h2>Joue souvent avec</h2><ul class="mast duo">${d.duo.map((p) => `<li><a href="#/p/${d.region}/${idPath(p.name + '#' + p.tag)}"><b>${esc(p.name)}</b><small class="muted">#${esc(p.tag)}</small></a><span><span class="num">${p.g}</span> <span class="muted">parties, ${p.w} V</span></span></li>`).join('')}</ul>` : ''}
      </div>
    </div>`;
}

function cellHtml(c) {
  if (!c) return '<span class="cell empty">·</span>';
  const wr = c.w / c.g;
  const score = (wr - 0.5) * 2 * 0.6 + Math.max(-1, Math.min(1, (c.gd15 || 0) / 1500)) * 0.4; // -1 a 1
  const a = Math.min(0.75, Math.abs(score) * 0.7 + 0.1);
  const rgb = score >= 0 ? '63,184,255' : '255,79,126';
  const bg = `rgba(${rgb},${a})`, glow = a > 0.35 ? `;box-shadow:0 0 14px rgba(${rgb},${a * 0.7}),inset 0 0 0 1px rgba(${rgb},.9)` : `;box-shadow:inset 0 0 0 1px rgba(${rgb},.45)`;
  const fg = '#fff';
  return `<span class="cell" style="background:${bg};color:${fg}${glow}"><b>${Math.round(wr * 100)} %</b><small style="color:${fg}">${c.g} partie${c.g > 1 ? 's' : ''} · ${sg(c.gd15)}</small></span>`;
}
function tabMatchups(t, d) {
  const opps = d.report.opps;
  const best = opps.filter((o) => o.w > o.g - o.w || (o.gd15 || 0) > 300).slice(0, 6);
  const worst = opps.slice().reverse().filter((o) => o.w < o.g - o.w || (o.gd15 || 0) < -300).slice(0, 6);
  const row = (o) => `<div class="opp">${champImg(o.champ)}<div><b>${esc(o.name)}</b><br><small class="muted">${ARCH[o.arch] || ''} · ${o.g} partie${o.g > 1 ? 's' : ''}, ${o.w} victoire${o.w > 1 ? 's' : ''}</small></div><span class="num ${tone(o.gd15)}">${sg(o.gd15)}</span><small class="muted">or à 15 min</small></div>`;
  t.innerHTML = `<div class="pairs"><div><h2>Ils te réussissent</h2>${best.map(row).join('') || '<p class="muted">Pas encore assez de parties.</p>'}</div>
    <div><h2>Ils te posent problème</h2>${worst.map(row).join('') || '<p class="muted">Aucun adversaire ne te bat régulièrement.</p>'}</div></div>`;
}

function tabParties(t, d, reg, id) {
  const mx = Math.max(1500, ...d.games.map((g) => Math.abs(g.gd15 || 0)));
  t.innerHTML = d.games.map((g) => {
    const w = g.gd15 == null ? 0 : Math.round((Math.abs(g.gd15) / mx) * 100);
    return `<a class="game${g.win ? ' w' : ''}" href="#/game/${reg}/${g.id}/${d.puuid}" title="Voir le détail de la partie"><span class="bar"></span>${champImg(g.champ)}
      <div><span class="kda">${g.k} / <span class="loss-t">${g.d}</span> / ${g.a}</span><br><small class="muted">${esc(g.champ_name)} · ${g.win ? 'Victoire' : 'Défaite'} · ${Math.round(g.mins)} min</small></div>
      <div class="opt"><b class="num" style="font-size:20px">${nf(g.csm, 1)}</b> <small class="muted">sbires/min</small><br><small class="muted">${nf(g.kp)} % participation</small></div>
      <div class="vs opt">${g.opp ? `contre ${champImg(g.opp)} ${esc(g.opp_name)}` : '<span class="muted">pas de vis-à-vis</span>'}</div>
      <div class="opt" title="Or d'avance ou de retard à 15 min">${g.gd15 == null ? '<span class="muted">pas de données à 15 min</span>' : `<div class="gd">${g.gd15 < 0 ? `<i class="neg" style="width:${w}%"></i>` : `<span></span><i class="pos" style="width:${w}%"></i>`}</div><small class="${tone(g.gd15)}">${sg(g.gd15)} or à 15 min</small>`}</div>
      <span class="gs-r">${g.mvp ? '<span class="plc mvp">MVP</span>' : g.ace ? '<span class="plc ace">ACE</span>' : ''}${g.score ? ring(g.score) : ''}<small class="muted">${ago(g.ts)}</small></span></a>`;
  }).join('') + (d.more ? `<p class="more"><button class="btn ghost" id="more" type="button">Analyser ${Math.min(60, d.count + 20)} parties</button></p>` : '');
  const m = $('#more');
  if (m) m.addEventListener('click', () => profile(reg, id, 'parties', Math.min(60, d.count + 20)));
}

function tabChamps(t, d) {
  t.innerHTML = `<table class="list chl"><thead><tr><th>Champion</th><th>Parties</th><th>Victoires</th><th>KDA</th><th>Sbires/min</th><th>Or à 15 min</th></tr></thead><tbody>
    ${d.report.champs.map((c) => `<tr><td>${champImg(c.champ)}${esc(c.name)}</td><td>${c.g}</td><td class="${c.w / c.g >= 0.5 ? 'win-t' : 'loss-t'}">${Math.round((c.w / c.g) * 100)} %</td><td>${nf(c.kda, 2)}</td><td>${nf(c.csm, 1)}</td><td class="${tone(c.gd15)}">${sg(c.gd15)}</td></tr>`).join('')}
  </tbody></table>`;
}

// ---------------------------------------------------------------- Wrapped (image partageable)
function loadImg(src) { return new Promise((ok) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => ok(null); i.src = src; }); }
async function drawWrapped(cv, d, solo) {
  const BODY = 'Barlow', COND = 'Barlow';
  await Promise.all(['500 40px', '600 40px', '700 40px'].map((f) => document.fonts.load(`${f} "${COND}"`).catch(() => {})).concat(
    ['400 30px', '500 30px', '600 30px'].map((f) => document.fonts.load(`${f} "${BODY}"`).catch(() => {}))));
  const r = d.report, w = r.wrapped, s = r.stats;
  const x = cv.getContext('2d'), W = 1080, H = 1350, M = 72;
  cv.width = W; cv.height = H;
  const C = { bg: '#111316', panel: '#181a1e', line: '#2a2d33', ink: '#e6e3dc', muted: '#8b8e94', gold: '#c8aa6e', win: '#5b8def', loss: '#e0605a' };
  const F = (wt, sz, fam = COND) => `${wt} ${sz}px "${fam}", Arial, sans-serif`;
  const fit = (t, max) => { if (x.measureText(t).width <= max) return t; while (t.length > 2 && x.measureText(t + '…').width > max) t = t.slice(0, -1); return t.trimEnd() + '…'; };
  const glowOn = (c, b = 18) => { x.shadowColor = c; x.shadowBlur = b; }, glowOff = () => { x.shadowBlur = 0; x.shadowColor = 'transparent'; };
  const text = (t, px, py, font, color, max) => { t = String(t).replace(/[\u202f\u00a0]/g, ' '); x.font = font; x.fillStyle = color; x.fillText(max ? fit(t, max) : t, px, py); };
  x.fillStyle = C.bg; x.fillRect(0, 0, W, H);

  // haut : splash du champion le plus joue, fondu vers le fond
  const main = r.champs[0];
  let splash = null;
  if (main) { try { const res = await fetch(`/api/splash/${encodeURIComponent(main.champ)}`); if (res.ok) splash = await loadImg(URL.createObjectURL(await res.blob())); } catch (e) { /* sans image */ } }
  const SH = 560;
  let tint = [200, 170, 110];
  if (splash) {
    const t = document.createElement('canvas'); t.width = 24; t.height = 14; const tx = t.getContext('2d'); tx.drawImage(splash, 0, 0, 24, 14);
    const px = tx.getImageData(0, 0, 24, 14).data; let rs = 0, gs = 0, bs = 0, ws = 0;
    for (let i = 0; i < px.length; i += 4) { const mx = Math.max(px[i], px[i + 1], px[i + 2]), mn = Math.min(px[i], px[i + 1], px[i + 2]), sat = mx - mn; const wt = sat * sat + 1; rs += px[i] * wt; gs += px[i + 1] * wt; bs += px[i + 2] * wt; ws += wt; }
    tint = [rs / ws, gs / ws, bs / ws];
    const mx = Math.max(...tint), k2 = 210 / Math.max(mx, 1); tint = tint.map((v) => Math.min(255, Math.round(v * k2)));
  }
  const T = (a) => `rgba(${tint[0]},${tint[1]},${tint[2]},${a})`;
  const bgG = x.createLinearGradient(0, 0, W * 0.4, H); bgG.addColorStop(0, T(0.16)); bgG.addColorStop(0.55, T(0.07)); bgG.addColorStop(1, T(0.14)); x.fillStyle = bgG; x.fillRect(0, 0, W, H);
  C.accent = `rgb(${tint.join(',')})`;
  if (splash) {
    const k = Math.max(W / splash.width, SH / splash.height), sw = W / k, sh = SH / k;
    const o = document.createElement('canvas'); o.width = W; o.height = SH; const ox = o.getContext('2d');
    ox.drawImage(splash, (splash.width - sw) / 2, Math.max(0, (splash.height - sh) * 0.25), sw, sh, 0, 0, W, SH);
    const m = ox.createLinearGradient(0, 0, 0, SH); m.addColorStop(0, 'rgba(0,0,0,.55)'); m.addColorStop(0.15, 'rgba(0,0,0,.8)'); m.addColorStop(0.5, 'rgba(0,0,0,.55)'); m.addColorStop(1, 'rgba(0,0,0,0)');
    ox.globalCompositeOperation = 'destination-in'; ox.fillStyle = m; ox.fillRect(0, 0, W, SH);
    x.drawImage(o, 0, 0);
  }

  // en-tete
  const logo = await loadImg('/logo-full.png'); if (logo) { const lh = 40, lw = logo.width * lh / logo.height; x.save(); x.globalAlpha = 0.5; x.drawImage(logo, M, 64, lw, lh); x.restore(); }
  const when = new Date().toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' });
  x.font = F(400, 28, BODY); const wl = when; glowOn('rgba(0,0,0,.9)', 10); text(wl, W - M - x.measureText(wl).width, 94, F(400, 28, BODY), C.ink); glowOff();

  // nom + rang
  x.font = F(700, 128); let name = fit(d.name, W - 2 * M);
  glowOn(T(0.35), 28); text(name, M - 4, 330, F(700, 128), C.ink); glowOff();
  const sub = `${solo ? rankTxt(solo).replace(' · ', ', ') : 'Non classé'}, joue ${(w.role || '').toLowerCase() === 'adc' ? 'ADC' : w.role}`;
  text(sub, M, 386, F(500, 34, BODY), C.accent, W - 2 * M);

  // bilan : victoires / defaites + forme
  const n = s.n, wins = s.wins, losses = n - wins;
  let y = 470;
  x.font = F(600, 64); const p1 = `${wins} V`, p2 = `  ${losses} D`;
  text(p1, M, y, F(600, 64), C.win); const w1 = x.measureText(p1).width;
  text(p2, M + w1, y, F(600, 64), C.loss); const w2 = x.measureText(p2).width;
  text(`sur les ${n} dernières parties classées`, M + w1 + w2 + 24, y - 6, F(400, 28, BODY), C.muted, W - M - (M + w1 + w2 + 24));
  const form = (r.form || []).slice(0, 20).reverse();
  const gap = 8, cw = (W - 2 * M - gap * 19) / 20;
  glowOn('rgba(91,141,239,.45)', 12); form.forEach((win, i) => { x.shadowColor = win ? 'rgba(91,141,239,.5)' : 'rgba(224,96,90,.5)'; x.fillStyle = win ? C.win : C.loss; x.fillRect(M + i * (cw + gap), y + 28, cw, 14); }); glowOff();
  text('plus ancienne', M, y + 76, F(400, 22, BODY), C.muted);
  x.font = F(400, 22, BODY); text('plus récente', W - M - x.measureText('plus récente').width, y + 76, F(400, 22, BODY), C.muted);

  // grille de 6 chiffres
  y = 600;
  const cells = [
    ['Victoires', `${nf(s.wr)} %`, s.wr >= 50 ? C.win : C.loss], ['KDA', nf(s.kda, 2), C.gold], ['Or à 15 min', s.gd15 == null ? '–' : sg(s.gd15), s.gd15 == null ? C.ink : s.gd15 >= 0 ? C.win : C.loss],
    ['Sbires par minute', nf(s.csm, 1), '#e0b04f'], ['Vision par minute', nf(s.vpm, 2), '#4fbfa8'], ['Temps de jeu', `${nf(w.hours, 1)} h`, C.accent],
  ];
  const colW = (W - 2 * M) / 3;
  x.fillStyle = T(0.45); x.fillRect(M, y - 4, W - 2 * M, 2);
  cells.forEach(([lab, val, col], i) => {
    const cx = M + (i % 3) * colW + (i % 3 ? 28 : 0), cy = y + 52 + Math.floor(i / 3) * 128;
    text(lab, cx, cy, F(500, 26, BODY), C.muted, colW - 36);
    x.font = F(600, 72); let fs = 72; while (x.measureText(val).width > colW - 40 && fs > 40) { fs -= 4; x.font = F(600, fs); }
    glowOn(col === C.ink ? 'transparent' : col.replace('rgb(', 'rgba(').replace(')', ',.55)').replace(/^#(..)(..)(..)$/, (m, a, b2, c2) => `rgba(${parseInt(a, 16)},${parseInt(b2, 16)},${parseInt(c2, 16)},.55)`), 20); text(val, cx, cy + 70, F(600, fs), col); glowOff();
  });
  for (let i = 1; i < 3; i++) { x.fillStyle = C.line; x.fillRect(M + i * colW, y + 16, 2, 228); }
  x.fillStyle = T(0.45); x.fillRect(M, y + 256, W - 2 * M, 2);

  // champions les plus joues
  y = 912;
  text('Champions les plus joués', M, y, F(600, 26, BODY), C.gold);
  const top = r.champs.slice(0, 3);
  const icons = await Promise.all(top.map((c) => loadImg(img('champion', c.champ))));
  top.forEach((c, i) => {
    const cy = y + 26 + i * 76, wr = Math.round((c.w / c.g) * 100);
    if (icons[i]) { x.save(); x.beginPath(); x.roundRect(M, cy, 60, 60, 6); x.clip(); x.drawImage(icons[i], M, cy, 60, 60); x.restore(); }
    text(c.name, M + 88, cy + 44, F(600, 40), C.ink, 300);
    text(`${c.g} partie${c.g > 1 ? 's' : ''}`, M + 410, cy + 42, F(400, 28, BODY), C.muted);
    const bx = M + 590, bw = W - M - bx - 110;
    x.fillStyle = 'rgba(255,255,255,.07)'; x.fillRect(bx, cy + 24, bw, 14);
    glowOn(wr >= 50 ? 'rgba(91,141,239,.5)' : 'rgba(224,96,90,.5)', 12); x.fillStyle = wr >= 50 ? C.win : C.loss; x.fillRect(bx, cy + 24, bw * wr / 100, 14); glowOff();
    x.font = F(600, 40); const t = `${wr} %`; text(t, W - M - x.measureText(t).width, cy + 44, F(600, 40), C.ink);
  });

  // deux faits marquants
  y = 1262;
  const facts = [];
  if (w.kills) facts.push([`Meilleur score, avec ${w.kills.name}${w.kills.win ? '' : ' (défaite)'}`, `${w.kills.k} / ${w.kills.d} / ${w.kills.a}`]);
  if (w.lead && w.lead.gd15 > 0) facts.push([`Plus grosse avance${w.lead.opp ? ', contre ' + w.lead.opp : ''}`, `${sg(w.lead.gd15)} or à 15 min`]);
  x.fillStyle = T(0.45); x.fillRect(M, y - 92, W - 2 * M, 2);
  facts.slice(0, 2).forEach(([lab, val], i) => {
    const fx = M + i * ((W - 2 * M) / 2) + (i ? 28 : 0), fw = (W - 2 * M) / 2 - 36;
    text(lab, fx, y - 40, F(600, 24, BODY), C.gold, fw);
    text(val, fx, y + 6, F(600, 44), i ? (C.win) : C.ink, fw);
  });
  if (facts.length > 1) { x.fillStyle = C.line; x.fillRect(W / 2 + 2, y - 66, 2, 76); }
  x.font = F(400, 22, BODY); const foot = `${d.name}#${d.tag}, ${REG[d.region] || ''}`;
  text(foot, W - M - x.measureText(foot).width, H - 20, F(400, 22, BODY), C.muted);
}
function tabWrapped(t, d, reg, id, solo) {
  t.innerHTML = `<div class="wrapped"><div><canvas id="wcv" width="1080" height="1350" aria-label="Carte bilan de ${esc(d.name)}"></canvas></div>
    <div><h2 class="verdict">Carte à partager</h2>
    <p class="verdict-sub">Tes ${nf(d.report.stats.n)} dernières parties classées sur une image. Télécharge-la ou copie-la pour l'envoyer sur Discord.</p>
    <div class="acts"><button class="btn" id="dl" type="button">Télécharger l'image</button><button class="btn ghost" id="cp" type="button">Copier l'image</button></div></div></div>`;
  const cv = $('#wcv');
  drawWrapped(cv, d, solo);
  $('#dl').addEventListener('click', () => cv.toBlob((b) => { const a = document.createElement('a'); a.href = URL.createObjectURL(b); a.download = `ATM-${d.name}.png`; a.click(); }));
  $('#cp').addEventListener('click', (e) => cv.toBlob(async (b) => {
    try { await navigator.clipboard.write([new ClipboardItem({ 'image/png': b })]); e.target.textContent = 'Image copiée'; }
    catch (err) { e.target.textContent = 'Copie impossible ici, télécharge-la'; }
  }));
}

// ---------------------------------------------------------------- duel
const DUEL = [
  ['Victoires', (s) => s.wr, (v) => nf(v) + ' %', 1],
  ['KDA', (s) => s.kda, (v) => nf(v, 2), 1],
  ['Or à 15 min', (s) => s.gd15, (v) => sg(v), 1],
  ['Sbires à 10 min', (s) => s.csd10, (v) => sg(v, 1), 1],
  ['Sbires par minute', (s) => s.csm, (v) => nf(v, 1), 1],
  ['Vision par minute', (s) => s.vpm, (v) => nf(v, 2), 1],
  ['Participation', (s) => s.kp, (v) => nf(v) + ' %', 1],
  ['Morts avant 14 min', (s) => s.early, (v) => nf(v, 1), -1],
  ['Kills en solo', (s) => s.solo, (v) => nf(v, 1), 1],
];
async function duel(reg, a, b) {
  const form = `<form class="duel-form" id="duelForm" autocomplete="off"><input name="a" placeholder="Joueur 1 : Pseudo#TAG" value="${esc(a || '')}" aria-label="Joueur 1"><span class="x">contre</span><input name="b" placeholder="Joueur 2 : Pseudo#TAG" value="${esc(b || '')}" aria-label="Joueur 2"><button class="btn" type="submit">Lancer le duel</button></form>`;
  const bind = () => { const df = $('#duelForm'); attachSuggest(df.a, () => {}); attachSuggest(df.b, () => {}); df.addEventListener('submit', (e) => {
    e.preventDefault();
    const f = e.target, ok = (v) => /^.{1,32}#.{1,8}$/.test(v.trim());
    if (!ok(f.a.value) || !ok(f.b.value)) { problem('Il manque un joueur', 'Écris les deux Riot ID complets, avec le #tag.', false); view.insertAdjacentHTML('afterbegin', form); bind(); return; }
    go(`#/duel/${region}/${idPath(f.a.value)}/${idPath(f.b.value)}`);
  }); };
  if (!a || !b) { view.innerHTML = `<h2 class="verdict">Duel</h2><p class="verdict-sub">Compare deux joueurs sur leurs dernières parties classées : victoires, KDA, or à 15 min, farm, vision et morts en début de partie.</p>${form}`; bind(); return; }
  loading(`${a.split('#')[0]} contre ${b.split('#')[0]}`, 'Analyse des deux joueurs en cours.');
  let A, B;
  try { [A, B] = await Promise.all([api(`/api/profile?region=${reg}&id=${encodeURIComponent(a)}`), api(`/api/profile?region=${reg}&id=${encodeURIComponent(b)}`)]); }
  catch (e) { problem('Duel impossible', e.message, false); view.insertAdjacentHTML('afterbegin', form); bind(); return; }
  cache[`${reg}|${a}|20`] = A; cache[`${reg}|${b}|20`] = B;
  let sa = 0, sb = 0;
  const rows = DUEL.map(([lab, f, fmt, dir]) => {
    const va = f(A.report.stats), vb = f(B.report.stats);
    let win = 0;
    if (va != null && vb != null && va !== vb) win = (va - vb) * dir > 0 ? 1 : 2;
    if (win === 1) sa++; if (win === 2) sb++;
    const tot = Math.abs(va || 0) + Math.abs(vb || 0) || 1;
    const pa = Math.round((Math.abs(va || 0) / tot) * 100), pb = Math.round((Math.abs(vb || 0) / tot) * 100);
    return `<div class="duel-row"><span class="v ${win === 1 ? 'won' : ''}">${va == null ? '–' : fmt(va)}</span><span class="t l"><i style="width:${pa}%"></i></span><span class="lab">${lab}</span><span class="t r"><i style="width:${pb}%"></i></span><span class="v r ${win === 2 ? 'won' : ''}">${vb == null ? '–' : fmt(vb)}</span></div>`;
  }).join('');
  const sA = A.ranks.find((r) => r.queue === 'Solo/Duo'), sB = B.ranks.find((r) => r.queue === 'Solo/Duo');
  const verdict = sa === sb ? `Égalité, ${sa} partout` : `${sa > sb ? A.name : B.name} gagne ${Math.max(sa, sb)} duels sur ${sa + sb}`;
  view.innerHTML = `${form}<div class="duel-head">
    <a class="p" href="#/p/${reg}/${idPath(a)}" style="text-decoration:none"><img src="${img('profileicon', A.icon)}" alt=""><div><h2>${esc(A.name)}</h2><small class="muted">${esc(rankTxt(sA))} · ${esc(A.report.role_fr)}</small></div></a>
    <span class="vsx">VS</span>
    <a class="p r" href="#/p/${reg}/${idPath(b)}" style="text-decoration:none"><img src="${img('profileicon', B.icon)}" alt=""><div><h2>${esc(B.name)}</h2><small class="muted">${esc(rankTxt(sB))} · ${esc(B.report.role_fr)}</small></div></a></div>
    <h2 class="duel-verdict">${esc(verdict)}</h2>${rows}
    <p class="legend">Calculé sur les ${A.report.stats.n} et ${B.report.stats.n} dernières parties classées de chacun. Pour « Morts avant 14 min », le plus bas gagne.</p>`;
  bind();
}

// ---------------------------------------------------------------- en direct
async function live(reg, id, local) {
  const form = `<form class="live-form" id="liveForm" autocomplete="off"><input name="id" placeholder="Pseudo#TAG d'un joueur en partie" value="${esc(id || '')}" aria-label="Riot ID"><button class="btn" type="submit">Voir la partie</button>${typeof publicSite !== 'undefined' && publicSite ? '' : '<a class="btn ghost" href="#/live/local">Ma partie (ce PC)</a>'}</form>`;
  const bind = () => { const lf = $('#liveForm'); attachSuggest(lf.id, (p) => go(`#/live/${region}/${idPath(p.name + '#' + p.tag)}`)); lf.addEventListener('submit', (e) => { e.preventDefault(); const v = readId(e.target); if (v) go(`#/live/${region}/${idPath(v)}`); }); };
  if (!id && !local) { view.innerHTML = `<h2 class="verdict">Partie en direct</h2><p class="verdict-sub">Les dix joueurs d'une partie en cours : rang, maîtrise du champion joué, et qui découvre son champion.</p>${form}`; bind(); return; }
  loading('Recherche de la partie', local ? 'Lecture de la partie en cours sur ce PC.' : `${id} est-il en jeu ?`);
  let g;
  try { g = await api(local ? `/api/live?region=${reg}&local=1` : `/api/live?region=${reg}&id=${encodeURIComponent(id)}`); } catch (e) { problem('Partie introuvable', e.message, false); view.insertAdjacentHTML('afterbegin', form); bind(); return; }
  if (!g.live) {
    view.innerHTML = local
      ? `${form}<div class="problem"><h2>Aucune partie en cours sur ce PC</h2><p>League doit être en partie (pas dans le salon ni la sélection des champions). Réessaie une fois l'écran de chargement passé.</p></div>`
      : `${form}<div class="problem"><h2>Riot ne trouve pas de partie pour ${esc(g.name)}</h2><p>Soit la partie n'a pas encore commencé, soit c'est un mode que Riot ne montre pas (Arena, Swiftplay, entraînement, partie personnalisée), soit le joueur est sur un autre serveur que ${REG[reg] || reg}.</p><p>${typeof publicSite !== 'undefined' && publicSite ? '' : 'Si c\'est ta partie, sur ce PC : <a class="btn" href="#/live/local">Ma partie (ce PC)</a> '}<a class="btn ghost" href="#/p/${reg}/${idPath(id)}">Voir son profil</a></p></div>`;
    bind(); return;
  }
  // ---- facon Porofessor : une ligne par equipe (resume a gauche, 5 fiches), stats chargees joueur par joueur ----
  const solo = (p) => p.ranks.find((r) => r.queue === 'Solo/Duo');
  const wrOf = (r) => (r ? Math.round((r.w / Math.max(1, r.w + r.l)) * 100) : null);
  const bar = (pct, cls = '') => `<span class="lv-bar ${cls}"><i style="width:${Math.max(3, Math.min(100, pct || 0))}%"></i></span>`;
  const kdaTxt = (k) => `${nf(k[0], 1)} / <b class="loss-t">${nf(k[1], 1)}</b> / ${nf(k[2], 1)}`;
  const card = (p, i) => {
    const r = solo(p), hidden = !p.puuid || /caché/i.test(p.name);
    const pts = p.mastery && p.mastery.points;
    return `<article class="lv-card${p.me ? ' me' : ''}" data-i="${i}">
      <header>${champImg(p.champ)}<div><a href="#/p/${reg}/${idPath(p.name + '#' + p.tag)}">${esc(p.name || 'Joueur caché')}</a><small>${esc(p.champ_name || '?')}${pts ? ` · ${nf(pts)} pts` : ''}</small></div>
        <span class="sp">${p.spells.map((x) => `<img src="${img('spell', x)}" alt="">`).join('')}</span></header>
      ${hidden ? '<div class="lv-hide">Profil masqué par le joueur</div>' : `
      <div class="lv-champ"><div class="lv-skel" data-f="champ">Ses parties sur ce champion…</div></div>
      <div class="lv-rank">${r ? `${rankImg(r.tier)}<div><b>${TIER[r.tier] || r.tier}${apex(r.tier) ? '' : ' ' + r.div}</b> <small>${nf(r.lp)} LP</small>${bar(wrOf(r), wrOf(r) >= 50 ? 'w' : 'l')}<small>${wrOf(r)} % · ${r.w + r.l} parties</small></div>` : '<div><b>Non classé</b><small>en Solo/Duo</small></div>'}</div>
      <div class="lv-form"><div class="lv-skel" data-f="form">Forme récente…</div></div>
      <div class="lv-tags" data-f="tags"></div>`}
    </article>`;
  };
  const side = (tid) => {
    const ps = g.players.filter((p) => p.team === tid);
    const vals = ps.map(solo).filter(Boolean).map((r) => (TIER_N[r.tier] ?? 0) + (apex(r.tier) ? 0 : DIV_N[r.div] ?? 0));
    const avgN = vals.length ? Math.round(vals.reduce((x, y) => x + y, 0) / vals.length) : null;
    const tierOf = (n) => { const e = Object.entries(TIER_N).filter(([, v]) => v <= n).pop(); return e ? `${TIER[e[0]]}${apex(e[0]) ? '' : ' ' + ['IV', 'III', 'II', 'I'][n - e[1]]}` : '?'; };
    const wrs = ps.map((p) => wrOf(solo(p))).filter((x) => x != null);
    const bans = (g.bans || []).filter((b) => b.team === tid);
    return `<aside class="lv-side t${tid}"><h2>${tid === 100 ? 'Équipe bleue' : 'Équipe rouge'}</h2>
      ${bans.length ? `<div class="lv-bans">${bans.map((b) => champImg(b.champ)).join('')}</div>` : ''}
      <dl><dt>Rang moyen</dt><dd>${avgN == null ? '–' : tierOf(avgN)}</dd>
      <dt>Victoires (saison)</dt><dd>${wrs.length ? Math.round(wrs.reduce((x, y) => x + y, 0) / wrs.length) + ' %' : '–'}</dd>
      <dt>KDA récent</dt><dd data-team-kda="${tid}">…</dd></dl></aside>`;
  };
  const idx = g.players.map((p, i) => i);
  const row = (tid) => `<section class="lv-row">${side(tid)}<div class="lv-cards">${idx.filter((i) => g.players[i].team === tid).map((i) => card(g.players[i], i)).join('')}</div></section>`;
  view.innerHTML = `${form}<div class="lv-head"><h1>${esc(g.mode)}</h1><p class="muted">Partie de ${esc(g.name)} · commencée il y a ${Math.max(1, Math.round((g.length || 0) / 60))} min${g.local ? ' · lue sur ce PC' : ''}</p></div>
    ${row(100)}${row(200)}`;
  bind();
  // fiches : chargees 2 par 2 (la cle Riot limite le rythme) ; le KDA d'equipe se met a jour au fil de l'eau
  const kdas = { 100: [], 200: [] };
  const fill = async (i) => {
    const p = g.players[i], el = view.querySelector(`.lv-card[data-i="${i}"]`);
    if (!el || !p.puuid || /caché/i.test(p.name)) return;
    let c; try { c = await api(`/api/pcard?region=${g.region || reg}&puuid=${encodeURIComponent(p.puuid)}&champ=${encodeURIComponent(p.champ || '')}&mastery=${(p.mastery && p.mastery.points) || 0}`); } catch (e) { c = null; }
    if (!document.body.contains(el)) return;
    const champBox = el.querySelector('[data-f="champ"]'), formBox = el.querySelector('[data-f="form"]'), tagBox = el.querySelector('[data-f="tags"]');
    if (!c || !c.n) { if (champBox) champBox.outerHTML = '<p class="muted">Pas de partie classée récente</p>'; if (formBox) formBox.outerHTML = ''; return; }
    const cw = c.champ.g ? Math.round(c.champ.w / c.champ.g * 100) : null;
    champBox.outerHTML = c.champ.g
      ? `<p class="lv-kda">${kdaTxt(c.champ.kda)}</p>${bar(cw, cw >= 50 ? 'w' : 'l')}<small>${cw} % sur ${c.champ.g} partie${c.champ.g > 1 ? 's' : ''} récente${c.champ.g > 1 ? 's' : ''} avec ce champion</small>`
      : `<p class="lv-kda muted">Pas joué récemment</p><small>KDA global ${kdaTxt(c.kda)}</small>`;
    const wr = Math.round(c.w / c.n * 100);
    formBox.outerHTML = `<div class="lv-dots" title="${c.form.length} dernières classées, la plus récente à gauche">${c.form.map((w) => `<i class="${w ? 'w' : 'l'}"></i>`).join('')}</div>
      <small>${wr} % sur ses ${c.n} dernières${c.role ? ` · ${roleIcon(c.role)} ${ROLE_FR[c.role] || ''}` : ''}</small>`;
    tagBox.innerHTML = c.tags.map((t) => `<span class="tg ${t.c}">${esc(t.t)}</span>`).join('');
    kdas[p.team].push(c.kda);
    const tk = view.querySelector(`[data-team-kda="${p.team}"]`);
    if (tk) { const L = kdas[p.team]; const m = [0, 1, 2].map((j) => L.reduce((x, y) => x + y[j], 0) / L.length); tk.textContent = nf((m[0] + m[2]) / Math.max(0.5, m[1]), 2) + (L.length < 5 ? ` (${L.length} joueurs sur 5)` : ''); }
  };
  const order = [...idx].sort((x, y) => (g.players[y].me ? 1 : 0) - (g.players[x].me ? 1 : 0));
  (async () => { for (let k = 0; k < order.length; k += 2) await Promise.all([fill(order[k]), order[k + 1] != null ? fill(order[k + 1]) : null]); })();
}

// ---------------------------------------------------------------- navigation
// survol d'un lien de profil : on commence a le charger (il s'ouvre presque tout de suite au clic)
let hoverT = 0;
document.addEventListener('mouseover', (e) => {
  const a = e.target.closest && e.target.closest('a[href^="#/p/"]');
  clearTimeout(hoverT);
  if (!a) return;
  hoverT = setTimeout(() => {
    const m = decodeURIComponent(a.getAttribute('href')).match(/^#\/p\/([a-z0-9]+)\/([^/]+)\/([^/]+)/i);
    if (m) profilePrefetch(m[1], `${m[2]}#${m[3]}`);
  }, 150);
});
document.addEventListener('mouseover', (e) => {
  const a = e.target.closest && e.target.closest('a[href^="#/champion/"], a[href^="#/matchups/"], tr[data-href^="#/champion/"]');
  if (!a) return;
  const h = decodeURIComponent(a.getAttribute('href') || a.dataset.href || '');
  let m = h.match(/^#\/champion\/([^/]+)(?:\/([^/]+))?(?:\/([^/]+))?/);
  if (m) { const mode = MODES[m[2]] ? m[2] : 'ranked'; apiWarm(`/api/champion?key=${encodeURIComponent(m[1])}&mode=${mode}${m[3] ? '&role=' + m[3] : ''}`); return; }
  m = h.match(/^#\/matchups\/([^/]+)\/([^/]+)/);
  if (m) apiWarm(`/api/matchup2?a=${encodeURIComponent(m[1])}&b=${encodeURIComponent(m[2])}`);
}, { passive: true });

// ---------------------------------------------------------------- transitions entre les pages
// La page actuelle reste a l'ecran (legerement estompee, fine barre doree en haut) jusqu'a ce que la
// suivante ait du contenu, puis fondu tres court. Retour arriere : la position de defilement revient.
let navPending = false, navT = 0, navRestore = 0, navType = '', navPrev = location.hash;
const scrollMem = {};
if (window.navigation) navigation.addEventListener('navigate', (e) => { navType = e.navigationType; });
function navDone() {
  navPending = false; clearTimeout(navT);
  document.body.classList.remove('nav-wait');
  const y = navRestore; navRestore = 0;
  scrollTo(0, y); smooth.pos = smooth.target = scrollY;
  if (y > scrollY + 4) setTimeout(() => { scrollTo(0, y); smooth.pos = smooth.target = scrollY; }, 250);
  view.classList.remove('enter'); void view.offsetWidth; view.classList.add('enter');
}
new MutationObserver(() => {
  if (!navPending) return;
  if (view.childElementCount === 1 && view.firstElementChild.classList.contains('loading')) return;
  navDone();
}).observe(view, { childList: true });
function route() {
  NAV++;
  const prevBase = (navPrev.match(/^#\/p\/[^/]+\/[^/]+\/[^/]+/) || [''])[0];
  scrollMem[navPrev] = scrollY;
  navRestore = navType === 'traverse' ? (scrollMem[location.hash] || 0) : (prevBase && location.hash.startsWith(prevBase + '/') ? scrollY : 0);
  navType = ''; navPrev = location.hash;
  navPending = true; navLoad = null; clearTimeout(navT);
  navT = setTimeout(() => {
    if (!navPending) return;
    document.body.classList.add('nav-wait');
    // chargement long (profil jamais vu, page qui attend le serveur) : ecran de chargement classique
    navT = setTimeout(() => {
      if (!navPending) return;
      document.body.classList.remove('nav-wait');
      const l = navLoad; navLoad = null;
      const onlyLoading = view.childElementCount === 1 && view.firstElementChild.classList.contains('loading');
      if (!onlyLoading) {
        view.innerHTML = '';
        if (l) loading(l[0], l[1]); else view.innerHTML = '<div class="loading"><div class="bar"><i></i></div><p class="muted">Chargement…</p></div>';
      }
      scrollTo(0, 0);
    }, 2500);
  }, 90);
  document.body.classList.remove('home');
  document.querySelectorAll('.sugg').forEach((b) => { b.hidden = true; });
  const parts = (location.hash || (location.pathname.length > 1 ? '#' + location.pathname : '')).replace(/^#\/?/, '').split('/').map((x) => { try { return decodeURIComponent(x); } catch (e) { return x; } });
  if (smooth.raf) { cancelAnimationFrame(smooth.raf); smooth.raf = 0; }
  const [page, reg, n1, t1, n2, t2] = parts;
  // le serveur d'une page (#/p/kr/...) s'affiche dans la recherche, sans devenir le serveur par defaut
  const pageReg = reg && REG[reg] ? reg : region;
  // titre de l'onglet / de la fenetre (les pages qui en ont un plus precis le remplacent)
  const TITLES = { tierlist: 'Tierlist & Builds', champion: 'Tierlist & Builds', p: n1 ? `${n1}#${t1 || ''}` : 'Profil', live: 'Partie en direct', game: 'Partie', ladder: 'Classements', watch: 'Regarder', pros: 'Équipes pros', studio: 'Statistiques', matchups: 'Matchups', multi: 'Recherche multiple', recordings: 'Enregistrements', champselect: 'Sélection', collections: 'Collections', settings: 'Réglages', overlays: 'Overlays', duel: 'Duel', search: 'Chercher un joueur' };
  document.title = TITLES[page] ? `${TITLES[page]} | ATMapp` : 'ATMapp : stats, builds et overlay League of Legends';
  $('#topSearch').region.value = pageReg;
  if (typeof sideActive === 'function') sideActive();
  const pub = typeof publicSite !== 'undefined' && publicSite;
  if (pub && (['overlays', 'recordings', 'champselect', 'collections'].includes(page) || (page === 'live' && reg === 'local'))) return appOnly(page);
  if (page === 'p' && n1 && t1) return profile(reg, `${n1}#${t1}`, n2 || 'bilan');
  if (page === 'game' && n1) return gamePage(reg, n1, t1, n2);
  if (page === 'ladder') return ladderPage(reg, n1);
  if (page === 'overlays') return overlaysPage();
  if (page === 'watch') return watchPage(reg);
  if (page === 'pros') return prosPage(reg);
  if (page === 'studio') return studioPage();
  if (page === 'matchups') return matchupsPage(reg, n1);
  if (page === 'recordings') return recordingsPage(reg);
  if (page === 'champselect') return champSelectPage();
  if (page === 'collections') return collectionsPage(reg);
  if (page === 'settings') return settingsPage();
  if (page === 'search') return home();
  if (page === 'conditions' || page === 'confidentialite') return legalPage(page);
  if (page === 'multi') return multiPage(REG[reg] ? reg : region, n1 || '');
  if (page === 'duel') return duel(pageReg, n1 && t1 ? `${n1}#${t1}` : '', n2 && t2 ? `${n2}#${t2}` : '');
  if (page === 'live') return reg === 'local' ? live(region, '', true) : live(pageReg, n1 && t1 ? `${n1}#${t1}` : '');
  if (page === 'tierlist') return tierlist(reg || 'ranked', n1);
  if (page === 'champion' && reg) return championPage(reg, n1, t1);
  dashboard();
}

// ---------------------------------------------------------------- defilement fluide (molette) + leger flou de vitesse
const smooth = { pos: 0, target: 0, raf: 0 };
(function () {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const max = () => document.documentElement.scrollHeight - innerHeight;
  const step = () => {
    const diff = smooth.target - smooth.pos;
    smooth.pos = Math.abs(diff) < 0.6 ? smooth.target : smooth.pos + diff * 0.11;
    scrollTo(0, smooth.pos);
    smooth.raf = smooth.pos === smooth.target ? 0 : requestAnimationFrame(step);
  };
  addEventListener('wheel', (e) => {
    if (e.ctrlKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return; // zoom, defilement horizontal : comportement normal
    e.preventDefault();
    if (!smooth.raf) smooth.pos = smooth.target = scrollY;
    const d = e.deltaMode === 1 ? e.deltaY * 40 : e.deltaMode === 2 ? e.deltaY * innerHeight : e.deltaY;
    smooth.target = Math.max(0, Math.min(max(), smooth.target + d * 1.15));
    if (!smooth.raf) smooth.raf = requestAnimationFrame(step);
  }, { passive: false });
  // barre de defilement, clavier, changement de page : on se recale
  addEventListener('scroll', () => { if (!smooth.raf) smooth.pos = smooth.target = scrollY; }, { passive: true });
})();

// menu en tiroir sur telephone
(function () {
  const b = document.getElementById('nav-menu');
  if (!b) return;
  const set = (on) => { document.body.classList.toggle('menu-open', on); b.setAttribute('aria-expanded', on ? 'true' : 'false'); };
  b.addEventListener('click', () => set(!document.body.classList.contains('menu-open')));
  document.addEventListener('click', (e) => { if (document.body.classList.contains('menu-open') && !e.target.closest('.side') && !e.target.closest('#nav-menu')) set(false); });
  addEventListener('hashchange', () => set(false));
})();

(async function init() {
  try { status = await api('/api/status', true); } catch (e) { /* serveur injoignable : la recherche affichera l'erreur */ }
  // client.js doit etre charge avant la premiere page (sinon le tableau de bord n'existe pas encore)
  if (document.readyState === 'loading') await new Promise((r) => addEventListener('DOMContentLoaded', r, { once: true }));
  // une seule fois : le serveur par defaut redevient celui de ton compte (avant, chaque page visitee le changeait)
  try { if (!localStorage.getItem('atm-region-fix')) { const me = typeof meGet === 'function' && meGet(); if (me && me.region && REG[me.region]) setRegion(me.region); localStorage.setItem('atm-region-fix', '1'); } } catch (e) { /* ignore */ }
  const ts = $('#topSearch');
  ts.region.innerHTML = regionOptions();
  attachSuggest(ts.id, (p, reg) => { setRegion(reg); ts.id.value = ''; go(`#/p/${reg}/${idPath(p.name + '#' + p.tag)}`); });
  ts.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(ts); if (id) { setRegion(ts.region.value); ts.id.value = ''; go(`#/p/${region}/${idPath(id)}`); } });
  const b = $('#banner');
  if (status.demo) { b.hidden = false; b.textContent = 'Mode démo : les joueurs et les parties sont fictifs. Lance site.bat (sans démo) pour analyser de vrais joueurs.'; }
  else if (!status.key) { b.hidden = false; b.textContent = 'Aucune clé Riot : copie ta clé du jour sur developer.riotgames.com puis lance cle-riot.bat.'; }
  window.addEventListener('hashchange', route);
  route();
  setTimeout(() => {
    apiWarm(`/api/tierlist?mode=ranked${tlRank ? '&rank=' + tlRank : ''}`); apiWarm('/api/dd');
    setTimeout(() => apiWarm('/api/studio'), 1500);
    const me = typeof meGet === 'function' && meGet();
    if (me && me.name && me.tag) profilePrefetch(me.region || region, `${me.name}#${me.tag}`);
  }, 1200);
})();
