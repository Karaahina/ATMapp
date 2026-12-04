// ATM : interface du site (sans framework). Pages : accueil, profil (bilan, matchups, parties, champions, Wrapped), duel, en direct.
const $ = (s, el = document) => el.querySelector(s);
const view = $('#view');
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const nf = (n, d = 0) => (n == null ? '–' : Number(n).toLocaleString('fr-FR', { minimumFractionDigits: d, maximumFractionDigits: d }));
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

async function api(path) {
  const r = await fetch(path);
  const j = await r.json().catch(() => ({ error: `Le serveur ATM n'est pas à jour (erreur ${r.status}) : ferme sa fenêtre noire et relance site.bat.` }));
  if (!r.ok || j.error) throw new Error(j.error || `Erreur ${r.status}`);
  return j;
}
function loading(title, line) {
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
    <h1>ATM</h1>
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
  widget($('#wArena'), 'arena');
}
async function widget(el, mode) {
  let d;
  try { d = await tierData(mode); } catch (e) { el.innerHTML = `<p class="muted">${esc(e.message)}</p>`; return; }
  if (!d.champs.length) { el.innerHTML = `<a class="w-title" href="#/tierlist/${mode}">${MODES[mode]} : pas encore de données</a><p class="muted">La collecte d'ATM App remplit cette liste au fil des parties.</p>`; return; }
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
const dwr = (v) => (v == null ? '<span class="muted">–</span>' : `<span class="${v > 0 ? 'win-t' : v < 0 ? 'loss-t' : 'muted'}">${v > 0 ? '+' : v < 0 ? '−' : '±'}${nf(Math.abs(v), 1)} %</span>`);
const champLink = (c, mode) => `#/champion/${encodeURIComponent(c.key)}/${mode}${c.role ? '/' + c.role : ''}`;
function rowLinks(el) { el.querySelectorAll('tr[data-href]').forEach((tr) => tr.addEventListener('click', (e) => { if (!e.target.closest('a')) go(tr.dataset.href); })); }
const tierCache = {};
async function tierData(mode) {
  const c = tierCache[mode];
  if (c && Date.now() - c.at < 60000) return c.d;
  const d = await api(`/api/tierlist?mode=${mode}`);
  tierCache[mode] = { at: Date.now(), d };
  return d;
}

async function tierlist(mode, roleSel) {
  mode = MODES[mode] ? mode : 'ranked';
  let d;
  try { d = await tierData(mode); } catch (e) { problem('Tierlist indisponible', e.message); return; }
  const arena = mode === 'arena', ranked = mode === 'ranked';
  const st = { role: ranked && ROLE_FR[roleSel] ? roleSel : 'ALL', q: '', sort: 'score', dir: -1 };
  const upd = d.updated ? new Date(d.updated * 1000).toLocaleString('fr-FR', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' }) : '';
  view.innerHTML = `<section class="tl-head">
      <div><h1>Tierlist & Builds <span class="chip">${esc(d.rank)}${d.patch ? ', ' + esc(d.patch) : ''}</span></h1>
      <p>Calculée sur les parties ${ranked ? 'classées des joueurs Diamant II et plus' : MODES[mode]} collectées par ATM App sur ${esc(d.region)}. Tier = winrate lissé et popularité, comparés aux autres champions du même rôle.${upd ? ` Mise à jour : ${upd}.` : ''}</p></div>
      <div class="count"><small>Parties analysées</small><b class="num">${nf(d.matches)}</b></div>
    </section>
    <nav class="tabs">${Object.entries(MODES).map(([k, l]) => `<a href="#/tierlist/${k}" class="${k === mode ? 'on' : ''}">${l}</a>`).join('')}</nav>
    <div class="filters">${ranked ? `<div class="roles"><button type="button" data-role="ALL" title="Tous les rôles">Tous</button>${Object.keys(ROLE_FR).map((r) => `<button type="button" data-role="${r}" title="${ROLE_FR[r]}">${roleIcon(r)}</button>`).join('')}</div>` : ''}
      <input type="search" id="tlq" placeholder="Rechercher un champion" aria-label="Rechercher un champion"></div>
    <div class="tl-wrap"><table class="tl"><thead><tr>
      <th class="rk">#</th><th>Champion</th><th data-s="tier">Tier</th>
      ${arena ? '<th data-s="pl">Place moy.</th><th data-s="top1">Top 1</th>' : '<th data-s="wr">Winrate</th>'}
      <th data-s="pr">Pickrate</th><th data-s="g">Parties</th></tr></thead><tbody id="tlb"></tbody></table></div>`;
  if (!d.champs.length) { $('#tlb').innerHTML = `<tr><td colspan="7" class="muted" style="padding:24px">Pas encore de données ${MODES[mode]} sur ce patch : la collecte d'ATM App remplit cette liste au fil des parties.</td></tr>`; return; }
  const TORD = { 'S+': 6, S: 5, A: 4, B: 3, C: 2, D: 1 };
  const draw = () => {
    let list = d.champs.filter((c) => (st.role === 'ALL' || c.role === st.role) && (!st.q || c.name.toLowerCase().includes(st.q)));
    const key = st.sort;
    list = list.slice().sort((a, b) => {
      const va = key === 'tier' ? TORD[a.tier] * 1000 + a.score : key === 'pl' ? -a.pl : a[key];
      const vb = key === 'tier' ? TORD[b.tier] * 1000 + b.score : key === 'pl' ? -b.pl : b[key];
      return (vb - va) * (st.dir === -1 ? 1 : -1);
    });
    $('#tlb').innerHTML = list.map((c, i) => `<tr data-href="${champLink(c, mode)}"><td class="rk">${i + 1}</td>
      <td class="ch"><a href="${champLink(c, mode)}">${champImg(c.champ)}<b>${esc(c.name)}</b>${roleIcon(c.role)}</a></td><td>${tierBadge(c.tier)}</td>
      ${arena ? `<td><b class="num">${nf(c.pl, 2)}</b></td><td><b class="num">${nf(c.top1, 1)} %</b></td>` : `<td><b class="num">${nf(c.wr, 1)} %</b><small>${dwr(c.dwr)}</small></td>`}
      <td><b class="num">${nf(c.pr, 1)} %</b></td><td class="muted num">${nf(c.g)}</td></tr>`).join('') || `<tr><td colspan="7" class="muted" style="padding:24px">Aucun champion ne correspond.</td></tr>`;
    rowLinks($('#tlb'));
    view.querySelectorAll('[data-role]').forEach((b) => b.classList.toggle('on', b.dataset.role === st.role));
    view.querySelectorAll('th[data-s]').forEach((th) => th.classList.toggle('on', th.dataset.s === st.sort));
  };
  view.querySelectorAll('[data-role]').forEach((b) => b.addEventListener('click', () => { st.role = b.dataset.role; history.replaceState(null, '', `#/tierlist/${mode}${st.role !== 'ALL' ? '/' + st.role : ''}`); draw(); }));
  $('#tlq').addEventListener('input', (e) => { st.q = e.target.value.trim().toLowerCase(); draw(); });
  view.querySelectorAll('th[data-s]').forEach((th) => th.addEventListener('click', () => { if (st.sort === th.dataset.s) st.dir *= -1; else { st.sort = th.dataset.s; st.dir = -1; } draw(); }));
  draw();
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
      <section class="card"><h2>Runes</h2>${d.runes.keystones.map((r) => pickRow(img2('rune', r.id, 'rn'), r.name, r)).join('')}
        <h3>Arbre secondaire</h3>${d.runes.secondary.map((r) => pickRow(img2('rune', r.id, 'rn'), r.name, r)).join('')}</section>
      <section class="card"><h2>Sorts d'invocateur</h2>${d.spells.map((x) => pickRow(`<span class="sps">${x.spells.map((s) => img2('spell', s)).join('')}</span>`, x.spells.map((s) => SPELL_FR[s] || s.replace('Summoner', '')).join(' + '), x)).join('')}
        <h2 class="mt">Ordre des compétences</h2>${sk ? `<div class="skills">${sk.split('').map((k, i) => `<kbd>${k}</kbd>${i < 2 ? '<span>›</span>' : ''}`).join('')}</div>` : ''}
        ${d.skills.map((x) => pickRow(`<span class="skm">${esc(x.order.split('').join(' › '))}</span>`, `${x.order[0]} en premier, puis ${x.order[1]}`, x)).join('')}</section>
      <section class="card wide"><h2>Objets principaux</h2><div class="items">${d.items.core.map((i) => `<div class="it">${img2('item', i.id)}<b>${esc(i.name)}</b><small>${nf(i.pick, 1)} % · <span class="${i.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(i.wr, 1)} %</span></small></div>`).join('')}</div>
        ${d.items.boots.length ? `<h3>Bottes</h3><div class="items">${d.items.boots.map((i) => `<div class="it">${img2('item', i.id)}<b>${esc(i.name)}</b><small>${nf(i.pick, 1)} % · <span class="${i.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(i.wr, 1)} %</span></small></div>`).join('')}</div>` : ''}</section>
      <section class="card"><h2>Fort contre</h2>${d.matchups.strong.map(muRow).join('') || '<p class="muted">Pas assez de parties.</p>'}</section>
      <section class="card"><h2>Faible contre</h2>${d.matchups.weak.map(muRow).join('') || '<p class="muted">Pas assez de parties.</p>'}</section>
    </div><p class="legend">Matchups : winrate face au champion adverse du même poste, à partir de ${nf(d.matchups.min)} parties.</p>`;
  } else {
    const augRow = (a) => `<div class="pk">${img2('aug', a.id, 'aug r' + (a.rarity ?? 0))}<div><b>${esc(a.name)}</b><small>${nf(a.pick, 1)} % · ${nf(a.g)} parties</small></div>
      ${arena ? `<span class="num">${nf(a.pl, 2)}<small>place</small></span><span class="num win-t">${nf(a.top1, 1)} %<small>top 1</small></span>` : `<span class="num ${a.wr >= 50 ? 'win-t' : 'loss-t'}">${nf(a.wr, 1)} %</span>`}</div>`;
    body = `<div class="bgrid">
      ${mode === 'aram' ? '' : `<section class="card"><h2>Meilleurs augments</h2>${d.augments.best.map(augRow).join('') || '<p class="muted">Pas assez de parties.</p>'}</section>
      <section class="card"><h2>Augments les plus pris</h2>${d.augments.popular.map(augRow).join('')}</section>`}
      <section class="card wide"><h2>Objets</h2><div class="items">${d.items.core.map((i) => `<div class="it">${img2('item', i.id)}<b>${esc(i.name)}</b><small>${nf(i.pick, 1)} %${arena ? ` · place ${nf(i.pl, 2)}` : ` · ${nf(i.wr, 1)} %`}</small></div>`).join('')}</div></section></div>`;
  }
  const stats = ranked
    ? [['Winrate', `${nf(e.wr, 1)} %`], ['Pickrate', `${nf(e.pr, 1)} %`], ['Parties', nf(e.g)]]
    : arena ? [['Place moyenne', nf(d.stats.pl, 2)], ['Top 1', `${nf(d.stats.top1, 1)} %`], ['Parties', nf(d.g)]] : [['Winrate', `${nf(d.stats.wr, 1)} %`], ['Pickrate', `${nf(e.pr, 1)} %`], ['Parties', nf(d.g)]];
  view.innerHTML = `<section class="ch-head">${champImg(d.champ, 'big')}<div><h1>${esc(d.name)} ${tierBadge(e.tier)}</h1>
      <p class="muted">Build ${MODES[mode]}${e.role ? ' ' + ROLE_FR[e.role] : ''}, patch ${esc(d.patch || '?')}</p>
      ${d.roles.length > 1 ? `<div class="roles">${d.roles.map((r) => `<a class="${r.role === e.role ? 'on' : ''}" href="#/champion/${encodeURIComponent(d.key)}/${mode}/${r.role}">${roleIcon(r.role)}${ROLE_FR[r.role]} <small>${nf(r.pr, 1)} %</small></a>`).join('')}</div>` : ''}</div>
      <div class="ch-stats">${stats.map(([l, v]) => `<div><b class="num">${v}</b><small>${l}</small></div>`).join('')}</div></section>
    <nav class="tabs">${Object.entries(MODES).map(([k, l]) => `<a href="#/champion/${encodeURIComponent(d.key)}/${k}" class="${k === mode ? 'on' : ''}">${l}</a>`).join('')}</nav>${body}`;
  banner($('.ch-head'), d.champ);
}

// ---------------------------------------------------------------- profil
const cache = {};
const FRESH_MS = 60000;
const freshKey = (reg, id) => `atm-fresh|${reg}|${id}`.toLowerCase();
const freshLeft = (reg, id) => { try { return Math.max(0, FRESH_MS - (Date.now() - Number(localStorage.getItem(freshKey(reg, id)) || 0))); } catch (e) { return 0; } };
async function profile(reg, id, tab, count, fresh) {
  const key = `${reg}|${id}|${count || 20}`;
  let d = fresh ? null : cache[key];
  if (!d) {
    loading(id.split('#')[0], fresh ? 'Recherche des nouvelles parties…' : `Analyse des ${count || 20} dernières parties classées, minute par minute. La première fois, compte jusqu'à une minute (la clé Riot limite le nombre de requêtes).`);
    try { d = cache[key] = await api(`/api/profile?region=${reg}&id=${encodeURIComponent(id)}${count ? '&count=' + count : ''}${fresh ? '&fresh=1' : ''}`); }
    catch (e) { problem('Profil indisponible', e.message); return; }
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
        <div class="lead-split"><div><span class="big win-t num">${s.wr_ahead == null ? '–' : nf(s.wr_ahead) + ' %'}</span><br>de victoires avec de l'avance à 15 min <span class="muted">(${nf(s.n_ahead)} parties)</span></div>
          <div><span class="big loss-t num">${s.wr_behind == null ? '–' : nf(s.wr_behind) + ' %'}</span><br>de victoires en retard à 15 min <span class="muted">(${nf(s.n_behind)} parties)</span></div></div>
        <h2>Forme récente</h2><div class="form" aria-label="Résultats, du plus récent au plus ancien">${r.form.map((w) => `<i class="${w ? 'w' : ''}" title="${w ? 'Victoire' : 'Défaite'}"></i>`).join('')}</div>
        <h2>Maîtrise</h2><ul class="mast">${d.mastery.map((m) => `<li>${champImg(m.champ)}<b>${esc(m.name || '?')}</b><span><span class="num">${nf(m.points)}</span> <span class="muted">niv. ${nf(m.level)}</span></span></li>`).join('')}</ul>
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
  t.innerHTML = `<table class="list"><thead><tr><th>Champion</th><th>Parties</th><th>Victoires</th><th>KDA</th><th>Sbires/min</th><th>Or à 15 min</th></tr></thead><tbody>
    ${d.report.champs.map((c) => `<tr><td>${champImg(c.champ)}${esc(c.name)}</td><td>${c.g}</td><td class="${c.w / c.g >= 0.5 ? 'win-t' : 'loss-t'}">${Math.round((c.w / c.g) * 100)} %</td><td>${nf(c.kda, 2)}</td><td>${nf(c.csm, 1)}</td><td class="${tone(c.gd15)}">${sg(c.gd15)}</td></tr>`).join('')}
  </tbody></table>`;
}

// ---------------------------------------------------------------- Wrapped (image partageable)
function loadImg(src) { return new Promise((ok) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => ok(null); i.src = src; }); }
async function drawWrapped(cv, d, solo) {
  await document.fonts.ready;
  const w = d.report.wrapped, s = d.report.stats;
  const x = cv.getContext('2d'), W = 1080, H = 1350;
  cv.width = W; cv.height = H;
  x.fillStyle = '#090b14'; x.fillRect(0, 0, W, H);
  const glow = (cx, cy, r, c) => { const g = x.createRadialGradient(cx, cy, 0, cx, cy, r); g.addColorStop(0, c); g.addColorStop(1, 'rgba(0,0,0,0)'); x.fillStyle = g; x.fillRect(0, 0, W, H); };
  glow(120, 80, 700, 'rgba(155,108,255,.30)'); glow(1000, 1250, 650, 'rgba(63,211,255,.18)');
  const main = w.main && await loadImg(img('champion', w.main.champ));
  if (main) { x.save(); x.globalAlpha = 0.22; x.drawImage(main, W - 620, 40, 600, 600); x.restore(); }
  const F = (wt, sz, fam = 'Rajdhani') => `${wt} ${sz}px "${fam}", "Arial Narrow", Arial, sans-serif`;
  x.fillStyle = '#8b91b8'; x.font = F(600, 34, 'Barlow'); x.fillText(`Bilan ATM de ${s.n} parties classées`, 72, 110);
  x.fillStyle = '#fff'; x.font = F(700, 140);
  let name = d.name; while (x.measureText(name).width > W - 144 && name.length > 3) name = name.slice(0, -1);
  x.fillText(name, 66, 250);
  // titre surligne
  x.font = F(700, 74); const tw = x.measureText(w.title).width;
  const tg = x.createLinearGradient(60, 0, tw + 96, 0); tg.addColorStop(0, '#9b6cff'); tg.addColorStop(1, '#3fd3ff');
  x.save(); x.shadowColor = 'rgba(155,108,255,.8)'; x.shadowBlur = 30; x.fillStyle = tg; x.beginPath(); x.roundRect(60, 300, tw + 36, 92, 18); x.fill(); x.restore();
  x.fillStyle = '#fff'; x.fillText(w.title, 78, 372);
  x.fillStyle = '#c4c8e8'; x.font = F(500, 36, 'Barlow'); x.fillText(`${solo ? rankTxt(solo) : 'Non classé'} · ${w.role}`, 72, 452);
  // trois chiffres
  const big = [[`${nf(s.wr)} %`, 'de victoires'], [sg(s.gd15), 'or à 15 min'], [`${nf(w.hours, 1)} h`, 'de jeu']];
  big.forEach(([v, l], i) => {
    const bx = 72 + i * 320;
    x.fillStyle = i === 1 ? (s.gd15 >= 0 ? '#3fb8ff' : '#ff4f7e') : '#fff'; x.font = F(700, 104); x.fillText(v, bx, 610);
    x.fillStyle = '#8b91b8'; x.font = F(500, 32, 'Barlow'); x.fillText(l, bx + 4, 654);
  });
  const lg = x.createLinearGradient(72, 0, W - 72, 0); lg.addColorStop(0, '#9b6cff'); lg.addColorStop(1, 'rgba(63,211,255,.2)'); x.fillStyle = lg; x.fillRect(72, 704, W - 144, 2);
  const lines = [];
  if (w.main) lines.push(['Main', `${w.main.name}, ${w.main.g} parties, ${Math.round((w.main.w / w.main.g) * 100)} % de victoires`, w.main.champ]);
  if (w.lead && w.lead.gd15 > 0) lines.push(['Plus grosse lane', `${sg(w.lead.gd15)} or à 15 min avec ${w.lead.name}${w.lead.opp ? ' contre ' + w.lead.opp : ''}`, w.lead.champ]);
  if (w.kills) lines.push(['Record', `${w.kills.k} / ${w.kills.d} / ${w.kills.a} avec ${w.kills.name}`, w.kills.champ]);
  if (w.nemesis) lines.push(['Ennemi juré', `${w.nemesis.name} : ${w.nemesis.g - w.nemesis.w} défaite${w.nemesis.g - w.nemesis.w > 1 ? 's' : ''} sur ${w.nemesis.g}`, w.nemesis.champ]);
  const icons = await Promise.all(lines.map((l) => loadImg(img('champion', l[2]))));
  lines.slice(0, 4).forEach(([lab, txt], i) => {
    const y = 772 + i * 116;
    if (icons[i]) { x.save(); x.beginPath(); x.roundRect(72, y - 18, 92, 92, 20); x.clip(); x.drawImage(icons[i], 72, y - 18, 92, 92); x.restore(); }
    x.fillStyle = '#8b91b8'; x.font = F(600, 30, 'Barlow'); x.fillText(lab, 190, y + 14);
    x.fillStyle = '#fff'; x.font = F(700, 48); let t2 = txt; while (x.measureText(t2).width > W - 262 && t2.length > 4) t2 = t2.slice(0, -2) + '…'; x.fillText(t2, 190, y + 64);
  });
  x.save(); x.shadowColor = 'rgba(155,108,255,.9)'; x.shadowBlur = 24; x.fillStyle = '#fff'; x.font = F(700, 60); x.fillText('ATM', 72, H - 64); x.restore();
  x.fillStyle = '#8b91b8'; x.font = F(500, 28, 'Barlow'); const foot = `${d.name}#${d.tag} · ${REG[d.region] || ''}`; x.fillText(foot, W - 72 - x.measureText(foot).width, H - 72);
}
function tabWrapped(t, d, reg, id, solo) {
  t.innerHTML = `<div class="wrapped"><div><canvas id="wcv" width="1080" height="1350" aria-label="Carte bilan de ${esc(d.name)}"></canvas></div>
    <div><h2 class="verdict" style="font-size:52px">Ton bilan en une image</h2>
    <p class="verdict-sub">Calculé sur tes ${nf(d.report.stats.n)} dernières parties classées. Télécharge-la ou copie-la pour la coller sur Discord.</p>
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
  if (!a || !b) { view.innerHTML = `<h2 class="verdict">Duel</h2><p class="verdict-sub">Deux joueurs, neuf statistiques, un gagnant. Idéal pour régler un débat entre potes.</p>${form}`; bind(); return; }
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
  const verdict = sa === sb ? `Égalité parfaite, ${sa} partout` : `${sa > sb ? A.name : B.name} gagne ${Math.max(sa, sb)} duels sur ${sa + sb}`;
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
  const form = `<form class="live-form" id="liveForm" autocomplete="off"><input name="id" placeholder="Pseudo#TAG d'un joueur en partie" value="${esc(id || '')}" aria-label="Riot ID"><button class="btn" type="submit">Voir la partie</button><a class="btn ghost" href="#/live/local">Ma partie (ce PC)</a></form>`;
  const bind = () => { const lf = $('#liveForm'); attachSuggest(lf.id, (p) => go(`#/live/${region}/${idPath(p.name + '#' + p.tag)}`)); lf.addEventListener('submit', (e) => { e.preventDefault(); const v = readId(e.target); if (v) go(`#/live/${region}/${idPath(v)}`); }); };
  if (!id && !local) { view.innerHTML = `<h2 class="verdict">Partie en direct</h2><p class="verdict-sub">Les dix joueurs d'une partie en cours : rang, maîtrise du champion joué, et qui découvre son champion.</p>${form}`; bind(); return; }
  loading('Recherche de la partie', local ? 'Lecture de la partie en cours sur ce PC.' : `${id} est-il en jeu ?`);
  let g;
  try { g = await api(local ? `/api/live?region=${reg}&local=1` : `/api/live?region=${reg}&id=${encodeURIComponent(id)}`); } catch (e) { problem('Partie introuvable', e.message, false); view.insertAdjacentHTML('afterbegin', form); bind(); return; }
  if (!g.live) {
    view.innerHTML = local
      ? `${form}<div class="problem"><h2>Aucune partie en cours sur ce PC</h2><p>League doit être en partie (pas dans le salon ni la sélection des champions). Réessaie une fois l'écran de chargement passé.</p></div>`
      : `${form}<div class="problem"><h2>Riot ne trouve pas de partie pour ${esc(g.name)}</h2><p>Soit la partie n'a pas encore commencé, soit c'est un mode que Riot ne montre pas (Arena, Swiftplay, entraînement, partie personnalisée), soit le joueur est sur un autre serveur que ${REG[reg] || reg}.</p><p>Si c'est ta partie, sur ce PC : <a class="btn" href="#/live/local">Ma partie (ce PC)</a> <a class="btn ghost" href="#/p/${reg}/${idPath(id)}">Voir son profil</a></p></div>`;
    bind(); return;
  }
  const team = (tid, label) => {
    const ps = g.players.filter((p) => p.team === tid);
    const vals = ps.map((p) => p.ranks.find((r) => r.queue === 'Solo/Duo')).filter(Boolean).map((r) => (TIER_N[r.tier] ?? 0) + (apex(r.tier) ? 0 : DIV_N[r.div] ?? 0));
    const avgN = vals.length ? Math.round(vals.reduce((a, b) => a + b, 0) / vals.length) : null;
    const tierOf = (n) => { const e = Object.entries(TIER_N).filter(([, v]) => v <= n).pop(); return e ? `${TIER[e[0]]}${apex(e[0]) ? '' : ' ' + ['IV', 'III', 'II', 'I'][n - e[1]]}` : '?'; };
    return `<div class="team t${tid}"><h2>${label}</h2><div class="avg">Rang moyen : ${avgN == null ? 'inconnu' : tierOf(avgN)}</div>${ps.map((p) => {
      const r = p.ranks.find((x) => x.queue === 'Solo/Duo');
      const pts = p.mastery && p.mastery.points;
      const flag = pts == null ? '' : pts < 10000 ? '<span class="flag new" title="Moins de 10 000 points de maîtrise">découvre</span>' : pts > 300000 ? '<span class="flag otp" title="Plus de 300 000 points de maîtrise">spécialiste</span>' : '';
      return `<div class="lp${p.me ? ' me' : ''}">${champImg(p.champ)}<div class="sp">${p.spells.map((s) => `<img src="${img('spell', s)}" alt="">`).join('')}</div>
        <div><a href="#/p/${reg}/${idPath(p.name + '#' + p.tag)}">${esc(p.name)}</a>${flag}<br><small class="muted">${esc(p.champ_name || '?')} · maîtrise ${pts == null ? '?' : nf(pts)} pts</small></div>
        <div class="r">${r ? `${TIER[r.tier] || r.tier}${apex(r.tier) ? '' : ' ' + r.div}<small>${nf(r.lp)} LP · ${Math.round((r.w / Math.max(1, r.w + r.l)) * 100)} %</small>` : 'Non classé<small>&nbsp;</small>'}</div></div>`;
    }).join('')}</div>`;
  };
  view.innerHTML = `${form}<h2 class="verdict" style="font-size:52px">${esc(g.mode)}</h2><p class="verdict-sub">Partie de ${esc(g.name)}, commencée il y a environ ${Math.max(1, Math.round((g.length || 0) / 60))} min${g.local ? ' (lue depuis le client League de ce PC)' : ''}.</p>
    <div class="teams">${team(100, 'Équipe bleue')}${team(200, 'Équipe rouge')}</div>`;
  bind();
}

// ---------------------------------------------------------------- navigation
function route() {
  document.body.classList.remove('home');
  document.querySelectorAll('.sugg').forEach((b) => { b.hidden = true; });
  const parts = location.hash.replace(/^#\/?/, '').split('/').map((x) => { try { return decodeURIComponent(x); } catch (e) { return x; } });
  if (smooth.raf) { cancelAnimationFrame(smooth.raf); smooth.raf = 0; view.style.filter = ''; }
  window.scrollTo(0, 0);
  smooth.pos = smooth.target = 0;
  const [page, reg, n1, t1, n2, t2] = parts;
  if (reg && REG[reg]) setRegion(reg);
  if (page === 'tierlist' || page === 'champion') document.title = 'ATM · Tierlist & Builds';
  $('#topSearch').region.value = region;
  if (typeof sideActive === 'function') sideActive();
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
  if (page === 'duel') return duel(region, n1 && t1 ? `${n1}#${t1}` : '', n2 && t2 ? `${n2}#${t2}` : '');
  if (page === 'live') return reg === 'local' ? live(region, '', true) : live(region, n1 && t1 ? `${n1}#${t1}` : '');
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
    const v = Math.min(1, Math.abs(diff) / 700);
    view.style.filter = v > 0.12 ? `blur(${(v * 1.3).toFixed(2)}px)` : '';
    smooth.raf = smooth.pos === smooth.target ? 0 : requestAnimationFrame(step);
    if (!smooth.raf) view.style.filter = '';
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

(async function init() {
  try { status = await api('/api/status'); } catch (e) { /* serveur injoignable : la recherche affichera l'erreur */ }
  const ts = $('#topSearch');
  ts.region.innerHTML = regionOptions();
  attachSuggest(ts.id, (p, reg) => { setRegion(reg); ts.id.value = ''; go(`#/p/${reg}/${idPath(p.name + '#' + p.tag)}`); });
  ts.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(ts); if (id) { setRegion(ts.region.value); ts.id.value = ''; go(`#/p/${region}/${idPath(id)}`); } });
  const b = $('#banner');
  if (status.demo) { b.hidden = false; b.textContent = 'Mode démo : les joueurs et les parties sont fictifs. Lance site.bat (sans démo) pour analyser de vrais joueurs.'; }
  else if (!status.key) { b.hidden = false; b.textContent = 'Aucune clé Riot : copie ta clé du jour sur developer.riotgames.com puis lance cle-riot.bat.'; }
  window.addEventListener('hashchange', route);
  route();
})();
