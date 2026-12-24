// ATM : interface du site (sans framework). Pages : accueil, profil (bilan, matchups, parties, champions, Wrapped), duel, en direct.
const $ = (s, el = document) => el.querySelector(s);
// ---- langue : anglais a la racine, francais sous /fr (le serveur rend la page et les liens dans la langue) ----
const EN = !/^\/fr(\/|$)/.test(location.pathname);
const TX = (fr, en) => (EN ? en : fr);
const LOC = EN ? 'en-US' : 'fr-FR';
// chemin sans le prefixe de langue : /fr/tierlist -> /tierlist
// pages fixes : adresse anglaise -> route interne (francaise), comme SLUGS dans i18n.rs
const SLUG_EN = { '/about': '/a-propos', '/terms': '/conditions', '/privacy': '/confidentialite', '/legal': '/mentions-legales' };
const SLUG_FR = Object.fromEntries(Object.entries(SLUG_EN).map(([e, f]) => [f, e]));
const LP = () => { const p = location.pathname.replace(/^\/fr(?=\/|$)/, '') || '/'; return SLUG_EN[p] || p; };
// adresse d'une page dans la langue courante
const LH = (h) => (EN ? SLUG_FR[h] || h : h.startsWith('/') && !/^\/fr(\/|$)/.test(h) && !/^\/(api|rec)\//.test(h) ? (h === '/' ? '/fr' : '/fr' + h) : h);
{
  // appels de l'interface : reponses dans la langue de la page (noms des champions, objets, textes du serveur)
  const f0 = window.fetch.bind(window);
  window.fetch = (u, o = {}) => (typeof u === 'string' && u.startsWith('/api/') ? f0(u, { ...o, headers: { ...(o.headers || {}), 'x-lang': EN ? 'en' : 'fr' } }) : f0(u, o));
}
if (!EN) {
  // liens dessines par le script : meme adresse sous /fr (ouvrir dans un onglet garde la langue)
  const fix = (root) => root.querySelectorAll && root.querySelectorAll('a[href^="/"]:not([hreflang])').forEach((a) => { const h = a.getAttribute('href'); const n = LH(h); if (n !== h && !/\.[a-z0-9]+$/i.test(h)) a.setAttribute('href', n); });
  // noeuds ajoutes, et liens dont le script change l'adresse apres coup (href)
  new MutationObserver((ms) => ms.forEach((m) => {
    if (m.type === 'attributes') { if (m.target.matches('a[href^="/"]:not([hreflang])')) fix(m.target.parentNode); return; }
    m.addedNodes.forEach((n) => { if (n.nodeType === 1) { if (n.matches('a[href^="/"]:not([hreflang])')) fix(n.parentNode); else fix(n); } });
  })).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['href'] });
}
// selecteur de langue de l'en-tete : la page courante dans chaque langue
function langSwitch() {
  const p = LP();
  document.querySelectorAll('.a-lang a[hreflang]').forEach((a) => { a.href = (a.hreflang === 'fr' ? (p === '/' ? '/fr' : '/fr' + p) : SLUG_FR[p] || p) + location.search; });
}
const view = $('#view');
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const nf = (n, d = 0) => (n == null ? '–' : Number(n).toLocaleString(LOC, { minimumFractionDigits: d, maximumFractionDigits: d }).replace(/\s/g, '\u202f')); // milliers : espace fine insecable, comme seo/mod.rs int()
// « de Ahri » -> « d'Ahri » (meme regle que seo/matchup.rs elide : voyelle, pas Y)
// anglais : possessif (« Ahri's », « Varus' ») ; la phrase appelante place le mot avant le nom (TX)
const de = (n) => (EN ? (/s$/i.test(String(n)) ? `${n}'` : `${n}'s`) : /^[AEIOUÉÈ]/.test(String(n)) ? `d'${n}` : `de ${n}`);
// pourcentage : « 51,1 % » en francais, « 51.1% » en anglais
const PC = TX(' %', '%');
const sg = (n, d = 0) => (n == null ? '–' : (n > 0 ? '+' : n < 0 ? '−' : '') + nf(Math.abs(n), d));
const tone = (n) => (n == null ? '' : n > 0 ? 'win-t' : n < 0 ? 'loss-t' : '');
const img = (kind, id) => (id ? `/api/img/${kind}/${encodeURIComponent(id)}.png` : '');
const champImg = (id, cls = '') => `<img class="${cls}" src="${img('champion', id)}" alt="" loading="lazy">`;
document.addEventListener('error', (e) => { if (e.target.tagName === 'IMG') e.target.classList.add('broken'); }, true);

const TIER = EN
  ? { IRON: 'Iron', BRONZE: 'Bronze', SILVER: 'Silver', GOLD: 'Gold', PLATINUM: 'Platinum', EMERALD: 'Emerald', DIAMOND: 'Diamond', MASTER: 'Master', GRANDMASTER: 'Grandmaster', CHALLENGER: 'Challenger' }
  : { IRON: 'Fer', BRONZE: 'Bronze', SILVER: 'Argent', GOLD: 'Or', PLATINUM: 'Platine', EMERALD: 'Émeraude', DIAMOND: 'Diamant', MASTER: 'Maître', GRANDMASTER: 'Grand maître', CHALLENGER: 'Challenger' };
const TIER_N = { IRON: 0, BRONZE: 4, SILVER: 8, GOLD: 12, PLATINUM: 16, EMERALD: 20, DIAMOND: 24, MASTER: 28, GRANDMASTER: 29, CHALLENGER: 30 };
const DIV_N = { IV: 0, III: 1, II: 2, I: 3 };
const ARCH = EN
  ? { Tank: 'Tanks', Fighter: 'Fighters', Assassin: 'Assassins', Mage: 'Mages', Marksman: 'Marksmen', Support: 'Supports' }
  : { Tank: 'Tanks', Fighter: 'Combattants', Assassin: 'Assassins', Mage: 'Mages', Marksman: 'Tireurs', Support: 'Supports' };
const REG = { euw1: 'EUW', eun1: 'EUNE', na1: 'NA', kr: 'KR', br1: 'BR', la1: 'LAN', la2: 'LAS', oc1: 'OCE', tr1: 'TR', ru: 'RU', jp1: 'JP', me1: 'ME', sg2: 'SG', tw2: 'TW', vn2: 'VN' };
const apex = (t) => /MASTER|CHALLENGER/.test(t || '');
const rankTxt = (r) => (r && r.tier ? `${TIER[r.tier] || r.tier}${apex(r.tier) ? '' : ' ' + r.div} · ${nf(r.lp)} LP` : TX('Non classé', 'Unranked'));
const rankImg = (t) => (t ? `<img src="/ranks/${t}.png" alt="">` : '');
const ago = (ts) => {
  const m = Math.max(1, Math.round((Date.now() - ts) / 60000));
  if (m < 60) return TX(`il y a ${m} min`, `${m} min ago`);
  const h = Math.round(m / 60);
  if (h < 48) return TX(`il y a ${h} h`, `${h}h ago`);
  return TX(`il y a ${Math.round(h / 24)} j`, `${Math.round(h / 24)}d ago`);
};

let status = { demo: false, key: true, regions: Object.keys(REG) };
let region = localStorage.getItem('atm-region') || 'euw1';
try { region = localStorage.getItem('atm-region') || 'euw1'; } catch (e) { /* stockage indisponible */ }
// anglais : mots francais traduits (appels partages avec client.js), pluriel des 2 (1 game, 2 games, 0 games)
const PLUR_EN = { partie: 'game', joueur: 'player', vue: 'view', champion: 'champion' };
const plur = (n, w) => (EN ? `${nf(n || 0)} ${PLUR_EN[w] || w}${(n || 0) !== 1 ? 's' : ''}` : `${nf(n || 0)} ${w}${(n || 0) > 1 ? 's' : ''}`);
const setRegion = (r) => { region = r; try { localStorage.setItem('atm-region', r); } catch (e) { /* ignore */ } };
const regionOptions = () => Object.keys(REG).map((r) => `<option value="${r}"${r === region ? ' selected' : ''}>${REG[r]}</option>`).join('');

// ---- chemins : #/p/euw1/Nom/TAG ----
const idPath = (id) => { const [n, t] = id.split('#'); return `${encodeURIComponent(n.trim())}/${encodeURIComponent((t || '').trim())}`; };
const go = (h) => { h = LH(h.replace(/^#/, '') || '/'); if (location.pathname !== h) history.pushState(null, '', h); route(); };
// anciennes adresses en #/... (favoris, fenetre de l'appli) : on passe a la vraie adresse
if (location.hash.startsWith('#/')) history.replaceState(null, '', location.hash.slice(1));
// liens internes (vraies adresses) : navigation sans recharger la page
document.addEventListener('click', (e) => {
  if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
  const a = e.target.closest && e.target.closest('a[href^="/"]');
  // changer de langue recharge la page (le serveur rend l'autre langue)
  if (a && a.hasAttribute('hreflang')) return;
  if (!a || a.target || a.hasAttribute('download') || a.origin !== location.origin || /^\/(api|rec)\//.test(a.pathname) || /\.[a-z0-9]+$/i.test(a.pathname)) return;
  if (a.search) return; // lien avec parametres (filtre de rang ?rank=) : page complete du serveur
  e.preventDefault(); go(a.pathname);
});
function readId(form) {
  const v = form.id.value.trim();
  if (!/^.{1,32}#.{1,8}$/.test(v)) { form.id.setCustomValidity(TX('Écris le Riot ID complet : Pseudo#TAG', 'Enter the full Riot ID: Name#TAG')); form.id.reportValidity(); return null; }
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
      ? `<button type="button" class="sg${i === active ? ' on' : ''}" data-i="${i}" role="option"><span class="av">${champImg(p.id)}</span><span class="nm"><b>${esc(p.name)}</b><small>${TX('champion · build et tierlist', 'champion · build and tier list')}</small></span><span class="rk"></span></button>`
      : p.kind === 'pro'
        ? `<button type="button" class="sg${i === active ? ' on' : ''}" data-i="${i}" role="option"><span class="av pro">PRO</span><span class="nm"><b>${esc(p.name)}</b><small>${esc(p.team)}</small></span><span class="rk">${esc(p.role || '')}</span></button>`
        : `<button type="button" class="sg${i === active ? ' on' : ''}" data-i="${i}" role="option">
      <span class="av">${avatar(p.icon, p.name)}</span><span class="nm"><b>${esc(p.name)}</b><small>#${esc(p.tag)}</small></span>
      <span class="rk">${esc(rankShort(p.tier, p.div))}${p.level ? `<small>${TX('niv.', 'lvl')} ${nf(p.level)}</small>` : ''}</span></button>`).join('');
    box.hidden = false;
  };
  const showRecent = () => {
    const reg = regionNow();
    items = recents().filter((p) => !p.region || p.region === reg); title = items.length ? TX('Consultés récemment', 'Recently viewed') : ''; active = -1; draw();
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
    if (p.kind === 'champ') { input.value = ''; go(`/champion/${encodeURIComponent(p.id)}/ranked`); return; }
    if (p.kind === 'pro') { input.value = ''; go(`/pros/${p.league}`); return; }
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
    const r = await fetch(`/api/splash/${encodeURIComponent(champ)}?random=1`);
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
    j = await r.json().catch(() => ({ error: TX(`Le serveur ATMapp n'est pas à jour (erreur ${r.status}) : ferme sa fenêtre noire et relance site.bat.`, `The ATMapp server is out of date (error ${r.status}): close its black window and run site.bat again.`) }));
  } catch (e) {
    if (!keep && my !== NAV) return STALE();
    throw e;
  }
  if (!keep && my !== NAV) return STALE();
  if (!r.ok || j.error) { const e = new Error(j.error || `${TX('Erreur', 'Error')} ${r.status}`); e.retry = j.retry; e.status = r.status; throw e; }
  if (API_KEEP.test(path)) apiMem.set(path, { at: Date.now(), j });
  return j;
}
let navLoad = null;
// Chargement : le cadre du panneau et son titre sont la, les lignes (hauteur finale) pulsent. Pas de toupie.
const skelPanel = (title, line, rows = 8) => `<section class="a-panel a-skel" aria-busy="true">${title ? `<header class="a-panel-h"><div><h2 class="a-panel-t">${esc(title)}</h2>${line ? `<p class="a-panel-s">${esc(line)}</p>` : ''}</div></header>` : ''}<div class="a-panel-b">${'<div class="a-skel-row"></div>'.repeat(rows)}</div></section>`;
const isLoading = () => view.childElementCount === 1 && view.firstElementChild.matches('.loading, .a-skel');
function loading(title, line) {
  // changement de page : l'ancienne reste affichee ; on garde le message pour le cas ou ca dure
  if (navPending && view.childElementCount) { navLoad = [title, line]; return; }
  view.innerHTML = skelPanel(title, line);
}
// Erreur : meme cadre, une phrase qui dit ce qui a echoue, un bouton pour reessayer
function problem(title, msg, back = true) {
  view.innerHTML = `<section class="a-panel a-msg" role="alert"><header class="a-panel-h"><h2 class="a-panel-t">${esc(title)}</h2></header><div class="a-panel-b"><p>${esc(msg)}</p>${back ? `<p><button class="a-btn" type="button" data-retry>${TX('Réessayer', 'Try again')}</button> <a class="a-btn text" href="/search">${TX('Faire une autre recherche', 'Search again')}</a></p>` : ''}</div></section>`;
  const r = view.querySelector('[data-retry]');
  if (r) r.addEventListener('click', () => route());
}
// Echelle de couleur des winrates : seuils lus dans <html data-wr> (seo/mod.rs WR_SCALE, seule source)
const WR_T = (document.documentElement.dataset.wr || '').split(' ').filter(Boolean).map(Number);
const WR_MIN = Number(document.documentElement.dataset.wrMin || 0);
const wrClass = (wr, g) => {
  if (!WR_T.length || wr == null) return '';
  if (g != null && g < WR_MIN) return 'a-wrn';
  const v = Math.round(wr * 10) / 10;
  return 'a-wr' + WR_T.filter((x) => v >= x).length;
};
// Echelle de couleur des notes /100 (anneaux de score) : seuils lus dans <html data-sc> (seo/mod.rs SCORE_SCALE)
const SC_T = (document.documentElement.dataset.sc || '').split(' ').filter(Boolean).map(Number);
const scClass = (s) => (SC_T.length && s != null ? 'a-sc' + SC_T.filter((x) => s >= x).length : '');
// anneau de note : arc proportionnel a la note, couleur de l'echelle
const scoreRing = (s, cls = '') => `<span class="a-score ${scClass(s)} ${cls}" style="--p:${s}" aria-label="${TX(`Note ${s} sur 100`, `Score ${s} out of 100`)}"><b>${s}</b></span>`;

// ---------------------------------------------------------------- menus deroulants a icones (rang, serveur)
// Le <select> natif reste dans la page (formulaires, sans script, lecteurs d'ecran) ; le script pose devant un
// bouton et une liste : embleme de rang en grille, drapeau en liste. Un choix met la valeur du select et declenche
// son evenement « change », donc tout le code existant continue de marcher.
const RANK_IC = { '': ['EMERALD'], platine: ['PLATINUM', 'GOLD', 'SILVER'], tous: ['IRON', 'GOLD', 'CHALLENGER'] };
const FLAG = {
  euw1: '<rect width="24" height="16" fill="#1f4fbf"/><g fill="#f5c400"><circle cx="12" cy="3.5" r="1"/><circle cx="12" cy="12.5" r="1"/><circle cx="7.5" cy="8" r="1"/><circle cx="16.5" cy="8" r="1"/><circle cx="8.8" cy="4.8" r="1"/><circle cx="15.2" cy="4.8" r="1"/><circle cx="8.8" cy="11.2" r="1"/><circle cx="15.2" cy="11.2" r="1"/></g>',
  kr: '<rect width="24" height="16" fill="#f4f4f4"/><path d="M8.4 8a3.6 3.6 0 0 1 7.2 0z" fill="#cd2e3a"/><path d="M8.4 8a3.6 3.6 0 0 0 7.2 0z" fill="#0047a0"/><g stroke="#111" stroke-width=".8"><path d="M3.5 3.5l2 1.5M3 5l2 1.5M19 10l2 1.5M18.5 11.5l2 1.5M18.5 4.5l2-1.5M19 6l2-1.5M3 11l2 1.5M3.5 12.5l2-1.5"/></g>',
  na1: '<rect width="24" height="16" fill="#f4f4f4"/><g fill="#b22234"><rect width="24" height="1.8"/><rect y="3.6" width="24" height="1.8"/><rect y="7.2" width="24" height="1.8"/><rect y="10.8" width="24" height="1.8"/><rect y="14.2" width="24" height="1.8"/></g><rect width="10" height="8.6" fill="#3c3b6e"/>',
  vn2: '<rect width="24" height="16" fill="#da251d"/><path d="M12 3.6l1.2 3.4h3.6l-2.9 2.1 1.1 3.4-3-2.1-3 2.1 1.1-3.4-2.9-2.1h3.6z" fill="#ffcd00"/>',
  br1: '<rect width="24" height="16" fill="#009c3b"/><path d="M12 2l9 6-9 6-9-6z" fill="#ffdf00"/><circle cx="12" cy="8" r="3.2" fill="#002776"/>',
  la1: '<rect width="24" height="16" fill="#f4f4f4"/><rect width="8" height="16" fill="#006847"/><rect x="16" width="8" height="16" fill="#ce1126"/>',
  la2: '<rect width="24" height="16" fill="#74acdf"/><rect y="5.3" width="24" height="5.4" fill="#f4f4f4"/><circle cx="12" cy="8" r="1.6" fill="#f6b40e"/>',
  oc1: '<rect width="24" height="16" fill="#012169"/><path d="M0 0l10 7M10 0L0 7" stroke="#f4f4f4" stroke-width="1.6"/><g fill="#f4f4f4"><circle cx="18" cy="4" r=".9"/><circle cx="20" cy="9" r=".9"/><circle cx="16" cy="12" r=".9"/><circle cx="5" cy="12" r="1.4"/></g>',
  tr1: '<rect width="24" height="16" fill="#e30a17"/><circle cx="9.5" cy="8" r="4" fill="#f4f4f4"/><circle cx="10.6" cy="8" r="3.2" fill="#e30a17"/><circle cx="14.6" cy="8" r="1.3" fill="#f4f4f4"/>',
  ru: '<rect width="24" height="16" fill="#f4f4f4"/><rect y="5.3" width="24" height="5.4" fill="#0039a6"/><rect y="10.7" width="24" height="5.3" fill="#d52b1e"/>',
  jp1: '<rect width="24" height="16" fill="#f4f4f4"/><circle cx="12" cy="8" r="4" fill="#bc002d"/>',
  me1: '<rect width="24" height="16" fill="#006c35"/><rect x="5" y="9.5" width="14" height="1.4" fill="#f4f4f4"/>',
  sg2: '<rect width="24" height="16" fill="#f4f4f4"/><rect width="24" height="8" fill="#ef3340"/><circle cx="5.5" cy="4" r="2.4" fill="#f4f4f4"/><circle cx="6.5" cy="4" r="2.2" fill="#ef3340"/>',
  tw2: '<rect width="24" height="16" fill="#fe0000"/><rect width="12" height="8" fill="#000095"/><circle cx="6" cy="4" r="2" fill="#f4f4f4"/>',
  eun1: '<rect width="24" height="16" fill="#1f4fbf"/><g fill="#f5c400"><circle cx="12" cy="3.5" r="1"/><circle cx="12" cy="12.5" r="1"/><circle cx="7.5" cy="8" r="1"/><circle cx="16.5" cy="8" r="1"/></g>',
};
const flagSvg = (r) => (FLAG[r] ? `<svg class="a-flag" viewBox="0 0 24 16" width="20" height="14" aria-hidden="true">${FLAG[r]}</svg>` : '<svg class="a-flag" viewBox="0 0 24 24" width="16" height="16" aria-hidden="true"><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18" fill="none" stroke="currentColor" stroke-width="1.6"/></svg>');
const rankIc = (v) => (RANK_IC[v] || []).map((t) => `<img src="/ranks/${t}.png" alt="" width="22" height="22">`).join('');
function ddEnhance(sel) {
  if (sel.__dd) return;
  sel.__dd = true;
  const kind = sel.dataset.dd || (sel.name === 'region' || sel.id === 'lreg' ? 'region' : 'rank');
  const ic = (v) => (kind === 'region' ? flagSvg(v) : rankIc(v));
  const wrap = document.createElement('span');
  wrap.className = `a-dd2 a-dd2-${kind}`;
  sel.after(wrap);
  wrap.append(sel);
  sel.classList.add('a-dd2-native');
  sel.tabIndex = -1;
  sel.setAttribute('aria-hidden', 'true');
  const btn = document.createElement('button');
  btn.type = 'button'; btn.className = 'a-dd2-b'; btn.setAttribute('aria-haspopup', 'listbox'); btn.setAttribute('aria-expanded', 'false');
  btn.setAttribute('aria-label', (sel.getAttribute('aria-label') || '') + TX(' : ', ': ') + (sel.selectedOptions[0] ? sel.selectedOptions[0].textContent : ''));
  const list = document.createElement('div');
  list.className = 'a-dd2-l'; list.setAttribute('role', 'listbox'); list.hidden = true;
  wrap.append(btn, list);
  const paint = () => {
    const o = sel.selectedOptions[0];
    btn.innerHTML = `${o ? ic(o.value) : ''}<span>${o ? esc(o.textContent) : ''}</span><i aria-hidden="true">▾</i>`;
    list.innerHTML = [...sel.options].map((x) => `<button type="button" role="option" data-v="${esc(x.value)}" aria-selected="${x.selected}">${ic(x.value)}<span>${esc(x.textContent)}</span></button>`).join('');
  };
  const open = (on) => { list.hidden = !on; btn.setAttribute('aria-expanded', String(on)); if (on) (list.querySelector('[aria-selected="true"]') || list.firstElementChild).focus(); };
  paint();
  sel.__paint = () => { if (sel.__v !== sel.value || sel.__n !== sel.options.length) { sel.__v = sel.value; sel.__n = sel.options.length; paint(); } };
  btn.addEventListener('click', () => open(list.hidden));
  list.addEventListener('click', (e) => {
    const b = e.target.closest('[data-v]'); if (!b) return;
    sel.value = b.dataset.v; sel.dispatchEvent(new Event('change', { bubbles: true })); paint(); open(false); btn.focus();
  });
  list.addEventListener('keydown', (e) => {
    const items = [...list.querySelectorAll('[data-v]')], i = items.indexOf(document.activeElement);
    const step = kind === 'rank' ? 3 : 1;
    if (e.key === 'Escape') { e.preventDefault(); open(false); btn.focus(); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); (items[i + step] || items[i]).focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); (items[i - step] || items[i]).focus(); }
    else if (e.key === 'ArrowRight' && kind === 'rank') { e.preventDefault(); (items[i + 1] || items[i]).focus(); }
    else if (e.key === 'ArrowLeft' && kind === 'rank') { e.preventDefault(); (items[i - 1] || items[i]).focus(); }
  });
  document.addEventListener('click', (e) => { if (!wrap.contains(e.target)) open(false); });
  sel.addEventListener('change', paint);
}
// nouveaux selects (vues rendues par le script) et valeurs posees par le code (serveur de la page) : repeints
const ddScan = (root) => root.querySelectorAll('select[data-dd], select[name="region"], #lreg').forEach((x) => { ddEnhance(x); x.__paint(); });
new MutationObserver(() => ddScan(document)).observe(document.documentElement, { childList: true, subtree: true });

// ---------------------------------------------------------------- accueil
function home() {
  document.body.classList.add('home');
  const ex = status.demo ? `<p class="examples">${TX('Mode démo, essaie : ', 'Demo mode, try: ')}${['Wardless#EUW', 'Faker du 93#EUW', 'Pingu Flash#EUW'].map((x) => `<button type="button" data-ex="${esc(x)}">${esc(x)}</button>`).join('')}</p>` : '';
  view.innerHTML = `<section class="hero">
    <h1 class="logo-h"><img src="/logo-full.png" alt="ATMapp"></h1>
    <form class="big-search" id="homeSearch" autocomplete="off">
      <select name="region" aria-label="${TX('Serveur', 'Server')}">${regionOptions()}</select>
      <input name="id" placeholder="${TX('Rechercher un joueur : Pseudo#TAG', 'Search a player: Name#TAG')}" aria-label="Riot ID" autofocus>
      <button type="submit">${TX('Rechercher', 'Search')}</button>
    </form>${ex}</section>
    <section class="widgets"><div class="widget" id="wRanked"></div><div class="widget" id="wArena"></div></section>`;
  const f = $('#homeSearch');
  attachSuggest(f.id, (p, reg) => { setRegion(reg); go(`/p/${reg}/${idPath(p.name + '#' + p.tag)}`); });
  const rec = recents();
  if (rec.length) f.insertAdjacentHTML('afterend', `<div class="recent"><span>${TX('Consultés récemment', 'Recently viewed')}</span>${rec.map((p) => `<a href="/p/${p.region}/${idPath(p.name + '#' + p.tag)}"><span class="av">${avatar(p.icon, p.name)}</span>${esc(p.name)}<small>#${esc(p.tag)}</small></a>`).join('')}</div>`);
  f.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(f); if (id) { setRegion(f.region.value); go(`/p/${region}/${idPath(id)}`); } });
  view.querySelectorAll('[data-ex]').forEach((b) => b.addEventListener('click', () => go(`/p/${region}/${idPath(b.dataset.ex)}`)));
  tierData('ranked').then((d) => { if (d.champs[0]) banner($('.hero'), d.champs[0].champ); }).catch(() => {});
  widget($('#wRanked'), 'ranked');
  // Arena hors du jeu : la tierlist ARAM a la place
  widget($('#wArena'), status.modes && status.modes.arena && !status.modes.arena.current ? 'aram' : 'arena');
}
async function widget(el, mode) {
  let d;
  try { d = await tierData(mode); } catch (e) { el.innerHTML = `<p class="muted">${esc(e.message)}</p>`; return; }
  // liste vide : pas de bloc (jamais « pas de donnees »)
  if (!d.champs.length) { el.hidden = true; return; }
  const arena = mode === 'arena';
  el.innerHTML = `<a class="w-title" href="/tierlist/${mode}">${esc(patchLbl(d.patch))} ${arena ? TX('Tier list Arena', 'Arena tier list') : 'Tier list & builds'} <span aria-hidden="true">›</span></a>
    <table class="tl small"><thead><tr><th>Champion</th><th>Tier</th><th>${arena ? TX('Place moy.', 'Avg. place') : TX('Winrate', 'Win rate')}</th><th>${TX('Pickrate', 'Pick rate')}</th></tr></thead><tbody>
    ${d.champs.slice(0, 5).map((c) => `<tr data-href="${champLink(c, mode)}"><td class="ch"><a href="${champLink(c, mode)}">${champImg(c.champ)}<b>${esc(c.name)}</b>${roleIcon(c.role)}</a></td><td>${tierBadge(c.tier)}</td>
      <td>${arena ? `<b class="num">${nf(c.pl, 2)}</b><small>${nf(c.top1, 1)}${PC} top 1</small>` : `<b class="num">${nf(c.wr, 1)}${PC}</b><small>${dwr(c.dwr)}</small>`}</td><td><b class="num">${nf(c.pr, 1)}${PC}</b></td></tr>`).join('')}
    </tbody></table>`;
  rowLinks(el);
}

// accueil rendu par le serveur : la grande recherche marche comme celle de l'en-tete (suggestions, consultes
// recemment au focus), les onglets de poste de la tier list basculent sur place (liens ?role= sans script)
function homeWire(root) {
  const f = root.querySelector('#homeSearch');
  if (!f || f.__w) return;
  f.__w = true;
  f.region.innerHTML = regionOptions();
  f.id.dataset.global = '1';
  attachSuggest(f.id, (p, reg) => { setRegion(reg); go(`/p/${reg}/${idPath(p.name + '#' + p.tag)}`); });
  f.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(f); if (id) { setRegion(f.region.value); go(`/p/${region}/${idPath(id)}`); } });
  // pas de pastilles « Consultés récemment » sous la recherche (Edwin) : les recents sont dans les suggestions au focus
  // top 5 par serveur : bascule sur place (liens /ladder/... sans script)
  const rs = root.querySelector('[data-home-regs]');
  if (rs) rs.addEventListener('click', (e) => {
    const a = e.target.closest('a[data-reg]');
    if (!a) return;
    e.preventDefault();
    rs.querySelectorAll('a[data-reg]').forEach((x) => { if (x === a) x.setAttribute('aria-current', 'true'); else x.removeAttribute('aria-current'); });
    root.querySelectorAll('#top-euw tbody[data-reg]').forEach((tb) => { tb.hidden = tb.dataset.reg !== a.dataset.reg; });
  });
  const seg = root.querySelector('[data-home-roles]');
  if (seg) seg.addEventListener('click', (e) => {
    const a = e.target.closest('a[data-r]');
    if (!a) return;
    e.preventDefault();
    seg.querySelectorAll('a[data-r]').forEach((x) => { if (x === a) x.setAttribute('aria-current', 'true'); else x.removeAttribute('aria-current'); });
    root.querySelectorAll('#tier tbody[data-r]').forEach((tb) => { tb.hidden = tb.dataset.r !== a.dataset.r; });
    // les lignes du poste choisi arrivent en cascade (seulement apres un clic, jamais au chargement)
    const h3 = root.querySelector('.a-home3'); if (h3) h3.classList.add('js-sw');
  });
}
// sur l'accueil, Ctrl K et « / » vont a la grande recherche (celle de l'en-tete y est masquee)
addEventListener('keydown', (e) => {
  const i = document.querySelector('#homeSearch input[name=id]');
  if (!i) return;
  const a = document.activeElement;
  const typing = a && (/^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName) || a.isContentEditable);
  if (((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') || (e.key === '/' && !typing && !e.ctrlKey && !e.metaKey && !e.altKey)) {
    e.preventDefault(); e.stopImmediatePropagation(); i.focus();
  }
}, true);

// hub des matchups : deux cases (champion, adversaire), filtre par poste et par nom, grille au clavier
// (fleches, Entree choisit, Retour arriere vide la case active, une lettre filtre). Sans script, la grille
// reste un index de liens vers les pages de champion.
const PICK_SLUG = { TOP: 'top', JUNGLE: 'jungle', MIDDLE: 'mid', BOTTOM: 'adc', UTILITY: 'support' };
function pickWire(root) {
  const box = root.querySelector('[data-pick]');
  if (!box || box.__w) return;
  box.__w = true;
  const grid = box.querySelector('.a-pick-g'), q = box.querySelector('.a-pick-q');
  const links = [...grid.querySelectorAll('a[data-k]')], slots = [...box.querySelectorAll('[data-slot]')], roles = [...box.querySelectorAll('[data-role]')];
  const picked = [null, null];
  let active = 0, role = '';
  const vis = () => links.filter((a) => !a.parentElement.hidden);
  const rove = (el) => { links.forEach((a) => { a.tabIndex = -1; }); if (el) el.tabIndex = 0; };
  const show = () => {
    const t = fold(q.value).replace(/[^a-z0-9]/g, '');
    links.forEach((a) => { a.parentElement.hidden = !((!role || a.dataset.r.split(' ').includes(role)) && (!t || a.dataset.n.includes(t))); });
    rove(vis()[0]);
  };
  const draw = () => {
    slots.forEach((b, i) => {
      const p = picked[i];
      b.setAttribute('aria-pressed', i === active ? 'true' : 'false');
      b.querySelector('b').textContent = p ? p.name : TX('Choisir', 'Pick');
      b.querySelector('.a-slot-pt').innerHTML = p ? `<img src="${esc(p.img)}" width="40" height="40" alt="">` : '';
    });
    links.forEach((a) => a.classList.toggle('on', picked.some((p) => p && p.k === a.dataset.k)));
  };
  const pick = (a) => {
    picked[active] = { k: a.dataset.k, name: a.textContent.trim(), img: a.querySelector('img').getAttribute('src') };
    if (picked[0] && picked[1] && picked[0].k !== picked[1].k) {
      const [x, y] = picked.map((p) => p.k.toLowerCase()).sort();
      go(`/matchup/${encodeURIComponent(x)}-vs-${encodeURIComponent(y)}/${PICK_SLUG[role] || 'mid'}`);
      return;
    }
    active = picked[0] ? (picked[1] ? active : 1) : 0;
    draw();
  };
  grid.addEventListener('click', (e) => { const a = e.target.closest('a[data-k]'); if (!a) return; e.preventDefault(); pick(a); });
  grid.addEventListener('keydown', (e) => {
    const v = vis(), i = v.indexOf(document.activeElement);
    if (i < 0) return;
    const top = v[0].parentElement.offsetTop, cols = v.filter((a) => a.parentElement.offsetTop === top).length || 1;
    const n = { ArrowRight: i + 1, ArrowLeft: i - 1, ArrowDown: i + cols, ArrowUp: i - cols, Home: 0, End: v.length - 1 }[e.key];
    if (n != null) { e.preventDefault(); const el = v[Math.max(0, Math.min(v.length - 1, n))]; rove(el); el.focus(); return; }
    if (e.key === 'Backspace') { e.preventDefault(); picked[active] = null; draw(); return; }
    if (e.key.length === 1 && /\S/.test(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey) { e.preventDefault(); q.value += e.key; show(); q.focus(); }
  });
  q.addEventListener('input', show);
  q.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); const a = vis()[0]; if (a) pick(a); } else if (e.key === 'ArrowDown') { e.preventDefault(); const a = vis()[0]; if (a) { rove(a); a.focus(); } } });
  roles.forEach((b) => b.addEventListener('click', () => { role = b.dataset.role; roles.forEach((x) => x.setAttribute('aria-pressed', x === b ? 'true' : 'false')); show(); }));
  slots.forEach((b, i) => b.addEventListener('click', () => { active = i; draw(); const a = grid.querySelector('a[tabindex="0"]') || vis()[0]; if (a) a.focus(); }));
  const sw = box.querySelector('[data-swap]');
  if (sw) sw.addEventListener('click', () => { picked.reverse(); draw(); });
  rove(links[0]);
}

// ---------------------------------------------------------------- tierlist & builds
const SPELL_FR = EN
  ? { SummonerFlash: 'Flash', SummonerDot: 'Ignite', SummonerTeleport: 'Teleport', SummonerExhaust: 'Exhaust', SummonerHeal: 'Heal', SummonerSmite: 'Smite', SummonerBarrier: 'Barrier', SummonerHaste: 'Ghost', SummonerBoost: 'Cleanse', SummonerSnowball: 'Mark' }
  : { SummonerFlash: 'Saut éclair', SummonerDot: 'Embrasement', SummonerTeleport: 'Téléportation', SummonerExhaust: 'Fatigue', SummonerHeal: 'Soins', SummonerSmite: 'Châtiment', SummonerBarrier: 'Barrière', SummonerHaste: 'Fantôme', SummonerBoost: 'Purge', SummonerSnowball: 'Boule de neige' };
const MODES = { ranked: TX('Classé', 'Ranked'), aram: 'ARAM', arena: 'Arena', mayhem: 'Mayhem' };
// onglets des modes : seulement ceux qui ont des donnees (Mayhem / Arena disparaissent quand le mode n'est pas dans le jeu)
const modeTabs = () => Object.entries(MODES).filter(([k]) => k === 'ranked' || !status.modes || status.modes[k]);
const modeOld = (k) => status.modes && status.modes[k] && !status.modes[k].current ? status.modes[k].patch : '';
const ROLE_FR = { TOP: 'Top', JUNGLE: 'Jungle', MIDDLE: 'Mid', BOTTOM: 'Bot', UTILITY: 'Support' };
const ROLE_SVG = {
  TOP: '<path d="M3 3h13l-4 4H7v5l-4 4z"/><path d="M21 7v14H7l4-4h6v-6z" opacity=".45"/>',
  JUNGLE: '<path d="M5 3c4 3 6 7 6 13l-3-2c0-4-1-8-3-11zm14 0c-4 3-6 7-6 13l3-2c0-4 1-8 3-11zM12 9c1 3 1 7 0 12-1-5-1-9 0-12z"/>',
  MIDDLE: '<path d="M17 3h4v4L7 21H3v-4z"/><path d="M3 3h7l-7 7zm18 18h-7l7-7z" opacity=".45"/>',
  BOTTOM: '<path d="M21 21H8l4-4h5v-5l4-4z"/><path d="M3 17V3h14l-4 4H7v6z" opacity=".45"/>',
  UTILITY: '<path d="M12 4l3 3-3 4-3-4zm-9 4h6l2 3-3 3zm18 0h-6l-2 3 3 3zm-9 6l2 2v5h-4v-5z"/>',
};
// filtre de poste du design d'origine : icone seule, poste en texte accessible et en bulle (seo/mod.rs role_btn_inner)
const roleSvg = (r) => (ROLE_SVG[r] ? `<svg class="a-ri" viewBox="0 0 24 24" aria-hidden="true">${ROLE_SVG[r]}</svg>` : '');
const roleBtn = (r, l) => `${roleSvg(r)}<span class="sr-only">${l}</span>`;
const roleIcon = (r) => (ROLE_SVG[r] ? `<svg class="role" viewBox="0 0 24 24" aria-label="${ROLE_FR[r]}"><title>${ROLE_FR[r]}</title>${ROLE_SVG[r]}</svg>` : '');
const tierBadge = (t) => tierBadgeA(t); // un seul ecusson (voir tierBadgeA)
// evolution du winrate depuis le patch precedent ; moins de 0,05 point : stable
const dwr = (v) => (v == null ? '<span class="muted">–</span>' : Math.abs(v) < 0.05 ? '<span class="muted">stable</span>' : `<span class="${v > 0 ? 'win-t' : 'loss-t'}">${v > 0 ? '+' : '−'}${nf(Math.abs(v), 1)}${PC}</span>`);
const champLink = (c, mode) => `/champion/${encodeURIComponent(c.key)}/${mode}${c.role ? '/' + c.role : ''}`;
function rowLinks(el) { el.querySelectorAll('tr[data-href]').forEach((tr) => tr.addEventListener('click', (e) => { if (!e.target.closest('a')) go(tr.dataset.href); })); }
const tierCache = {};
// rang choisi pour la tierlist classee (garde d'une visite a l'autre)
// '' = Emeraude et plus (vue par defaut du site)
// groupes de rangs que les donnees distinguent vraiment (tier.rs key_for : Emeraude et plus, le reste, tous) ;
// l'ancien agregat cumule ne distingue rien : pas de filtre de rang du tout
const TL_RANKS = EN ? [['', 'Emerald+'], ['platine', 'Platinum and below'], ['tous', 'All']] : [['', 'Émeraude+'], ['platine', 'Platine et moins'], ['tous', 'Tout']];
const RK_ICON = { '': ['EMERALD'], platine: ['PLATINUM'], tous: ['IRON', 'GOLD', 'CHALLENGER'] };
// filtre de rang : une pastille par tranche, avec l'embleme du rang (plus de liste deroulante)
const rkChips = (id, sc, cur) => `<div class="a-rankf" id="${id}" role="group" aria-label="${TX('Rang', 'Rank')}">${rankOpts(sc).map(([k, l]) => `<button type="button" class="a-rkc" data-v="${k}"${k === cur ? ' aria-pressed="true"' : ' aria-pressed="false"'} title="${l}">${RK_ICON[k].map((r) => `<img src="/ranks/mini/${r}.svg" alt="" width="20" height="18">`).join('')}<span>${l}</span></button>`).join('')}</div>`;
const rkWire = (el, cb) => { if (el) el.addEventListener('click', (e) => { const b = e.target.closest('button.a-rkc'); if (!b || b.getAttribute('aria-pressed') === 'true' || el.querySelectorAll('.a-rkc').length < 2) return; tlRank = b.dataset.v; try { localStorage.setItem('atm-tlrank', tlRank); } catch (x) { /* ignore */ } cb(); }); };
const rankOpts = (sc) => (sc && sc.legacy ? [] : TL_RANKS);
let tlRank = (() => { try { return localStorage.getItem('atm-tlrank') || ''; } catch (e) { return ''; } })();
// patch choisi ('' = patch par defaut : l'actuel des qu'il a assez de parties, sinon le precedent)
let tlPatch = (() => { try { return localStorage.getItem('atm-patch') || ''; } catch (e) { return ''; } })();
const BAND_FR = EN ? { emerald_plus: 'Emerald and above', other: 'below Emerald', all: 'all ranks' } : { emerald_plus: 'Émeraude et plus', other: 'sous Émeraude', all: 'tous rangs' };
// ce que couvrent les chiffres classes : « Patch 16.24, Émeraude et plus »
// numero officiel d'un patch de l'API pour l'affichage (meme regle que tier.rs patch_label) : "16.24" -> "26.24"
const patchLbl = (p) => { const m = /^(1[4-9])\.(\d+)/.exec(p || ''); return m ? `${+m[1] + 10}.${m[2]}` : String(p || ''); };
const scopeTxt = (sc) => (!sc ? '' : sc.legacy ? TX(`Patchs ${esc(patchLbl(sc.from))} à ${esc(patchLbl(sc.patch))} cumulés, tous rangs`, `Patches ${esc(patchLbl(sc.from))} to ${esc(patchLbl(sc.patch))} combined, all ranks`) : `Patch ${esc(patchLbl(sc.patch))}, ${BAND_FR[sc.band] || TX('tous rangs', 'all ranks')}`);
// libelle du rang de la tierlist ; l'ancien cumul couvre tous les rangs
const rankLabel = (sc) => (sc && sc.legacy && (tlRank === '' || tlRank === 'tous') ? TX('Tous les rangs', 'All ranks') : (TL_RANKS.find((r) => r[0] === tlRank) || TL_RANKS[0])[1]);
// options du choix de patch (vue du script et page du serveur)
const patchOpts = (sc) => sc.patches.map((p) => [p.patch, TX(`Patch ${patchLbl(p.patch)} (${nf(p.g)} parties)`, `Patch ${patchLbl(p.patch)} (${nf(p.g)} games)`)]).concat(sc.legacyPatches ? [['cumul', TX(`Patchs ${sc.legacyPatches.split('-').map(patchLbl).join(' à ')} cumulés`, `Patches ${sc.legacyPatches.split('-').map(patchLbl).join(' to ')} combined`)]] : []);
// choix du patch : par defaut, patchs collectes, ancien cumul
function patchSelect(sc) {
  if (!sc || !(sc.patches || []).length) return '';
  const opts = [['', TX('Patch par défaut', 'Default patch')]].concat(patchOpts(sc));
  return `<select id="tlpatch" aria-label="Patch">${opts.map(([k, l]) => `<option value="${esc(k)}"${k === tlPatch ? ' selected' : ''}>${esc(l)}</option>`).join('')}</select>`;
}
function onPatch(redraw) {
  const ps = $('#tlpatch');
  if (ps) ps.addEventListener('change', () => { tlPatch = ps.value; try { localStorage.setItem('atm-patch', tlPatch); } catch (e) { /* ignore */ } redraw(); });
}
async function tierData(mode) {
  const rk = mode === 'ranked' ? tlRank : '';
  const pt = mode === 'ranked' ? tlPatch : '';
  const ck = mode + '|' + rk + '|' + pt;
  const c = tierCache[ck];
  if (c && Date.now() - c.at < 60000) return c.d;
  const d = await api(`/api/tierlist?mode=${mode}${rk ? '&rank=' + rk : ''}${pt ? '&patch=' + encodeURIComponent(pt) : ''}`);
  tierCache[ck] = { at: Date.now(), d };
  return d;
}

// ---- tier list : memes composants que la page du serveur (seo/tierlist.rs), memes classes, memes barres
const ROLE_TITLE = EN ? { TOP: 'Top', JUNGLE: 'Jungle', MIDDLE: 'Mid', BOTTOM: 'Bot (ADC)', UTILITY: 'Support' } : { TOP: 'top', JUNGLE: 'jungle', MIDDLE: 'mid', BOTTOM: 'bot (ADC)', UTILITY: 'support' };
const pctTxt = (v) => `${nf(v, 1)}${PC}`;
// puce d'evolution du winrate : texte lu par les lecteurs d'ecran
const deltaAria = (d) => `${d < 0 ? '-' : '+'}${nf(Math.abs(d), 1)} ${TX('point sur la dernière journée', 'pts over the last day')}`;
const TIER_CL = { 'S+': 'sp', S: 's', A: 'a', B: 'b', C: 'c', D: 'd' };
// ecusson de tier : jumeau de tier_shield (seo/mod.rs), memes formes ; couleurs dans tokens.css (--tier-*)
const tierBadgeA = (t, big = false) => `<span class="a-tier${TIER_CL[t] ? ' a-tier-' + TIER_CL[t] : ''}${big ? ' a-tier-l' : ''}" aria-label="Tier ${esc(t || '?')}">${esc(t || '?')}</span>`;
// cellule de winrate : couleur de l'echelle, puce d'evolution (absente sous 0,05 point), barre divergente autour de 50 %
function wrTd(wr, g, d) {
  const chip = d != null && Math.abs(d) >= 0.05 ? `<span class="a-delta${d < 0 ? ' down' : ''}" aria-label="${deltaAria(d)}">${d < 0 ? '▼' : '▲'} ${nf(Math.abs(d), 1)}</span>` : '';
  return `<td class="n a-wr ${wrClass(wr, g)}" data-v="${wr}"><span class="a-cell"><span>${pctTxt(wr)}</span>${chip}<i class="a-bar a-div" style="--d:${(wr - 50).toFixed(2)}" aria-hidden="true"></i></span></td>`;
}
const lvPick = (v) => [1.5, 3, 5, 8].filter((t) => v >= t).length;
const lvBan = (v) => [2, 5, 10, 20].filter((t) => v >= t).length;
const rateTd = (v, max, attrs = '') => (v == null ? `<td class="n" data-v="0"${attrs}></td>`
  : `<td class="n a-m-pick" data-v="${v}" data-lv="${attrs.includes('data-m="ban"') ? lvBan(v) : lvPick(v)}"${attrs}><span class="a-cell"><span>${pctTxt(v)}</span><i class="a-bar" style="--v:${Math.min(100, v / Math.max(0.01, max) * 100).toFixed(1)}" aria-hidden="true"></i></span></td>`);
function tlTable(caption, list, mode) {
  if (!list.length) return '';
  const arena = mode === 'arena', bans = !arena && list.some((c) => c.br != null);
  const max = (k) => Math.max(0, ...list.map((c) => c[k] || 0));
  const [mpr, mbr, mt1] = [max('pr'), max('br'), max('top1')];
  const rows = list.map((c, i) => `<tr><td class="n a-rk">${i + 1}</td><th scope="row"><a class="a-champ" href="${champLink(c, mode)}">${champImg(c.champ)}${esc(c.name)}${mode === 'ranked' ? roleIcon(c.role) : ''}</a></th><td class="c" data-v="${c.score}">${tierBadgeA(c.tier)}</td>${arena
    ? `${rateTd(c.top1, mt1)}<td class="n" data-v="${c.pl}">${nf(c.pl, 1)}</td>`
    : `${wrTd(c.wr, c.g, c.dwr)}${rateTd(c.pr, mpr)}${bans ? rateTd(c.br, mbr, ' data-pri="2" data-m="ban"') : ''}`}<td class="n a-g" data-v="${c.g}" data-pri="2">${nf(c.g)}</td></tr>`).join('');
  return `<table class="a-tbl a-tlt" data-sortable><caption>${esc(caption)}</caption><thead><tr><th scope="col" class="n a-rk">#</th><th scope="col">Champion</th><th scope="col" class="c" data-sort>Tier</th>${arena
    ? `<th scope="col" class="n" data-sort>${TX('1re place', '1st place')}</th><th scope="col" class="n" data-sort="asc">${TX('Place moyenne', 'Avg. place')}</th>`
    : `<th scope="col" class="n" data-sort>${TX('Victoires', 'Win rate')}</th><th scope="col" class="n" data-sort>${TX('Pickrate', 'Pick rate')}</th>${bans ? '<th scope="col" class="n" data-sort data-pri="2">Bans</th>' : ''}`}<th scope="col" class="n" data-sort data-pri="2">${TX('Parties', 'Games')}</th></tr></thead><tbody>${rows}</tbody></table>`;
}
const tlPanel = (id, title, table, foot) => `<section class="a-panel" aria-labelledby="${id}"><header class="a-panel-h"><h2 class="a-panel-t" id="${id}">${esc(title)}</h2></header><div class="a-panel-b">${table}</div>${foot ? `<footer class="a-panel-f">${foot}</footer>` : ''}</section>`;
// tri au clic sur l'en-tete (bouton dans le <th>, aria-sort) ; l'ordre du serveur est l'ordre par defaut
function sortable(root) {
  root.querySelectorAll('table[data-sortable]').forEach((tb) => {
    if (tb.dataset.sortReady) return;
    tb.dataset.sortReady = '1';
    const ths = [...tb.tHead.rows[0].cells];
    ths.forEach((th, col) => {
      if (!th.hasAttribute('data-sort')) return;
      th.innerHTML = `<button type="button" class="a-sort">${th.innerHTML}</button>`;
      th.setAttribute('aria-sort', 'none');
      th.firstChild.addEventListener('click', () => {
        const asc0 = th.dataset.sort === 'asc';
        const cur = th.getAttribute('aria-sort');
        const asc = cur === 'none' ? asc0 : cur === 'descending';
        ths.forEach((x) => { if (x.hasAttribute('aria-sort')) x.setAttribute('aria-sort', 'none'); });
        th.setAttribute('aria-sort', asc ? 'ascending' : 'descending');
        const body = tb.tBodies[0];
        const v = (tr) => Number(tr.cells[col] && tr.cells[col].dataset.v) || 0;
        const rows = [...body.rows].sort((a, b) => (asc ? v(a) - v(b) : v(b) - v(a)));
        rows.forEach((tr, i) => { body.appendChild(tr); const rk = tr.querySelector('.a-rk'); if (rk) rk.textContent = i + 1; });
        // nouvel ordre : les 12 premieres lignes arrivent en cascade (20 ms), une seule fois par tri
        body.classList.remove('a-re'); void body.offsetWidth; body.classList.add('a-re');
      });
    });
  });
}
// filtre par nom (sans accents) : cache les lignes qui ne correspondent pas, dans tous les tableaux de la page
const fold = (s) => String(s || '').normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
function tlFilter(root, q) {
  const k = fold(q.trim());
  root.querySelectorAll('table.a-tbl tbody tr').forEach((tr) => { const th = tr.querySelector('th'); tr.classList.toggle('a-hide', !!k && !!th && !fold(th.textContent).includes(k)); });
}
// commandes de la tier list (page du serveur ou vue du script) : tri, filtre, rang, patch
function tlWire(root, redraw) {
  sortable(root);
  const q = root.querySelector('#tlq');
  if (q) { q.disabled = false; q.addEventListener('input', () => tlFilter(root, q.value)); }
  const rs = root.querySelector('#tlrank'), ps = root.querySelector('#tlpatch');
  // page du serveur : rang et patch rendus desactives (vue par defaut) ; un choix ouvre la vue recalculee
  const open = () => { liveView = true; route(); };
  if (rs) {
    // le choix par defaut garde le libelle du serveur (ce que couvrent vraiment les chiffres affiches)
    rs.querySelectorAll('.a-rkc').forEach((b) => { b.disabled = false; });
    rkWire(rs, () => (redraw || open)());
  }
  if (ps) {
    if (ps.disabled) {
      const first = ps.options[0] ? ps.options[0].textContent : TX('Patch par défaut', 'Default patch');
      tierData('ranked').then((d) => {
        const sc = d && d.scope;
        if (!sc || !(sc.patches || []).length || !ps.isConnected) return;
        const opts = [['', first]].concat(patchOpts(sc));
        ps.innerHTML = opts.map(([k, l]) => `<option value="${esc(k)}">${esc(l)}</option>`).join('');
        ps.value = ''; ps.disabled = false;
      }).catch(() => {});
    }
    ps.addEventListener('change', () => { tlPatch = ps.value; try { localStorage.setItem('atm-patch', tlPatch); } catch (e) { /* ignore */ } (redraw || open)(); });
  }
}
async function tierlist(mode, roleSel) {
  mode = MODES[mode] ? mode : 'ranked';
  const ranked = mode === 'ranked', arena = mode === 'arena';
  const role = ranked && ROLE_FR[roleSel] ? roleSel : '';
  loading('Tier list', TX('Calcul du classement.', 'Ranking the champions.'));
  let d;
  try { d = await tierData(mode); } catch (e) { problem(TX('Tier list indisponible', 'Tier list unavailable'), e.message); return; }
  document.title = EN
    ? (ranked ? (role ? `LoL ${ROLE_TITLE[role]} tier list: best ranked picks | ATMapp` : 'LoL tier list: best champions for every role | ATMapp') : `LoL ${MODES[mode]} tier list: best champions | ATMapp`)
    : ranked ? (role ? `Tier list ${ROLE_TITLE[role]} LoL : meilleurs picks en classé | ATMapp` : 'Tier list LoL : meilleurs champions par poste | ATMapp') : `Tier list ${MODES[mode]} LoL : meilleurs champions | ATMapp`;
  const upd = d.updated ? new Date(d.updated * 1000).toLocaleString(LOC, { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' }) : '';
  // ligne de portee : exactement ce que l'API a renvoye (patch, rangs, parties)
  const scope = [ranked ? `${scopeTxt(d.scope)}${d.scope && !d.scope.legacy && tlRank && tlRank !== 'tous' ? ` (${rankLabel(d.scope)})` : ''}` : TX(`Parties ${MODES[mode]}`, `${MODES[mode]} games`) + (d.patch ? ', patch ' + esc(patchLbl(d.patch)) : ''), TX(`${nf(d.matches)} parties`, `${nf(d.matches)} games`), upd ? TX(`mis à jour le ${upd}`, `updated ${upd}`) : ''].filter(Boolean).join(' · ');
  const cur = (b) => (b ? ' aria-current="page"' : '');
  const h1 = EN
    ? (ranked ? (role ? `LoL ${ROLE_TITLE[role]} tier list: best ranked champions` : 'LoL tier list: the best champions in all five roles') : `${MODES[mode]} tier list: best champions`)
    : ranked ? (role ? `Tier list ${ROLE_TITLE[role]} LoL : meilleurs champions en classé` : 'Tier list LoL : les meilleurs champions des cinq postes') : `Tier list ${MODES[mode]} : meilleurs champions`;
  let body = '';
  {
    // classé tous postes : un seul classement, tier puis score (meme ordre que seo/tierlist.rs global_order)
    const TO = ['S+', 'S', 'A', 'B', 'C', 'D'], tr = (c) => (TO.indexOf(c.tier) + 7) % 7;
    const l = role ? d.champs.filter((c) => c.role === role) : ranked ? d.champs.slice().sort((a, b) => tr(a) - tr(b) || b.score - a.score) : d.champs;
    const t = role ? TX(`Classement complet des champions ${ROLE_FR[role].toLowerCase()}`, `Full ${ROLE_FR[role]} champion ranking`) : ranked ? TX('Classement de tous les champions, tous postes', 'Every champion, every role') : TX(`Tier list ${MODES[mode]}`, `${MODES[mode]} tier list`);
    body = l.length ? tlPanel('tl-all', t, tlTable(t, l, mode), '') : '';
  }
  view.innerHTML = `<article class="a-page">
    <h1>${esc(h1)}</h1>
    <p class="fresh">${scope}.</p>
    ${modeOld(mode) ? `<p class="fresh">${TX(`Le mode ${MODES[mode]} n'est plus dans le jeu depuis le patch ${esc(patchLbl(modeOld(mode)))} : ce sont les données de ce patch-là.`, `${MODES[mode]} left the game in patch ${esc(patchLbl(modeOld(mode)))}, so these are the stats from that patch.`)}</p>` : ''}
    <div class="a-controls" data-tl-controls>
      <nav class="a-tabs" aria-label="${TX('Mode de jeu', 'Game mode')}">${modeTabs().map(([k, l]) => `<a href="/tierlist${k === 'ranked' ? '' : '/' + k}"${cur(k === mode)}>${l}</a>`).join('')}</nav>
      ${ranked ? `<nav class="a-seg" aria-label="${TX('Poste', 'Role')}"><a href="/tierlist"${cur(!role)}>${TX('Tous', 'All')}</a>${Object.keys(ROLE_FR).map((r) => { const l = r === 'BOTTOM' ? 'ADC' : ROLE_FR[r]; return `<a class="a-rb" href="/tierlist/ranked/${r}" data-l="${l}"${cur(r === role)}>${roleBtn(r, l)}</a>`; }).join('')}</nav>` : ''}
      <div class="a-push">${ranked ? `${rankOpts(d.scope).length ? `${rkChips('tlrank', d.scope, tlRank)}` : ''}${patchSelect(d.scope).replace('<select id="tlpatch"', '<select class="a-select" id="tlpatch"')}` : ''}
      <input type="search" class="a-input" id="tlq" placeholder="${TX('Filtrer un champion', 'Filter champions')}" aria-label="${TX('Filtrer un champion', 'Filter champions')}"></div>
    </div>
    ${body}
  </article>`;
  tlWire(view, () => tierlist(mode, role));
}

// ---- page de champion (vue interactive) : memes composants que la page du serveur (seo/champion.rs)
const icn = (k, id, px = 28) => (id == null || id === '' ? '' : `<img class="a-ic" src="${img(k, id)}" width="${px}" height="${px}" alt="" loading="lazy">`);
const nameTh = (icons, name) => `<th scope="row"><span class="a-nm">${icons ? `<span class="a-ics">${icons}</span>` : ''}<span>${name}</span></span></th>`;
const gTd = (g, pri = ' data-pri="2"') => `<td class="n a-g" data-v="${g}"${pri}>${nf(g)}</td>`;
const pickWrG = (x, games = true) => `${rateTd(x.pick, 100)}${wrTd(x.wr, x.g != null ? x.g : 1e9, null)}${games && x.g != null ? gTd(x.g) : ''}`;
const aTbl = (cap, head, rows, cls = '') => (rows.length ? `<table class="a-tbl${cls}"><caption>${esc(cap)}</caption><thead><tr>${head.map(([t, a]) => `<th scope="col"${a || ''}>${t}</th>`).join('')}</tr></thead><tbody>${rows.join('')}</tbody></table>` : '');
const aPanel = (id, title, sub, body, foot = '', tag = 'h2') => `<section class="a-panel" id="${id}" aria-labelledby="${id}-t"><header class="a-panel-h"><div><${tag} class="a-panel-t" id="${id}-t">${esc(title)}</${tag}>${sub ? `<div class="a-panel-s"><p>${sub}</p></div>` : ''}</div></header><div class="a-panel-b">${body}</div>${foot ? `<footer class="a-panel-f"><p>${foot}</p></footer>` : ''}</section>`;
const keysHtml = (o) => o.split('').map((k) => `<kbd class="a-key">${k}</kbd>`).join(TX(' puis ', ' then '));
const H_N = ' class="n"', H_N2 = ' class="n" data-pri="2"';
function runeVis(pg) {
  if (!pg || !pg.perks || pg.perks.length < 6) return '';
  const r = (i, px = 28) => icn('rune', pg.perks[i], px);
  return `<div class="a-runes" aria-hidden="true"><span class="a-rtree">${icn('rune', pg.primary, 20)}${r(0, 40)}${r(1)}${r(2)}${r(3)}</span><span class="a-rtree">${icn('rune', pg.sub, 20)}${r(4)}${r(5)}</span></div>`;
}
function lvlGrid(seq) {
  const lv = seq.split('');
  return `<div class="a-lvl"><table class="a-grid"><caption>${TX('Compétence montée à chaque niveau', 'Skill leveled at each level')}</caption><thead><tr><td></td>${lv.map((_, i) => `<th scope="col">${i + 1}</th>`).join('')}</tr></thead><tbody>${['Q', 'W', 'E', 'R'].map((k) => `<tr><th scope="row"><kbd class="a-key">${k}</kbd></th>${lv.map((c, i) => (c === k ? `<td class="on${k === 'R' ? ' r' : ''}">${i + 1}</td>` : '<td></td>')).join('')}</tr>`).join('')}</tbody></table></div>`;
}
// tuiles de chiffres : apres un changement de patch ou de rang, une valeur qui change roule dans son sens
// (haut si elle monte, bas si elle baisse) ; premier affichage : rien ne bouge
let tilesPrev = { path: '', v: [] };
function rollTiles(root) {
  const bs = [...root.querySelectorAll('.a-tiles .a-tile b')];
  const num = (t) => parseFloat((EN ? t.replace(/,/g, '') : t).replace(/[\s\u202f\u00a0%]/g, '').replace(',', '.').replace('−', '-'));
  const now = bs.map((b) => b.textContent);
  if (tilesPrev.path === location.pathname) {
    bs.forEach((b, i) => {
      const a = num(tilesPrev.v[i] || ''), c = num(now[i]);
      if (now[i] !== tilesPrev.v[i] && !isNaN(a) && !isNaN(c)) b.classList.add(c >= a ? 'a-roll-up' : 'a-roll-down');
    });
  }
  tilesPrev = { path: location.pathname, v: now };
}
async function championPage(key, mode, role) {
  mode = MODES[mode] ? mode : 'ranked';
  loading(key, TX('Chargement du build.', 'Loading the build.'));
  let d;
  const view_q = mode === 'ranked' ? `${tlRank === 'tous' ? '&rank=tous' : ''}${tlPatch ? '&patch=' + encodeURIComponent(tlPatch) : ''}` : '';
  try { d = await api(`/api/champion?key=${encodeURIComponent(key)}&mode=${mode}${role ? '&role=' + role : ''}${view_q}`); } catch (e) { problem(TX('Build indisponible', 'Build unavailable'), e.message); return; }
  const e = d.entry || {}, ranked = mode === 'ranked', arena = mode === 'arena';
  const name = esc(d.name);
  const it = (i) => icn('item', i.id);
  let body = '';
  if (ranked) {
    // blocs du design d'origine (memes que la page du serveur, seo/champion.rs : rl, rls, item_tile)
    const rl = (icons, nm, x, games = true) => `<li class="a-rl"><span class="a-ics">${icons}</span><span class="a-rl-t"><b>${nm}</b><small>${pctTxt(x.pick)} ${TX('des parties', 'of games')}${games && x.g != null ? ' · ' + nf(x.g) : ''}</small></span><span class="a-rl-v num ${wrClass(x.wr, x.g)}">${pctTxt(x.wr)}</span></li>`;
    const rls = (h, rows) => (rows.length ? `${h ? `<h3 class="a-sub">${h}</h3>` : ''}<ul class="a-rls">${rows.join('')}</ul>` : '');
    const tileI = (x) => `<li class="a-it">${icn('item', x.id, 48)}<b>${esc(x.name)}</b><small>${pctTxt(x.pick)} · <span class="${wrClass(x.wr, x.g)}">${pctTxt(x.wr)}</span></small><small>${nf(x.g)} ${TX('parties', 'games')}</small></li>`;
    const tilesI = (h, l) => (l.length ? `<h3 class="a-sub">${h}</h3><ul class="a-its">${l.map(tileI).join('')}</ul>` : '');
    const shards = (pg) => { const l = (pg.perks || []).map((x) => SHARD_FR[x]).filter(Boolean); return l.length ? `<p class="a-shards"><span class="sr-only">${TX('Fragments : ', 'Shards: ')}</span>${l.map((x) => `<span class="a-chip">${esc(x)}</span>`).join('')}</p>` : ''; };
    const pages = (d.pages || []).map((pg) => `<li>${runeVis(pg)}${shards(pg)}<p>${esc((pg.names || []).join(', '))}. ${TX(`Jouée dans ${pctTxt(pg.pick)} des pages, ${pctTxt(pg.wr)} de victoires sur ${nf(pg.g)} parties.`, `Used on ${pctTxt(pg.pick)} of pages, ${pctTxt(pg.wr)} win rate over ${nf(pg.g)} games.`)}</p></li>`).join('');
    const runesP = aPanel('runes', TX(`Runes ${de(d.name)}`, `${de(d.name)} runes`), '', `${pages ? `<div class="a-rpages"><h3 class="a-sub">${TX('Pages de runes complètes', 'Full rune pages')}</h3><ol>${pages}</ol></div>` : ''}${rls(TX('Rune principale', 'Keystone'), d.runes.keystones.map((r) => rl(icn('rune', r.id, 32), esc(r.name), r)))}${rls(TX('Arbre secondaire', 'Secondary tree'), d.runes.secondary.map((r) => rl(icn('rune', r.id, 32), esc(r.name), r, false)))}`);
    const sp = d.spells.map((x) => rl(x.spells.map((s) => icn('spell', s, 32)).join(''), esc(x.spells.map((s) => SPELL_FR[s] || s.replace('Summoner', '')).join(TX(' et ', ' and '))), x, false));
    const sk = d.skills.map((x) => rl(`<span class="a-ord">${x.order.split('').join(' › ')}</span>`, TX(`${x.order[0]} en premier, puis ${x.order[1] || ''}`, `${x.order[0]} first, then ${x.order[1] || ''}`), x, false));
    const big = d.skills[0] ? `<p class="a-keys">${d.skills[0].order.split('').map((c) => `<kbd class="a-key">${c}</kbd>`).join('<span aria-hidden="true">›</span>')}</p>` : '';
    const lv = d.lvl && d.lvl[0];
    const skP = aPanel('competences', TX("Sorts d'invocateur et ordre des compétences", 'Summoner spells and skill order'), '', rls(TX("Sorts d'invocateur", 'Summoner spells'), sp) + (sk.length ? `<h3 class="a-sub">${TX('Compétences montées en priorité', 'Skill priority')}</h3>` : '') + big + rls('', sk)
      + (lv ? `<h3 class="a-sub">${TX('Niveau par niveau', 'Level by level')}</h3>${lvlGrid(lv.seq)}<div class="a-note"><p>${TX(`Montée la plus fréquente : ${pctTxt(lv.pick)} des parties relevées, ${pctTxt(lv.wr)} de victoires.`, `Most common order: ${pctTxt(lv.pick)} of tracked games, ${pctTxt(lv.wr)} win rate.`)}</p></div>` : ''));
    body += `<div class="a-panels a-2 a-build2">${runesP}${skP}</div>`;
    const st = (d.start || []).map((x) => rl(x.items.map((i) => icn('item', i.id, 32)).join(''), esc(x.items.map((i) => i.name + (i.n > 1 ? ' x' + i.n : '')).join(' + ')), x));
    const pa = (d.paths || []).map((x) => rl(x.items.map((i) => icn('item', i.id, 32)).join('<i class="a-then" aria-hidden="true">›</i>'), esc(x.items.map((i) => i.name).join(TX(' puis ', ' then '))), x));
    const duo = `<div class="a-duo${st.length && st.length === pa.length ? ' a-pair' : ''}">${st.length ? `<div>${rls(TX('Objets de départ', 'Starting items'), st)}</div>` : ''}${pa.length ? `<div>${rls(TX(`Ordre d'achat des trois premiers objets (${nf(d.n.paths)} parties)`, `Build order of the first three items (${nf(d.n.paths)} games)`), pa)}</div>` : ''}</div>`;
    // ordre d'achat masque sous 100 chemins (tier.rs PATHS_MIN) ; biais du winrate des objets finis tard (seo/champion.rs t_items_wr)
    const PATHS_MIN = 100, np = (d.n && d.n.paths) || 0;
    const itNote = (!pa.length && d.n && d.n.start >= 10 ? TX(`L'ordre d'achat s'affiche à partir de ${PATHS_MIN} parties avec trois objets finis, il y en a ${nf(np)} sur ce poste. `, `Build order shows from ${PATHS_MIN} games with three completed items; this role has ${nf(np)}. `) : '')
      + TX("Le winrate d'un objet fini tard est gonflé : on l'achète surtout dans les parties longues, souvent déjà gagnées.", "Late items have an inflated win rate: they're mostly bought in long games that are often already won.");
    body += aPanel('objets', TX(`Objets ${de(d.name)} : départ, ordre d'achat, bottes`, `${de(d.name)} items: starters, build order, boots`), itNote, tilesI(TX('Objets finis les plus construits', 'Most built finished items'), d.items.core) + tilesI(TX('Bottes', 'Boots'), d.items.boots) + duo);
    // « Bon contre / Contre par » juste sous l'en-tete, puis le build des OTP (#otp-slot, rempli par otpShelf),
    // dans l'ordre de la page du serveur (seo/champion.rs)
    const k = Math.min(d.matchups.strong.length, d.matchups.weak.length, 5);
    let top = '';
    if (k >= 2) {
      const muHref = (m) => { const [x, y] = [d.key.toLowerCase(), m.key.toLowerCase()].sort(); return `/matchup/${encodeURIComponent(x)}-vs-${encodeURIComponent(y)}/${PICK_SLUG[e.role] || 'mid'}`; };
      const muRow = (m) => `<li class="a-rl"><span class="a-ics">${icn('champion', m.champ, 40)}</span><span class="a-rl-t"><b><a href="${muHref(m)}">${esc(m.name)}</a></b><small>${plur(m.g, 'partie')}</small></span><span class="a-rl-v num ${wrClass(m.wr, m.g)}">${pctTxt(m.wr)}</span></li>`;
      const sub = TX(`Victoires ${de(name)} en voie, classées par la borne basse à 95 %.`, `${de(name)} lane win rate, sorted by the 95% lower bound.`);
      top = `<h2 id="matchups">${TX(`Matchups ${de(name)}`, `${name} matchups`)}</h2><div class="a-panels a-2">${aPanel('mu-fav', TX('Bon contre', 'Strong against'), sub, rls('', d.matchups.strong.slice(0, k).map(muRow)), '', 'h3')}${aPanel('mu-hard', TX('Contré par', 'Countered by'), sub, rls('', d.matchups.weak.slice(0, k).map(muRow)), '', 'h3')}</div>`;
    }
    // apres le build des OTP : leur classement et leurs parties (#otp-more), puis les videos (#vid-slot)
    // ordre de la page du serveur (Edwin, 2026-12-13) : matchups, build des OTP, runes / sorts / objets, OTP
    body = top + '<div id="otp-slot"></div>' + body + '<div id="otp-more"></div><div id="vid-slot" class="a-vslot"></div>';
  } else {
    // regles Riot : pas de winrate (ni place moyenne) pour les augments et les objets d'Arena, seulement la popularite
    const augs = (d.augments && d.augments.popular) || [];
    if (mode !== 'aram' && augs.length) body += aPanel('augments', TX(`Augments les plus choisis sur ${d.name}`, `Most picked augments on ${d.name}`), '', aTbl('Augments', [['Augment'], [TX('Choisi', 'Picked'), H_N], [TX('Parties', 'Games'), H_N]], augs.map((a) => `<tr>${nameTh(icn('aug', a.id), esc(a.name))}${rateTd(a.pick, 100)}${gTd(a.g, '')}</tr>`)));
    const wr = !arena && d.items.core.some((i) => i.wr != null);
    body += aPanel('objets-mode', TX(`Objets ${de(d.name)} en ${MODES[mode]}`, `${d.name} ${MODES[mode]} items`), '', aTbl(TX('Objets', 'Items'), [[TX('Objet', 'Item')], [TX('Construit', 'Built'), H_N]].concat(wr ? [[TX('Victoires', 'Win rate'), H_N]] : []).concat([[TX('Parties', 'Games'), H_N]]),
      d.items.core.map((i) => `<tr>${nameTh(it(i), esc(i.name))}${rateTd(i.pick, 100)}${wr ? wrTd(i.wr, i.g, null) : ''}${i.g != null ? gTd(i.g, '') : '<td></td>'}</tr>`)));
  }
  // couleur selon ce que mesure la tuile (meme regle que seo/mod.rs meaning)
  const meaning = (l) => (/pick|présence|choisi/i.test(l) ? 'a-m-pick' : /ban/i.test(l) ? 'a-m-ban' : /^(parties|games)/i.test(l) ? 'a-m-n' : '');
  const tile = (l, v, c = '') => `<li class="a-tile"><small>${l}</small><b class="${c || meaning(l)}">${v}</b></li>`;
  const chip = (x) => (x != null && Math.abs(x) >= 0.05 ? `<span class="a-delta${x < 0 ? ' down' : ''}" aria-label="${deltaAria(x)}">${x < 0 ? '▼' : '▲'} ${nf(Math.abs(x), 1)}</span>` : '');
  const [L_WR, L_PR, L_G] = [TX('Winrate', 'Win rate'), TX('Pickrate', 'Pick rate'), TX('Parties', 'Games')];
  const tiles = ranked ? tile(L_WR, pctTxt(e.wr) + chip(e.dwr), wrClass(e.wr, e.g)) + tile(L_PR, pctTxt(e.pr)) + (e.br != null ? tile('Bans', pctTxt(e.br)) : '') + tile(L_G, nf(e.g))
    : arena ? tile('Top 1', pctTxt(d.stats.top1)) + tile(L_G, nf(d.g)) : tile(L_WR, pctTxt(d.stats.wr), wrClass(d.stats.wr, d.g)) + tile(L_PR, pctTxt(e.pr)) + tile(L_G, nf(d.g));
  const cur = (b) => (b ? ' aria-current="page"' : '');
  const tot = d.roles.reduce((n, r) => n + (r.pr || 0), 0) || 1;
  const filters = d.scope ? `<div class="a-push">${rankOpts(d.scope).length ? `${rkChips('chrank', d.scope, tlRank)}` : ''}${patchSelect(d.scope).replace('<select id="tlpatch"', '<select class="a-select" id="tlpatch"')}</div>` : '';
  const scope = d.scope ? TX(`${scopeTxt(d.scope)} : ${nf(d.scope.games)} parties.`, `${scopeTxt(d.scope)}: ${nf(d.scope.games)} games.`) : TX(`Données cumulées jusqu'au patch ${esc(patchLbl(d.patch) || '?')}.`, `Combined data up to patch ${esc(patchLbl(d.patch) || '?')}.`);
  const roleN = e.role === 'BOTTOM' ? 'ADC' : ROLE_FR[e.role] || '';
  view.innerHTML = `<article class="a-page">
    <div class="a-hero a-bn"><span class="a-portrait">${icn('champion', d.champ, 64)}</span>
      <div class="a-bn-id"><p class="a-bn-n">${name}${e.tier && !arena ? tierBadgeA(e.tier) : ''}</p><p class="a-bn-s">${TX(`Build ${ranked ? 'Classé ' + roleN : 'en ' + MODES[mode]}`, `${ranked ? 'Ranked ' + roleN : MODES[mode]} build`)} ${d.scope ? ' · ' + scopeTxt(d.scope) : ''}</p>
      ${ranked && d.roles.length > 1 ? `<nav class="a-bn-r" aria-label="${TX('Poste', 'Role')}">${d.roles.map((r) => `<a href="/champion/${encodeURIComponent(d.key)}/${mode}/${r.role}"${cur(r.role === e.role)}>${roleSvg(r.role)}<b>${r.role === 'BOTTOM' ? 'ADC' : ROLE_FR[r.role]}</b><small>${nf(r.pr / tot * 100, 1)}${PC}</small></a>`).join('')}</nav>` : ''}</div>
      <ul class="a-tiles">${tiles}</ul>
      <img class="a-splash-h" src="/api/splash/${encodeURIComponent(d.champ)}?v=${encodeURIComponent(status.version || '')}" width="640" height="360" alt="" loading="lazy" decoding="async"></div>
    <div class="a-bn-txt"><h1>${TX(`Build ${name} ${ranked ? (ROLE_FR[e.role] || '') : 'en ' + MODES[mode]}`, `${name} ${ranked ? (ROLE_FR[e.role] || '') : MODES[mode]} build`)}</h1><p class="fresh">${scope}</p></div>
    <div class="a-controls a-ch-controls"><nav class="a-tabs" aria-label="${TX('Mode de jeu', 'Game mode')}">${modeTabs().map(([k, l]) => `<a href="/champion/${encodeURIComponent(d.key)}/${k}"${cur(k === mode)}>${l}</a>`).join('')}</nav>${filters}</div>
    ${body}</article>`;
  document.title = EN
    ? (ranked ? `${d.name} ${ROLE_FR[e.role] || ''} build: runes, items and counters | ATMapp` : `${d.name} ${MODES[mode]}: build and items | ATMapp`)
    : ranked ? `${d.name} build ${ROLE_FR[e.role] || ''} : runes, objets et counters | ATMapp` : `${d.name} ${MODES[mode]} : build et objets | ATMapp`;
  rollTiles(view);
  const cr = $('#chrank');
  rkWire(cr, () => championPage(key, mode, role));
  onPatch(() => championPage(key, mode, role));
  const art = view.querySelector('article');
  if (ranked) await otpShelf(art, d.key, d.name);
  videoShelf(art, d.champ, d.name);
}
// ---- OTP : les meilleurs one-tricks EUW du champion (liste LegendsTracker), leur build et leurs parties ----
// page de runes complete stockee en texte : "8100:8112,8139,8138,8135|8200:8226,8210|5008,5008,5011"
function rpParse(s) {
  const [a, b, c] = (s || '').split('|');
  if (!a || !b) return null;
  const [p, pk] = a.split(':'), [q, sk] = b.split(':');
  const perks = [...(pk || '').split(','), ...(sk || '').split(','), ...(c || '').split(',')].map(Number);
  return perks.length >= 6 ? { primary: Number(p), sub: Number(q), perks } : null;
}
// One-tricks du champion (spec 6.9) : classement, build tire de leurs parties, dernieres parties
async function otpShelf(root, key, name) {
  let r; try { r = await api(`/api/otp?key=${encodeURIComponent(key)}`); } catch (e) { return; }
  if (!r) return;
  await ddNames();
  const nmOf = (k, id) => (DDN && DDN[k] && DDN[k][id]) || '';
  const it = (id, t) => tipImg(icn('item', id, 24), nmOf('items', id) + (t != null && t >= 0 ? ` · ${t} min` : ''));
  const ru = (id, px = 24) => tipImg(icn('rune', id, px), nmOf('runes', id));
  const players = r.players.filter((o) => o.src !== 'video');
  const b = r.build;
  let out = '';
  if (players.length) {
    const rows = players.slice(0, 10).map((o, i) => `<tr><td class="a-rk">${i + 1}</td><th scope="row"><a class="a-champ" href="/p/${o.reg || 'euw1'}/${idPath(o.n + '#' + o.t)}">${esc(o.n)} <small>#${esc(o.t)}</small></a></th>
      <td data-pri="2"><span class="a-lv-r">${o.tier ? `<img src="/ranks/${esc(o.tier)}.png" alt="" width="20" height="20">` : ''}${esc(TIER[o.tier] || o.tier || '')}${o.lp ? ` <span class="num">${nf(o.lp)} LP</span>` : ''}</span></td>
      <td class="n a-g">${nf(o.g)}</td><td class="n" data-pri="2">${P(o.share)}</td><td class="n">${wrB(o.wr, 100)}</td></tr>`);
    const np = plur(r.nPlayers || players.length, 'joueur');
    out += EN
      ? aPanel('one-tricks', `${name} one-tricks: ranking`, `${np} tracked · at least 40% of their games on ${esc(name)} · sorted by rank, then games on ${esc(name)}`, aTbl(`${name} one-tricks`, [['#', ' class="a-rk"'], ['Player'], ['Rank', ' data-pri="2"'], [`Games on ${esc(name)}`, H_N], ['Share of their games', H_N2], ['Win rate', H_N]], rows))
      : aPanel('one-tricks', `One-tricks ${de(name)} : classement`, `${np} suivis · au moins 40 % de leurs parties sur ${esc(name)} · classés par rang et par nombre de parties sur ${esc(name)}`, aTbl(`One-tricks ${de(name)}`, [['#', ' class="a-rk"'], ['Joueur'], ['Rang', ' data-pri="2"'], [`Parties sur ${esc(name)}`, H_N], ['Part de ses parties', H_N2], ['Victoires', H_N]], rows));
  }
  // build des OTP : meme bloc que la page du serveur (seo/champion.rs otp_block), seuil OTP_MIN
  const slot = root.querySelector('#otp-slot');
  if (b && b.g >= 30 && slot) {
    const wrs = (wr, g) => `<span class="num ${wrClass(wr, g)}">${P(wr)}</span>`;
    const col = (h, inner) => (inner ? `<div><h3 class="a-sub">${h}</h3>${inner}</div>` : '');
    const keys = b.keystones.slice(0, 2).map((k) => `<li>${icn('rune', k.id, 32)}<b>${esc(k.name)}</b><span class="num">${P(k.pick)}</span></li>`).join('');
    const sp = b.spells[0] ? `<p class="a-otp-l"><span class="a-ics">${b.spells[0].spells.map((x) => icn('spell', x, 32)).join('')}</span><span class="num">${P(b.spells[0].pick)}</span></p>` : '';
    const sk = b.skills[0] && b.skills[0].order ? `<p class="a-keys">${b.skills[0].order.split('').map((c) => `<kbd class="a-key">${c}</kbd>`).join('<span aria-hidden="true">›</span>')}</p>` : '';
    const its = [...b.items.core, ...b.items.boots.slice(0, 1)];
    const top = `<div class="a-otp-top">${col(TX('Rune clé', 'Keystone'), keys ? `<ul class="a-otp-k">${keys}</ul>` : '')}<div>${col(TX('Sorts', 'Spells'), sp)}${col(TX('Compétences', 'Skills'), sk)}</div>${col(TX('Objets', 'Items'), its.length ? `<p class="a-otp-ics">${its.map((x) => icn('item', x.id, 40)).join('')}</p>` : '')}</div>`;
    const sets = (l, sep) => (l || []).slice(0, 3).map((x) => `<li><span class="a-ics">${x.items.map((id) => icn('item', id, 32)).join(sep)}</span><small>${plur(x.g, 'partie')} · ${wrs(x.wr, x.g)}</small></li>`).join('');
    const v = [[TX('Départ', 'Starting items'), sets(b.starts, '')], [TX('Ordre des objets', 'Item order'), sets(b.paths, '<i class="a-then" aria-hidden="true">›</i>')]].filter((x) => x[1]).map(([h, l]) => `<div class="a-otp-v"><h3 class="a-sub">${h}</h3><ul>${l}</ul></div>`).join('');
    const champs = (l) => (l || []).map((c) => `<li><a href="/champion/${encodeURIComponent(c.key)}">${icn('champion', c.champ, 40)}</a>${wrs(c.wr, c.g)}<span class="sr-only"> ${esc(c.name)} ${TX('sur', 'over')} ${plur(c.g, 'partie')}</span></li>`).join('');
    const three = [[TX('Meilleurs alliés', 'Best allies'), b.with && b.with.best], [TX('Contre qui ça gagne', 'Wins against'), b.foes && b.foes.easy], [TX('Contre qui ça perd', 'Loses against'), b.foes && b.foes.hard]].map(([h, l]) => { const x = champs(l); return x ? `<div><h3 class="a-sub">${h}</h3><ul class="a-otp-p">${x}</ul></div>` : ''; }).join('');
    slot.outerHTML = aPanel('otp', TX(`Build des OTP ${de(name)}`, `${name} OTP build`), '', top + v + (three ? `<div class="a-otp-3">${three}</div>` : ''), TX(`D'après les ${nf(b.nTop || 0)} one-tricks les plus haut classés et les plus assidus sur ${esc(name)}, ${plur(b.g, 'partie')} classées, ${P(b.wr, 1)} de victoires.`, `Based on the ${nf(b.nTop || 0)} highest-ranked, most dedicated ${esc(name)} one-tricks: ${nf(b.g)} ranked games, ${P(b.wr, 1)} win rate.`));
  }
  if (r.games.length) {
    const rows = r.games.map((g) => {
      const pg = rpParse(g.rp);
      const order = (g.order || []).slice(0, 7);
      const items = order.length ? order.map((id, i) => it(id, g.order_t ? g.order_t[i] : null)).join('') : (g.items || []).filter((x) => x).map((x) => it(x)).join('');
      return `<tr><td><b class="${g.win ? 'up' : 'down'}">${g.win ? TX('Victoire', 'Victory') : TX('Défaite', 'Defeat')}</b><small class="a-g"> ${g.at ? ago(g.at) : ''}</small></td><th scope="row">${esc(g.n)} <small class="a-g">${REG[g.reg] || 'EUW'}</small></th>
        <td class="n">${kdaH(g.k, g.d, g.a)}</td><td data-pri="2">${g.vsImg ? `${portrait(g.vsImg, 24)} <small class="a-g">${TX('contre', 'vs')} ${esc(g.vsName)}</small>` : ''}</td>
        <td data-pri="2"><span class="a-ics">${pg ? [pg.perks[0], pg.sub].map((x) => ru(x)).join('') : ru(g.key)}${(g.spellIds || []).map((s) => icn('spell', s, 24)).join('')}</span></td>
        <td><span class="a-ics a-otp-it">${items}</span></td></tr>`;
    });
    const gt = TX(`Dernières parties des one-tricks sur ${name}`, `Recent ${name} one-trick games`);
    out += aPanel('otp-games', gt, order0(r.games) ? TX('objets dans l\'ordre d\'achat, minute dans la bulle', 'items in purchase order, minute in the tooltip') : TX('objets de fin de partie', 'end-of-game items'), aTbl(gt, [[TX('Résultat', 'Result')], [TX('Joueur', 'Player')], ['KDA', H_N], [TX('Adversaire', 'Opponent'), ' data-pri="2"'], [TX('Runes et sorts', 'Runes and spells'), ' data-pri="2"'], [TX('Objets', 'Items')]], rows));
  }
  const more = root.querySelector('#otp-more');
  if (more) more.outerHTML = out; else if (out) root.insertAdjacentHTML('beforeend', out);
}
const order0 = (games) => games.some((g) => g.order && g.order.length);
// ---- videos de Challengers (flux RSS publics des chaines YouTube, sans telechargement) ----
// Vignette d'abord ; le lecteur YouTube officiel ne se charge qu'au clic.
function videoCard(v) {
  const vs = v.vs ? ` <small>${TX('contre', 'vs')} ${esc((typeof DDN !== 'undefined' && DDN && DDN.champs[v.vs] ? DDN.champs[v.vs].n : v.vs))}</small>` : '';
  return `<button class="vid" type="button" data-yt="${esc(v.id)}"><img src="https://i.ytimg.com/vi/${esc(v.id)}/mqdefault.jpg" alt="" loading="lazy">
    <span class="vt">${esc(v.title)}</span><small>${v.player ? esc(v.player) + (v.lp ? ' · ' + nf(v.lp) + ' LP' : '') : esc(v.channel || '')}${v.dur ? ' · ' + mmss2(v.dur) : ''}</small>${vs}
    ${v.kda ? `<small class="${v.win === true ? 'win-t' : v.win === false ? 'loss-t' : ''}">${v.win === true ? TX('Victoire', 'Victory') : v.win === false ? TX('Défaite', 'Defeat') : ''} ${esc(v.kda.split(' |')[0])}</small>` : ''}
    ${v.build ? `<small class="vb">${esc(v.build)}</small>` : ''}</button>`;
}
const mmss2 = (s) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, '0')}`;
function bindVideos(root) {
  root.querySelectorAll('.vid[data-yt]').forEach((b) => b.addEventListener('click', () => {
    b.outerHTML = `<div class="vid playing"><iframe src="https://www.youtube-nocookie.com/embed/${encodeURIComponent(b.dataset.yt)}?autoplay=1&rel=0" title="${TX('Vidéo', 'Video')}" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen></iframe></div>`;
  }));
}
async function videoShelf(root, champ, name, vs) {
  let r; try { r = await api(`/api/videos?champ=${encodeURIComponent(champ)}${vs ? '&vs=' + encodeURIComponent(vs) : ''}&limit=8`); } catch (e) { return; }
  // place reservee (#vid-slot, page du serveur ou vue de l'appli) : remplie, ou retiree s'il n'y a rien
  const slot = root.querySelector('#vid-slot');
  if (!r || !r.videos || !r.videos.length) { if (slot) slot.remove(); return; }
  const html = `<section class="a-panel vids"><header class="a-panel-h"><h2 class="a-panel-t">${TX(`Vidéos de Challengers sur ${esc(name || champ)}`, `Challenger videos on ${esc(name || champ)}`)}</h2></header><div class="a-panel-b"><div class="vgrid">${r.videos.map(videoCard).join('')}</div></div></section>`;
  if (slot) { slot.innerHTML = html; bindVideos(slot.firstElementChild); } else { root.insertAdjacentHTML('beforeend', html); bindVideos(root.lastElementChild); }
}

// ---------------------------------------------------------------- profil
const cache = {};
const FRESH_MS = 60000;
const freshKey = (reg, id) => `atm-fresh|${reg}|${id}`.toLowerCase();
const freshLeft = (reg, id) => { try { return Math.max(0, FRESH_MS - (Date.now() - Number(localStorage.getItem(freshKey(reg, id)) || 0))); } catch (e) { return 0; } };
// Chargement rapide : le haut du profil (rangs) d'abord, puis 10 parties, puis 20 en arriere-plan.
const profUrl = (reg, id, n, extra = '') => `/api/profile?region=${reg}&id=${encodeURIComponent(id)}&count=${n}${extra}`;
const profHead = {};
// ---- composants joueurs (lot 4) : en-tete, rang, lignes de partie, etiquettes avec bulle d'aide
const P = (n, d = 0) => `${nf(n, d)}${TX('\u00a0%', '%')}`;
// bilan compact : « 12 V » / « 12W »
const VW = TX(' V', 'W'), VL = TX(' D', 'L');
const pctOf = (w, g) => (g ? (w / g) * 100 : 0);
const wrB = (w, g, cls = '') => `<b class="num ${cls} ${wrClass(Math.round(pctOf(w, g) * 10) / 10, g)}">${P(pctOf(w, g))}</b>`;
const wlBar = (w, l) => `<div class="a-wl" style="--w:${w || 0.001};--l:${l || 0.001}" role="img" aria-label="${TX(`${nf(w)} victoires, ${nf(l)} défaites`, `${nf(w)} wins, ${nf(l)} losses`)}"><b>${nf(w)}${VW}</b><i>${nf(l)}${VL}</i></div>`;
const kdaH = (k, d, a) => `<span class="a-kda">${k}<span class="s"> / </span><span class="d">${d}</span><span class="s"> / </span><span class="a">${a}</span></span>`;
const kdaR = (k, d, a) => nf((k + a) / Math.max(1, d), 2);
const profLink = (reg, name, tag) => `/p/${reg}/${idPath(name + '#' + (tag || ''))}`;
const portrait = (id, size = 28) => (id ? `<img class="a-pt" src="${img('champion', id)}" alt="" width="${size}" height="${size}" loading="lazy">` : '');
let TIPN = 0;
// bulle d'aide : un vrai bouton (Tab, toucher) decrit par le texte de la bulle (aria-describedby)
const tipBtn = (label, cls, body) => { const id = `atip${++TIPN}`; return `<button type="button" class="a-chip a-tagb ${cls}" data-tip aria-describedby="${id}">${esc(label)}</button><span class="a-tip" role="tooltip" id="${id}" hidden><b>${esc(label)}</b>${esc(body)}</span>`; };
// image (objet, rune) avec sa bulle : focusable au clavier, touchee sur mobile (meme gestionnaire que tipBtn)
const tipImg = (inner, label) => { if (!label) return inner; const id = `atip${++TIPN}`; return `<span class="a-tipi" tabindex="0" data-tip aria-describedby="${id}">${inner}</span><span class="a-tip" role="tooltip" id="${id}" hidden>${esc(label)}</span>`; };
(function () {
  let cur = null, curB = null, hov = 0;
  const trig = (e) => e.target.closest && e.target.closest('[data-tip]');
  const hide = () => { if (cur) { cur.hidden = true; cur = curB = null; } };
  const show = (b) => {
    const t = document.getElementById(b.getAttribute('aria-describedby'));
    if (!t) return;
    if (cur !== t) hide();
    t.hidden = false; cur = t; curB = b;
    const r = b.getBoundingClientRect(), w = t.offsetWidth, h = t.offsetHeight;
    t.style.left = `${Math.max(8, Math.min(innerWidth - w - 8, r.left))}px`;
    t.style.top = `${r.bottom + 6 + h > innerHeight - 8 ? r.top - h - 6 : r.bottom + 6}px`;
  };
  document.addEventListener('focusin', (e) => { const b = trig(e); if (b) show(b); });
  document.addEventListener('focusout', (e) => { if (trig(e)) hide(); });
  document.addEventListener('pointerover', (e) => { const b = trig(e); clearTimeout(hov); if (b && e.pointerType === 'mouse') hov = setTimeout(() => show(b), 150); });
  document.addEventListener('pointerout', (e) => { if (trig(e) && e.pointerType === 'mouse') { clearTimeout(hov); if (document.activeElement !== trig(e)) hide(); } });
  document.addEventListener('click', (e) => { const b = trig(e); if (b) { e.preventDefault(); show(b); } else if (cur) hide(); });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') hide(); });
  addEventListener('scroll', () => { if (curB) { if (curB.isConnected) show(curB); else hide(); } }, { passive: true });
  addEventListener('atm-nav', hide);
})();

// Etiquettes d'une partie (spec 4.11). Seuils ici seulement ; comparaison au repere du poste, jamais a une moyenne de rang.
const TAG_T = { lead: 700, csUp: 1, csDown: 1.5, kp: 15, visUp: 1.4, visDown: 0.6, early: 3, dmg: 8, solo: 3, long: 38, short: 20, max: 5 };
function matchTags(g, tg) {
  const T = TAG_T, good = [], bad = [], opp = g.opp_name || TX('le vis-à-vis', 'the lane opponent');
  const ref = TX('Repère du poste : ', 'Role target: ');
  if (g.mins < 5) return [];
  if (g.mvp) good.push(['MVP', TX(`Meilleure note de l'équipe gagnante : ${g.score} / 100.`, `Top score on the winning team: ${g.score} / 100.`)]);
  if (g.ace) good.push(['ACE', TX(`Meilleure note de l'équipe perdante : ${g.score} / 100.`, `Top score on the losing team: ${g.score} / 100.`)]);
  if (g.gd15 != null) {
    if (g.gd15 >= T.lead) (g.win ? good : bad).push(g.win ? [TX('Lane gagnée', 'Lane won'), TX(`${sg(g.gd15)} or d'avance sur ${opp} à 15 min.`, `${sg(g.gd15)} gold ahead of ${opp} at 15 min.`)] : [TX('Avance perdue', 'Thrown lead'), TX(`Devant de ${nf(g.gd15)} or à 15 min, partie perdue.`, `${nf(g.gd15)} gold ahead at 15 min, game lost.`)]);
    if (g.gd15 <= -T.lead) (g.win ? good : bad).push(g.win ? [TX('Partie remontée', 'Comeback'), TX(`Derrière de ${nf(-g.gd15)} or à 15 min, partie gagnée.`, `${nf(-g.gd15)} gold behind at 15 min, game won.`)] : [TX('Lane perdue', 'Lane lost'), TX(`${nf(-g.gd15)} or de retard sur ${opp} à 15 min.`, `${nf(-g.gd15)} gold behind ${opp} at 15 min.`)]);
  }
  if (tg && g.pos) {
    if (tg.csm && g.pos !== 'UTILITY') {
      const cs = `${nf(g.csm, 1)} ${TX('sbires par minute', 'CS per minute')}. ${ref}${nf(tg.csm, 1)}.`;
      if (g.csm >= tg.csm + T.csUp) good.push([TX('Bon farm', 'Good farm'), cs]);
      else if (g.csm <= tg.csm - T.csDown) bad.push([TX('Farm faible', 'Low farm'), cs]);
    }
    const kp = `${P(g.kp)} ${TX("des kills de l'équipe", "of the team's kills")}. ${ref}${P(tg.kp)}.`;
    if (g.kp >= tg.kp + T.kp) good.push([TX('Forte participation', 'High kill participation'), kp]);
    else if (g.kp <= tg.kp - T.kp) bad.push([TX('Faible participation', 'Low kill participation'), kp]);
    const vis = `${nf(g.vpm, 2)} ${TX('de score de vision par minute', 'vision score per minute')}. ${ref}${nf(tg.vpm, 2)}.`;
    if (g.vpm >= tg.vpm * T.visUp) good.push([TX('Bonne vision', 'Good vision'), vis]);
    else if (g.vpm <= tg.vpm * T.visDown) bad.push([TX('Peu de vision', 'Low vision'), vis]);
    if (tg.dshare && g.dshare >= tg.dshare + T.dmg) good.push([TX('Gros dégâts', 'Big damage'), `${P(g.dshare)} ${TX("des dégâts de l'équipe", "of the team's damage")}. ${ref}${P(tg.dshare)}.`]);
    if (g.early != null && g.early >= T.early) bad.push([TX('Morts en début de partie', 'Early deaths'), TX(`${g.early} morts avant 14 min. Repère du poste : ${nf(tg.early, 1)} au plus.`, `${g.early} deaths before 14 min. Role target: ${nf(tg.early, 1)} max.`)]);
    else if (g.early === 0 && g.mins >= 20) good.push([TX('Aucune mort tôt', 'No early deaths'), TX('Aucune mort avant 14 min.', 'No deaths before 14 min.')]);
  }
  if (g.solo >= T.solo) good.push([TX('Duelliste', 'Duelist'), TX(`${g.solo} kills en solo.`, `${g.solo} solo kills.`)]);
  // 3 bonnes et 3 mauvaises au plus, alternees pour que les deux sortes restent visibles dans les 5 places
  const G3 = good.slice(0, 3).map((x) => [...x, 'good']), B3 = bad.slice(0, 3).map((x) => [...x, 'bad']), mix = [];
  for (let i = 0; i < 3; i++) { if (G3[i]) mix.push(G3[i]); if (B3[i]) mix.push(B3[i]); }
  const out = mix.slice(0, T.max).sort((a, b) => (a[2] === 'good' ? 0 : 1) - (b[2] === 'good' ? 0 : 1));
  if (out.length < T.max && (g.mins >= T.long || g.mins <= T.short)) out.push([g.mins >= T.long ? TX('Longue partie', 'Long game') : TX('Partie éclair', 'Quick game'), `${Math.round(g.mins)} min.`, '']);
  return out;
}
// controle : ouvrir un profil avec ?selftest dans l'adresse, ou appeler tagsDemo() dans la console
function tagsDemo() {
  const tg = { csm: 8, vpm: 0.7, kp: 52, dshare: 25, early: 0.9 };
  const base = { win: true, mins: 30, csm: 8, kp: 52, vpm: 0.7, dshare: 25, early: 1, solo: 0, gd15: 0, pos: 'BOTTOM', score: 60 };
  const names = (g) => matchTags(Object.assign({}, base, g), tg).map((t) => t[0]).join(',');
  const cases = [
    [{ gd15: 1540, csm: 9.1, opp_name: 'Caitlyn' }, TX('Lane gagnée,Bon farm', 'Lane won,Good farm')],
    [{ win: false, gd15: 900, kp: 30, vpm: 0.3 }, TX('Avance perdue,Faible participation,Peu de vision', 'Thrown lead,Low kill participation,Low vision')],
    [{ gd15: -800, early: 0, solo: 3, mvp: true, mins: 40 }, TX('MVP,Partie remontée,Aucune mort tôt,Longue partie', 'MVP,Comeback,No early deaths,Long game')],
  ];
  const bad = cases.filter(([g, want]) => names(g) !== want).map(([g, want]) => `${want} != ${names(g)}`);
  console.assert(!bad.length, bad.join(' | '));
  return bad.length ? bad : 'ok';
}
if (/[?&]selftest\b/.test(location.search)) console.log('tagsDemo', tagsDemo());

const ROLES5 = ['TOP', 'JUNGLE', 'MIDDLE', 'BOTTOM', 'UTILITY'];
const spellI = (id) => { const k = DDN && DDN.spells[id]; return k ? `<img src="${img('spell', k)}" alt="${esc(SPELL_FR[k] || '')}" width="18" height="18">` : '<i></i>'; };
const runeI = (id) => (id ? `<img src="${img('rune', id)}" alt="${esc((DDN && DDN.runes[id]) || '')}" width="18" height="18">` : '');
const itemI = (id) => (id ? `<img src="${img('item', id)}" alt="${esc((DDN && DDN.items[id]) || '')}" width="22" height="22" loading="lazy">` : '<i></i>');
// une partie de l'historique : resultat sans bande laterale (fond teinte + mot), etiquettes avec bulle
function matchRow(g, d, reg) {
  const rt = (d.report.role_targets || {})[g.pos] || (g.pos ? d.report.targets : null);
  const remake = g.mins < 5;
  const res = remake ? 'Remake' : g.win ? TX('Victoire', 'Victory') : TX('Défaite', 'Defeat');
  const tags = matchTags(g, rt);
  const gd = g.gd15;
  const ps = g.ps && g.ps.length === 10 ? `<ul class="a-m-ps" aria-label="${TX('Joueurs de la partie', 'Players in the game')}">${g.ps.map((p) => `<li class="${p.name === d.name && p.tag === d.tag ? 'me' : ''}">${portrait(p.champ, 16)}${p.name ? `<a href="${profLink(reg, p.name, p.tag)}">${esc(p.name)}</a>` : '<span>?</span>'}</li>`).join('')}</ul>` : '';
  const sc = g.score && !remake ? `<div class="a-m-sc">${scoreRing(g.score, g.mvp ? 'mvp' : '')}${g.mvp ? '<small>MVP</small>' : g.ace ? '<small>ACE</small>' : ''}</div>` : '<div class="a-m-sc"></div>';
  return `<li class="a-m ${remake ? 'rmk' : g.win ? 'win' : 'loss'}" data-q="${qOf(g)}">
    <a class="a-m-go" href="/game/${reg}/${g.id}/${d.puuid}" aria-label="${TX(`${res} avec ${esc(g.champ_name)}, ${g.k} / ${g.d} / ${g.a}, voir le détail`, `${res} as ${esc(g.champ_name)}, ${g.k} / ${g.d} / ${g.a}, see details`)}"></a>
    <div class="a-m-res"><b>${res}</b><span>${esc(QUEUE_FR[g.queue] || TX('Partie', 'Game'))}</span><span class="num">${Math.round(g.mins)} min · ${ago(g.ts)}</span></div>
    <div class="a-m-ch"><span class="a-m-pt">${portrait(g.champ, 40)}<i>${g.level}</i></span><span class="a-m-sp">${spellI(g.spells[0])}${runeI(g.rune) || '<i></i>'}${spellI(g.spells[1])}${runeI(g.sub) || '<i></i>'}</span></div>
    <div class="a-m-k">${kdaH(g.k, g.d, g.a)}<small>${kdaR(g.k, g.d, g.a)} KDA</small></div>
    <div class="a-m-cs"><b class="num">${nf(g.cs)} CS</b><small>${nf(g.csm, 1)}/min · ${P(g.kp)} KP</small></div>
    <div class="a-m-vs">${g.opp && gd != null ? `<span class="a-m-opp">vs ${portrait(g.opp, 20)}<b class="num ${gd > 0 ? 'up' : gd < 0 ? 'down' : ''}">${sg(gd)}</b></span><span class="a-gd" style="--g:${Math.max(-1, Math.min(1, gd / 3000)).toFixed(3)}" aria-hidden="true"></span><small>${TX('or à 15 min', 'gold at 15 min')}</small>` : g.opp ? `<span class="a-m-opp">vs ${portrait(g.opp, 20)}<span>${esc(g.opp_name || '')}</span></span>` : ''}</div>
    <div class="a-m-it" aria-label="${TX('Objets', 'Items')}">${[0, 1, 2, 3, 4, 5, 6].map((i) => itemI(g.items[i])).join('')}</div>
    ${ps}${sc}
    ${tags.length ? `<div class="a-m-tags">${tags.map(([l, t, c]) => tipBtn(l, c, t)).join('')}</div>` : ''}
  </li>`;
}

function profHeader(d, reg, id, sub, full) {
  return `<header class="a-ph">
    <div class="a-ph-av"><img src="${img('profileicon', d.icon)}" alt="" width="64" height="64"><span class="num">${nf(d.level)}</span></div>
    <div class="a-ph-id"><h1 tabindex="-1">${esc(d.name)} <small>#${esc(d.tag)}</small></h1><p>${sub}</p></div>
    <div class="a-ph-act">${full ? `<button class="a-btn" id="fresh" type="button">${TX('Actualiser', 'Update')}</button>` : ''}<a class="a-btn" href="/live/${reg}/${idPath(id)}">${TX('Partie en direct', 'Live game')}</a><a class="a-btn" href="/duel/${reg}/${idPath(id)}">${TX('Comparer', 'Compare')}</a>${full ? `<button class="a-btn primary" id="share" type="button">${TX('Copier le lien', 'Copy link')}</button>` : ''}</div>
  </header>`;
}
const QNAME = { 'Solo/Duo': 'Solo/Duo', Flex: 'Flex' };
// ---- colonne du profil (reference DPM, capture 182) : carte du classement avec courbe des LP relevees, autres files,
// onglets de file, performance par champion. Rien d'invente : courbe, ecarts et pic viennent des releves (d.lph).
const WR_MIN_PERSONAL = 5; // moins de parties : winrate personnel en gris
const wrP = (w, g) => `<b class="num ${g >= WR_MIN_PERSONAL ? wrClass(Math.round(pctOf(w, g) * 10) / 10, Math.max(g, WR_MIN || 0)) : 'a-wrn'}">${P(pctOf(w, g), 1)}</b>`;
const TIER_ORDER = ['IRON', 'BRONZE', 'SILVER', 'GOLD', 'PLATINUM', 'EMERALD', 'DIAMOND', 'MASTER', 'GRANDMASTER', 'CHALLENGER'];
const DIV_I = { IV: 0, III: 1, II: 2, I: 3 };
// LP sur une seule echelle : 400 par palier, 100 par division ; Maitre et plus a partir de 2 800
const lpAbs = (t, dv, lp) => (apex(t) ? 2800 + lp : TIER_ORDER.indexOf(t) * 400 + (DIV_I[dv] || 0) * 100 + lp);
const rankTxt2 = (t, dv, lp) => `${esc(TIER[t] || t)}${apex(t) ? '' : ' ' + esc(dv)} · ${nf(lp)} LP`;
const QT = EN ? { 'Solo/Duo': 'Ranked Solo/Duo', Flex: 'Ranked Flex' } : { 'Solo/Duo': 'Classé solo', Flex: 'Classé flex' };
function lpSeries(lph, queue) {
  return (lph || []).filter((x) => x[1] === queue && TIER_ORDER.includes(x[2])).map((x) => ({ ts: x[0], t: x[2], d: x[3], lp: x[4], v: lpAbs(x[2], x[3], x[4]) }));
}
// ecart des LP depuis N jours : seulement si un releve date d'au moins N jours (sinon rien)
function lpDelta(pts, days) {
  if (pts.length < 2) return null;
  const cut = pts[pts.length - 1].ts - days * 86400;
  const old = pts.filter((p) => p.ts <= cut).pop();
  return old ? pts[pts.length - 1].v - old.v : null;
}
function lpGraph(pts) {
  if (pts.length < 2) return `<p class="a-lpg-empty">${TX('Historique en cours de constitution : la courbe se remplit à chaque consultation du profil.', 'LP history is still building: the graph fills in each time this profile is viewed.')}</p>`;
  const W = 300, H = 120, t0 = pts[0].ts, t1 = pts[pts.length - 1].ts || t0 + 1;
  let lo = Math.min(...pts.map((p) => p.v)), hi = Math.max(...pts.map((p) => p.v));
  if (hi - lo < 100) { const m = (hi + lo) / 2; lo = m - 50; hi = m + 50; }
  const pad = (hi - lo) * 0.12; lo -= pad; hi += pad;
  const X = (ts) => 28 + ((ts - t0) / Math.max(1, t1 - t0)) * (W - 32), Y = (v) => 8 + (1 - (v - lo) / (hi - lo)) * (H - 16);
  const xy = pts.map((p) => `${X(p.ts).toFixed(1)},${Y(p.v).toFixed(1)}`);
  // lignes des paliers dans la plage (tous les 400 LP sous Maitre), embleme du palier a gauche
  const lines = [];
  for (let b = Math.ceil(lo / 400) * 400; b <= Math.min(hi, 2800); b += 400) {
    const tier = TIER_ORDER[b / 400] || 'MASTER';
    lines.push(`<line x1="28" x2="${W - 4}" y1="${Y(b).toFixed(1)}" y2="${Y(b).toFixed(1)}"/><image href="/ranks/mini/${tier}.svg" x="2" y="${(Y(b) - 9).toFixed(1)}" width="20" height="18"/>`);
  }
  const last = pts[pts.length - 1];
  const from = new Date(t0 * 1000).toLocaleDateString(LOC, { day: 'numeric', month: 'short' });
  return `<figure class="a-lpg"><svg viewBox="0 0 ${W} ${H}" role="img" aria-label="${TX(`LP relevées depuis le ${from} : ${rankTxt2(pts[0].t, pts[0].d, pts[0].lp)} puis ${rankTxt2(last.t, last.d, last.lp)}`, `LP tracked since ${from}: ${rankTxt2(pts[0].t, pts[0].d, pts[0].lp)}, then ${rankTxt2(last.t, last.d, last.lp)}`)}">
    <defs><linearGradient id="lpgf" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--c-pick)" stop-opacity="0.28"/><stop offset="1" stop-color="var(--c-pick)" stop-opacity="0"/></linearGradient></defs>
    <g class="a-lpg-t">${lines.join('')}</g>
    <polygon class="a-lpg-f" points="${xy[0].split(',')[0]},${H} ${xy.join(' ')} ${X(last.ts).toFixed(1)},${H}" fill="url(#lpgf)"/>
    <polyline class="a-lpg-l" points="${xy.join(' ')}"/><circle class="a-lpg-p" cx="${X(last.ts).toFixed(1)}" cy="${Y(last.v).toFixed(1)}" r="3.5"/></svg>
    <figcaption>${TX(`${pts.length} relevés depuis le ${from}`, `${pts.length} snapshots since ${from}`)}</figcaption></figure>`;
}
function rankPanel(ranks, lph, d) {
  if (!ranks.length) return `<section class="a-panel a-rkp"><header class="a-panel-h"><h2 class="a-panel-t">${TX('Non classé cette saison', 'Unranked this season')}</h2></header></section>`;
  const card = (x, on) => {
    const pts = lpSeries(lph, x.queue);
    const d30 = lpDelta(pts, 30), d7 = lpDelta(pts, 7);
    const chip = (lab, v) => (v == null ? '' : `<span class="a-lpd"><small>${lab}</small><b class="num ${v > 0 ? 'up' : v < 0 ? 'down' : ''}">${v > 0 ? '▲' : v < 0 ? '▼' : ''} ${sg(v)} <i>LP</i></b></span>`);
    const peak = pts.length ? pts.reduce((a, b) => (b.v > a.v ? b : a)) : null;
    return `<div class="a-rkc2" data-q="${esc(x.queue)}"${on ? '' : ' hidden'}>
      <h2 class="a-rkp-t">${esc(QT[x.queue] || x.queue)}</h2>
      <div class="a-rkp-id"><img src="/ranks/${x.tier}.png" alt="" width="64" height="64"><div><b class="a-rkp-r">${rankTxt2(x.tier, x.div, x.lp).replace(' · ', ' – ')}</b><small class="num">${nf(x.w)}${VW} – ${nf(x.l)}${VL} (${P(pctOf(x.w, x.w + x.l))})</small></div></div>
      ${apex(x.tier) && x.queue === 'Solo/Duo' ? '<p class="a-rkp-lad" data-ladpos hidden></p>' : ''}
      ${d30 != null || d7 != null ? `<div class="a-lpds">${chip(TX('30 derniers jours', 'Last 30 days'), d30)}${chip(TX('7 derniers jours', 'Last 7 days'), d7)}</div>` : ''}
      ${lpGraph(pts)}
      ${peak && pts.length >= 2 ? `<p class="a-rkp-pk"><span>${TX('Pic observé', 'Peak seen')}</span><b><img src="/ranks/mini/${peak.t}.svg" alt="" width="20" height="18">${rankTxt2(peak.t, peak.d, peak.lp).replace(' · ', ' – ')}</b></p>` : ''}
    </div>`;
  };
  const rows = ranks.length > 1 ? `<ul class="a-rkp-o">${ranks.map((x, i) => `<li${i ? '' : ' hidden'} data-q="${esc(x.queue)}"><button type="button" data-rq="${esc(x.queue)}"><span>${esc(QT[x.queue] || x.queue)}</span><b><img src="/ranks/mini/${x.tier}.svg" alt="" width="20" height="18">${rankTxt2(x.tier, x.div, x.lp).replace(' · ', ' – ')}</b><i aria-hidden="true">›</i></button></li>`).join('')}</ul>` : '';
  return `<section class="a-panel a-rkp" aria-label="${TX('Classement', 'Rank')}">${ranks.map((x, i) => card(x, !i)).join('')}${rows}</section>`;
}
function segWire(root, attr, onPick) {
  root.querySelectorAll(`[${attr}]`).forEach((b) => b.addEventListener('click', () => {
    b.parentElement.querySelectorAll('button').forEach((x) => x.setAttribute('aria-pressed', x === b ? 'true' : 'false'));
    onPick(b.getAttribute(attr));
  }));
}
function rankWire(root, d) {
  root.querySelectorAll('[data-rq]').forEach((b) => b.addEventListener('click', () => {
    const q = b.dataset.rq;
    root.querySelectorAll('.a-rkc2').forEach((c) => { c.hidden = c.dataset.q !== q; });
    root.querySelectorAll('.a-rkp-o li').forEach((li) => { li.hidden = li.dataset.q === q; });
  }));
  // place au classement : seulement si le joueur est dans la liste Maitre et plus que nous tenons (Solo/Duo)
  const lp = root.querySelector('[data-ladpos]');
  if (!lp || !d) return;
  api(`/api/ladder?region=${encodeURIComponent(d.region)}&queue=solo`).then((l) => {
    const i = (l.rows || []).findIndex((r) => r.name === d.name && r.tag === d.tag);
    if (i < 0 || !lp.isConnected) return;
    lp.innerHTML = TX(`<span>Rang au classement</span><b class="num">${nf(i + 1)}<sup>e</sup></b>`, `<span>Ladder rank</span><b class="num">#${nf(i + 1)}</b>`);
    lp.hidden = false;
  }).catch(() => {});
}
// champions joues, calcules sur toutes les parties chargees (par file si les deux existent)
function mainsList(games, q) {
  const by = {};
  games.filter((g) => g.mins >= 5 && (!q || qOf(g) === q)).forEach((g) => {
    const c = (by[g.champ] = by[g.champ] || { champ: g.champ, name: g.champ_name, g: 0, w: 0, k: 0, d: 0, a: 0, cs: 0 });
    c.g++; c.w += g.win ? 1 : 0; c.k += g.k; c.d += g.d; c.a += g.a; c.cs += g.csm;
  });
  return Object.values(by).sort((a, b) => b.g - a.g || b.w - a.w);
}
const mainsRows = (list) => list.slice(0, 6).map((c) => `<li>${portrait(c.champ, 40)}<span class="a-perf-n"><b>${esc(c.name)}</b><small>${kdaR(c.k, c.d, c.a)} KDA · ${nf(c.cs / c.g, 1)} CS/m</small></span><span class="a-perf-v">${wrP(c.w, c.g)}<small class="num">${c.w}${VW} – ${c.g - c.w}${VL}</small></span></li>`).join('');
// sous-titre de la performance par champion : « sur les 3 dernières parties en Flex »
const mainsSub = (n, q) => (EN ? `last ${n} game${n !== 1 ? 's' : ''}${q ? ' in ' + q : ''}` : `sur les ${n} dernière${n > 1 ? 's' : ''} partie${n > 1 ? 's' : ''}${q ? ' en ' + q : ''}`);
function mainsPanel(d, base) {
  const all = mainsList(d.games), n = d.games.filter((g) => g.mins >= 5).length;
  return `<section class="a-panel a-perfp" aria-labelledby="p-mains"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-mains">${TX('Performance par champion', 'Performance by champion')}</h2><p class="a-panel-s" data-mains-s>${EN ? mainsSub(n, '') :`sur les ${plur(n, 'dernière partie').replace('dernière parties', 'dernières parties')}`}</p></div></header>
    <ul class="a-perf" data-mains>${mainsRows(all)}</ul>
    <footer class="a-panel-f"><a href="${base}/champions">${TX('Analyse détaillée', 'Full breakdown')} <span aria-hidden="true">›</span></a></footer></section>`;
}
// onglets de file (Toutes, Solo, Flex, ARAM, Arena) : seulement les files presentes dans les parties chargees
const QTAB = [['', TX('Toutes', 'All')],['Solo/Duo', 'Solo'], ['Flex', 'Flex'], ['ARAM', 'ARAM'], ['Arena', 'Arena']];
const qOf = (g) => { const q = QUEUE_FR[g.queue] || ''; return q.startsWith('Arena') ? 'Arena' : q; };
function queueTabs(games) {
  const has = new Set(games.map(qOf));
  // les cinq onglets toujours la (comme la reference) ; une file sans partie chargee est grisee et inactive
  return `<div class="a-seg a-qtabs" role="group" aria-label="${TX('File des parties', 'Queue')}">${QTAB.map(([q, t], i) => `<button type="button" data-pq="${q}" aria-pressed="${i ? 'false' : 'true'}"${!q || has.has(q) ? '' : ` disabled title="${TX('Aucune partie de cette file parmi les parties chargées', 'No games from this queue among the loaded games')}"`}>${t}</button>`).join('')}</div>`;
}
function rolesPanel(games) {
  const by = {}, n = games.filter((g) => g.pos).length;
  if (!n) return '';
  games.filter((g) => g.pos).forEach((g) => { const r = (by[g.pos] = by[g.pos] || { g: 0, w: 0 }); r.g++; r.w += g.win ? 1 : 0; });
  const order = ROLES5.slice().sort((a, b) => ((by[b] || {}).g || 0) - ((by[a] || {}).g || 0));
  return `<section class="a-panel" aria-labelledby="p-roles"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-roles">${TX('Postes joués', 'Roles played')}</h2><p class="a-panel-s">${plur(n, 'partie')} ${TX('sur la Faille', "on Summoner's Rift")}</p></div></header>
    <div class="a-panel-b"><div class="a-share" aria-hidden="true">${order.filter((r) => by[r]).map((r, i) => `<i style="flex:${by[r].g};opacity:${1 - i * 0.16}"></i>`).join('')}</div>
    <table class="a-tbl a-roles"><caption>${TX('Parties et victoires par poste', 'Games and win rate by role')}</caption><thead><tr><th scope="col">${TX('Poste', 'Role')}</th><th scope="col" class="n">${TX('Parties', 'Games')}</th><th scope="col" class="n">${TX('Part', 'Share')}</th><th scope="col" class="n">${TX('Victoires', 'Win rate')}</th></tr></thead><tbody>
    ${order.map((r) => { const x = by[r] || { g: 0, w: 0 }; return `<tr><th scope="row">${roleIcon(r)} ${ROLE_FR[r]}</th><td class="n">${x.g}</td><td class="n">${P(pctOf(x.g, n))}</td><td class="n">${x.g ? wrB(x.w, x.g) : ''}</td></tr>`; }).join('')}
    </tbody></table></div></section>`;
}
// habitudes : ce que disent l'ordre et la duree des parties (une ligne n'apparait qu'a partir de 5 parties)
const SESSION_GAP = 45 * 60000;
function habitsPanel(d) {
  const ch = d.games.filter((g) => g.mins >= 5).slice().sort((a, b) => a.ts - b.ts);
  const after = (w) => ch.filter((g, i) => i && ch[i - 1].win === w);
  const gapOk = (i) => i && ch[i].ts - (ch[i - 1].ts + ch[i - 1].mins * 60000) < SESSION_GAP;
  let sessions = ch.length ? 1 : 0; ch.forEach((g, i) => { if (i && !gapOk(i)) sessions++; });
  const s = d.report.stats;
  const rows = [
    [TX('Après une victoire', 'After a win'), after(true)], [TX('Après une défaite', 'After a loss'), after(false)],
    [TX('2e partie et plus d\'une session', '2nd+ game of a session'), ch.filter((g, i) => gapOk(i))],
    [TX('Parties de moins de 25 min', 'Games under 25 min'), ch.filter((g) => g.mins < 25)], [TX('Parties de 30 min et plus', 'Games of 30+ min'), ch.filter((g) => g.mins >= 30)],
    [TX('Côté bleu', 'Blue side'), ch.filter((g) => g.team === 100)], [TX('Côté rouge', 'Red side'), ch.filter((g) => g.team === 200)],
  ].map(([l, list]) => [l, list.filter((g) => g.win).length, list.length]);
  if (s.n_ahead) rows.push([TX('Devant à 15 min', 'Ahead at 15 min'), Math.round((s.wr_ahead / 100) * s.n_ahead), s.n_ahead]);
  if (s.n_behind) rows.push([TX('Derrière à 15 min', 'Behind at 15 min'), Math.round((s.wr_behind / 100) * s.n_behind), s.n_behind]);
  const ok = rows.filter((r) => r[2] >= 5);
  if (ok.length < 3) return '';
  return `<section class="a-panel" aria-labelledby="p-hab"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-hab">${TX('Victoires selon le contexte', 'Win rate by situation')}</h2><p class="a-panel-s">${plur(ch.length, 'partie')} · ${nf(ch.length / Math.max(1, sessions), 1)} ${TX('parties par session (pause de moins de 45 min)', 'games per session (breaks under 45 min)')}</p></div></header>
    <div class="a-panel-b"><table class="a-tbl a-hab"><caption>${TX('Taux de victoire selon le contexte', 'Win rate by situation')}</caption><thead><tr><th scope="col">${TX('Contexte', 'Situation')}</th><th scope="col" class="n">${TX('Victoires', 'Win rate')}</th><th scope="col" class="n">${TX('Parties', 'Games')}</th></tr></thead><tbody>
    ${ok.map(([l, w, n]) => { const v = pctOf(w, n); return `<tr><th scope="row">${l}</th><td class="n"><span class="a-cell ${wrClass(Math.round(v * 10) / 10, n)}">${wrB(w, n)}<i class="a-bar a-div" style="--d:${(v - 50).toFixed(1)}" aria-hidden="true"></i></span></td><td class="n">${n}</td></tr>`; }).join('')}
    </tbody></table></div></section>`;
}
function masteryPanel(d, reg) {
  const m = (d.mastery || []).slice(0, 5), duo = d.duo || [];
  return (m.length ? `<section class="a-panel" aria-labelledby="p-mast"><header class="a-panel-h"><h2 class="a-panel-t" id="p-mast">${TX('Maîtrise', 'Mastery')}</h2></header><div class="a-panel-b"><ul class="a-list">${m.map((x) => `<li>${portrait(x.champ, 28)}<b>${esc(x.name || '?')}</b><span class="num">${nf(x.points)}</span><small>${TX('niv.', 'lvl')} ${nf(x.level)}</small></li>`).join('')}</ul></div></section>` : '')
    + (duo.length ? `<section class="a-panel" aria-labelledby="p-duo"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-duo">${TX('Joue souvent avec', 'Often plays with')}</h2><p class="a-panel-s">${TX('dans la même équipe, au moins 2 parties', 'same team, at least 2 games')}</p></div></header><div class="a-panel-b"><ul class="a-list">${duo.map((p) => `<li><a href="${profLink(reg, p.name, p.tag)}"><b>${esc(p.name)}</b> <small>#${esc(p.tag)}</small></a><span class="num">${plur(p.g, 'partie')}</span><small>${p.w}${VW}</small></li>`).join('')}</ul></div></section>` : '');
}
function verdictPanel(d) {
  const r = d.report, s = r.stats, tg = r.targets;
  const tile = (lab, val, ref, cls = '') => `<li><small>${lab}</small><b class="num ${cls}">${val}</b>${ref ? `<span>${ref}</span>` : ''}</li>`;
  const up = (v) => (v == null ? '' : v > 0 ? 'up' : v < 0 ? 'down' : '');
  const vs = TX('face au vis-à-vis', 'vs lane opponent'), rp = TX('repère : ', 'target: ');
  const tiles = [
    s.gd15 != null ? tile(TX('Or à 15 min', 'Gold at 15 min'), sg(s.gd15), vs, up(s.gd15)) : '',
    s.csd10 != null && r.role !== 'UTILITY' ? tile(TX('Sbires à 10 min', 'CS at 10 min'), sg(s.csd10, 1), vs, up(s.csd10)) : '',
    s.early != null ? tile(TX('Morts avant 14 min', 'Deaths before 14 min'), nf(s.early, 1), `${rp}${nf(tg.early, 1)} ${TX('au plus', 'max')}`, s.early > tg.early ? 'down' : '') : '',
    tile(TX('Vision par minute', 'Vision per minute'), nf(s.vpm, 2), `${rp}${nf(tg.vpm, 2)}`, s.vpm < tg.vpm * 0.8 ? 'down' : ''),
    tile(TX('Participation', 'Kill participation'), P(s.kp), `${rp}${P(tg.kp)}`, s.kp < tg.kp - 8 ? 'down' : ''),
    tile(TX('KDA moyen', 'Average KDA'), nf(s.kda, 2), `${nf(s.k, 1)} / ${nf(s.d, 1)} / ${nf(s.a, 1)}`),
  ].join('');
  const form = (r.form || []).slice().reverse();
  const fw = form.filter(Boolean).length;
  return `<section class="a-panel a-verdict" aria-labelledby="p-verdict"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-verdict">${esc(r.verdict)}</h2><p class="a-panel-s">${nf(s.n)} ${TX('parties classées analysées', 'ranked games analyzed')}${r.role ? TX(' · poste principal : ', ' · main role: ') + esc(r.role_fr) : ''}</p></div>
    ${form.length >= 3 ? `<div class="a-form" role="img" aria-label="${TX(`${fw} V ${form.length - fw} D sur les ${form.length} dernières, la plus récente à droite`, `${fw}W ${form.length - fw}L in the last ${form.length}, most recent on the right`)}">${form.map((w) => `<i class="${w ? 'w' : 'l'}"></i>`).join('')}</div>` : ''}</header>
    <div class="a-panel-b"><p class="a-verdict-s">${esc(r.verdict_sub)}</p><ul class="a-ptiles">${tiles}</ul></div></section>`;
}
function fixPanel(d) {
  const r = d.report, s = r.stats, tg = r.targets;
  if (!r.weak.length && !r.strong.length) return '';
  const item = (n, i) => `<li><span class="a-fix-n num">${i + 1}</span><div><b>${esc(n.title)}</b><p>${esc(n.fact)}</p>${n.tip ? `<p class="a-fix-tip">${esc(n.tip)}</p>` : ''}</div></li>`;
  const bench = [
    tg.csm && r.role !== 'UTILITY' ? [TX('Sbires par minute', 'CS per minute'), nf(s.csm, 1), nf(tg.csm, 1), s.csm >= tg.csm] : null,
    [TX('Vision par minute', 'Vision per minute'), nf(s.vpm, 2), nf(tg.vpm, 2), s.vpm >= tg.vpm],
    [TX('Participation aux kills', 'Kill participation'), P(s.kp), P(tg.kp), s.kp >= tg.kp],
    tg.dshare ? [TX('Part des dégâts', 'Damage share'), P(s.dshare), P(tg.dshare), s.dshare >= tg.dshare] : null,
    s.early != null ? [TX('Morts avant 14 min', 'Deaths before 14 min'), nf(s.early, 1), `${nf(tg.early, 1)} ${TX('au plus', 'max')}`, s.early <= tg.early] : null,
  ].filter(Boolean);
  return `<section class="a-panel" aria-labelledby="p-fix"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-fix">${TX('À corriger en premier', 'Fix these first')}</h2><p class="a-panel-s">${TX(`comparé aux repères du poste ${esc(r.role_fr || '')}`, `compared with ${esc(r.role_fr || '')} targets`)}</p></div></header>
    <div class="a-panel-b a-fix">
      <div>${r.weak.length ? `<ol class="a-fix-l">${r.weak.map(item).join('')}</ol>` : ''}
        ${r.strong.length ? `<h3 class="a-fix-h">${TX('Ce qui marche', 'What works')}</h3><ul class="a-fix-l good">${r.strong.map((n) => `<li><span class="a-fix-n">+</span><div><b>${esc(n.title)}</b><p>${esc(n.fact)}</p></div></li>`).join('')}</ul>` : ''}</div>
      <table class="a-tbl a-bench"><caption>${TX('Chiffres face aux repères du poste', 'Stats vs role targets')}</caption><thead><tr><th scope="col">Stat</th><th scope="col" class="n">${TX('Joueur', 'Player')}</th><th scope="col" class="n">${TX('Repère', 'Target')}</th></tr></thead><tbody>
        ${bench.map(([l, v, t, ok]) => `<tr><th scope="row">${l}</th><td class="n"><b class="${ok ? 'up' : 'down'}">${v}</b></td><td class="n">${t}</td></tr>`).join('')}</tbody></table>
    </div></section>`;
}
function gamesPanel(d, reg) {
  return `<section class="a-panel" aria-labelledby="p-games"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-games">${TX('Dernières parties', 'Recent games')}</h2><p class="a-panel-s">${plur(d.games.length, 'partie')}${d.pending ? ` · ${nf(d.pending)} ${TX('en chargement', 'loading')}` : ''}</p></div></header>
    <ol class="a-matches">${d.games.map((g) => matchRow(g, d, reg)).join('')}</ol>
    ${d.pending ? `<div class="a-skel">${'<div class="a-skel-row"></div>'.repeat(Math.min(4, d.pending))}</div>` : ''}
    ${d.more ? `<footer class="a-panel-f"><button class="a-btn" id="more" type="button">${TX(`Analyser ${Math.min(60, d.count + 20)} parties`, `Analyze ${Math.min(60, d.count + 20)} games`)}</button></footer>` : ''}</section>`;
}

function profileHead(reg, id, h) {
  view.innerHTML = `${profHeader(h, reg, id, `${REG[h.region] || h.region} · ${TX('analyse des parties…', 'analyzing games…')}`, false)}
    <div class="a-pgrid"><aside class="a-pside">${rankPanel(h.ranks, h.lph, h)}</aside><div class="a-pmain">${skelPanel(TX('Dernières parties', 'Recent games'), TX('Lecture des dernières parties classées…', 'Reading recent ranked games…'), 6)}</div></div>`;
  rankWire(view);
}
const profAuto = {};
// cle Riot saturee avant le premier chargement : compte a rebours, puis nouvel essai
function profileWait(reg, id, tab, count, fresh, secs) {
  const my = NAV, at = location.pathname, end = Date.now() + secs * 1000;
  profileWait.until = end;
  // limite de Riot : le compte a rebours change en place (sans annonce chaque seconde), nouvel essai a zero
  view.innerHTML = `<section class="a-panel a-msg"><header class="a-panel-h"><h2 class="a-panel-t">${esc(id.split('#')[0])}</h2></header><div class="a-panel-b"><p>${TX('Riot limite les requêtes. Actualisation dans', 'Riot is rate limiting requests. Refreshing in')} <span class="a-count">${secs}</span> s.</p><p class="sr-only" role="status">${TX(`Riot limite les requêtes, nouvel essai dans ${secs} secondes.`, `Riot is rate limiting requests, retrying in ${secs} seconds.`)}</p></div></section>`;
  const n = view.querySelector('.a-count');
  const tick = () => {
    if (my !== NAV || location.pathname !== at) return;
    const left = Math.ceil((end - Date.now()) / 1000);
    if (left <= 0) { profile(reg, id, tab, count, fresh); return; }
    n.textContent = left;
    setTimeout(tick, 1000);
  };
  tick();
}
function profilePrefetch(reg, id) {
  const k = `${reg}|${id}|10`;
  if (cache[k] || cache[`${reg}|${id}|20`] || profHead[k]) return;
  profHead[k] = fetch(profUrl(reg, id, 10, '&head=1')).then((r) => r.json()).catch(() => null);
  fetch(profUrl(reg, id, 10)).then((r) => r.json()).then((j) => { if (j && !j.error) cache[k] = j; }).catch(() => {});
}
async function profile(reg, id, tab, count, fresh) {
  const my0 = NAV;
  const quick = !count && !fresh;
  const key = `${reg}|${id}|${count || 20}`;
  let d = fresh ? null : (cache[key] || (quick ? cache[`${reg}|${id}|10`] : null));
  if (!d) {
    loading(id.split('#')[0], fresh ? TX('Recherche des nouvelles parties…', 'Looking for new games…') : TX('Chargement du profil…', 'Loading profile…'));
    try {
      if (quick) {
        const k10 = `${reg}|${id}|10`;
        const full = api(profUrl(reg, id, 10));
        const head = profHead[k10] || api(profUrl(reg, id, 10, '&head=1')).catch(() => null);
        const my = NAV;
        head.then((h) => { if (h && !h.error && !cache[k10] && my === NAV && Date.now() > (profileWait.until || 0)) profileHead(reg, id, h); });
        d = cache[k10] = await full;
      } else {
        d = cache[key] = await api(`/api/profile?region=${reg}&id=${encodeURIComponent(id)}${count ? '&count=' + count : ''}${fresh ? '&fresh=1' : ''}`);
      }
    } catch (e) { if (e.retry) { profileWait(reg, id, tab, count, fresh, e.retry); return; } problem(TX('Profil indisponible', 'Profile unavailable'), e.message); return; }
  }
  // 10 parties affichees : les 20 arrivent en arriere-plan, la page se met a jour sans bouger
  if (quick && d.count < 20 && d.more) {
    const my = NAV, at = location.pathname;
    api(profUrl(reg, id, 20)).then((d2) => {
      cache[key] = d2;
      if (my !== NAV || location.pathname !== at) return;
      const y = scrollY;
      profile(reg, id, tab);
      requestAnimationFrame(() => scrollTo(0, y));
    }).catch(() => {});
  }
  const solo0 = d.ranks.find((r) => r.queue === 'Solo/Duo');
  addRecent({ name: d.name, tag: d.tag, region: d.region, icon: d.icon, tier: solo0 ? solo0.tier : '', div: solo0 ? solo0.div : '' });
  const base = `/p/${reg}/${idPath(id)}`;
  const solo = d.ranks.find((r) => r.queue === 'Solo/Duo');
  const r = d.report;
  const tabs = [['bilan', TX('Bilan', 'Overview')], ['champions', 'Champions'], ['matchups', TX('Adversaires', 'Opponents')], ['wrapped', 'Wrapped']];
  if (!tabs.some((x) => x[0] === tab)) tab = 'bilan';
  await ddNames();
  if (my0 !== NAV) return;
  const sub = `${REG[d.region] || d.region}${r.role ? ' · ' + esc(r.role_fr) : ''} · ${plur(d.games.length, 'partie')} ${TX(`analysée${d.games.length > 1 ? 's' : ''}`, 'analyzed')}${d.views ? ` · ${plur(d.views, 'vue')}` : ''}`;
  view.innerHTML = `${profHeader(d, reg, id, sub, true)}
    <nav class="a-tabs a-ptabs" aria-label="${TX('Sections du profil', 'Profile sections')}">${tabs.map(([k, l]) => `<a href="${base}/${k}"${k === tab ? ' aria-current="page"' : ''}>${l}</a>`).join('')}</nav>
    <div id="tab"></div>`;
  // banniere d'origine : l'image du champion le plus joue des parties chargees, estompee derriere l'en-tete
  const cnt = {};
  d.games.forEach((g) => { cnt[g.champ] = (cnt[g.champ] || 0) + 1; });
  const topC = Object.keys(cnt).sort((a, b) => cnt[b] - cnt[a])[0];
  if (topC) banner($('.a-ph'), topC);
  const fb = $('#fresh');
  let retryAt = d.retry ? Date.now() + d.retry * 1000 : 0;
  const tickFresh = () => {
    if (!fb.isConnected) return;
    const wait = Math.max(0, retryAt - Date.now());
    const left = Math.max(wait, freshLeft(reg, id));
    fb.disabled = left > 0;
    fb.textContent = wait > 0 ? TX(`Actualisation dans ${Math.ceil(wait / 1000)} s`, `Refreshing in ${Math.ceil(wait / 1000)} s`) : left > 0 ? TX(`Actualiser (${Math.ceil(left / 1000)} s)`, `Update (${Math.ceil(left / 1000)} s)`) : TX('Actualiser', 'Update');
    clearTimeout(fb.t);
    if (left > 0) fb.t = setTimeout(tickFresh, 1000);
  };
  tickFresh();
  // page ouverte : nouvelles parties cherchees toutes les minutes (en pause quand l'onglet est cache)
  clearTimeout(profAuto.t);
  const my = NAV, at = location.pathname, stamp = (x) => `${(x.ids || []).join()}|${JSON.stringify(x.ranks)}|${(x.games || []).length}|${x.pending || 0}`;
  const poll = async () => {
    if (my !== NAV || location.pathname !== at || !fb.isConnected) return;
    if (document.hidden) { document.addEventListener('visibilitychange', poll, { once: true }); return; }
    let j = null;
    try { j = await fetch(profUrl(reg, id, d.count, d.pending ? '' : '&fresh=1')).then((r) => r.json()); } catch (e) { /* hors ligne : nouvel essai plus tard */ }
    if (my !== NAV || location.pathname !== at || !fb.isConnected) return;
    if (j && j.retry) { retryAt = Date.now() + j.retry * 1000; tickFresh(); }
    if (j && !j.error && j.games && stamp(j) !== stamp(d)) {
      cache[`${reg}|${id}|${j.count}`] = j;
      const y = scrollY;
      profile(reg, id, tab, count);
      requestAnimationFrame(() => scrollTo(0, y));
      return;
    }
    profAuto.t = setTimeout(poll, j && j.pending ? 4000 : j && j.retry ? Math.max(5, j.retry) * 1000 : 60000);
  };
  // parties encore en route (premier affichage) : elles arrivent toutes les 2 s
  profAuto.t = setTimeout(poll, d.pending ? 4000 : 60000);
  fb.addEventListener('click', () => {
    if (freshLeft(reg, id) > 0) return;
    try { localStorage.setItem(freshKey(reg, id), String(Date.now())); } catch (e) { /* ignore */ }
    Object.keys(cache).filter((k) => k.startsWith(`${reg}|${id}|`)).forEach((k) => delete cache[k]);
    profile(reg, id, tab, count, true);
  });
  $('#share').addEventListener('click', async (e) => { try { await navigator.clipboard.writeText(location.href); e.target.textContent = TX('Lien copié', 'Link copied'); } catch (err) { e.target.textContent = location.href; } });
  const t = $('#tab');
  if (!d.games.length) {
    t.innerHTML = `<div class="a-pgrid"><aside class="a-pside">${rankPanel(d.ranks, d.lph, d)}</aside><div class="a-pmain">${d.pending ? skelPanel(TX('Dernières parties', 'Recent games'), TX('Lecture des dernières parties classées…', 'Reading recent ranked games…'), 6) : `<section class="a-panel a-msg"><header class="a-panel-h"><h2 class="a-panel-t">${TX('Aucune partie classée récente', 'No recent ranked games')}</h2></header><div class="a-panel-b"><p>${TX('Le bilan se calcule sur les parties classées Solo/Duo et Flex. Les autres modes ne sont pas analysés.', "The overview only uses Ranked Solo/Duo and Flex games. Other modes aren't analyzed.")}</p></div></section>`}</div></div>`;
    rankWire(t); return;
  }
  ({ bilan: tabBilan, matchups: tabMatchups, champions: tabChamps, wrapped: tabWrapped }[tab] || tabBilan)(t, d, reg, id, solo);
  const m = $('#more');
  if (m) m.addEventListener('click', () => profile(reg, id, tab, Math.min(60, d.count + 20)));
}

// Bilan : colonne de gauche (rang, champions, postes, contexte), colonne principale (verdict, historique, corrections)
function tabBilan(t, d, reg) {
  const base = (location.pathname.match(/^(\/fr)?\/p\/[^/]+\/[^/]+\/[^/]+/) || [''])[0];
  t.innerHTML = `<div class="a-pgrid">
    <aside class="a-pside">${rankPanel(d.ranks, d.lph, d)}${queueTabs(d.games)}${mainsPanel(d, base)}${rolesPanel(d.games)}${habitsPanel(d)}${masteryPanel(d, reg)}</aside>
    <div class="a-pmain">${verdictPanel(d)}${gamesPanel(d, reg)}${fixPanel(d)}</div></div>`;
  rankWire(t, d);
  // file choisie : l'historique et la performance par champion ne gardent que ses parties
  segWire(t, 'data-pq', (q) => {
    const sel = d.games.filter((g) => g.mins >= 5 && (!q || qOf(g) === q));
    t.querySelector('[data-mains]').innerHTML = mainsRows(mainsList(d.games, q));
    t.querySelector('[data-mains-s]').textContent = mainsSub(sel.length, q);
    t.querySelectorAll('.a-m[data-q]').forEach((li) => { li.hidden = !!q && li.dataset.q !== q; });
  });
}
function tabMatchups(t, d) {
  const o = d.report.opps;
  t.innerHTML = o.length ? `<section class="a-panel" aria-labelledby="p-opps"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-opps">${TX('Adversaires en lane', 'Lane opponents')}</h2><p class="a-panel-s">${TX(`${plur(o.length, 'champion')} rencontré${o.length > 1 ? 's' : ''} sur ${plur(d.report.lane_games, 'partie')} classée${d.report.lane_games > 1 ? 's' : ''} avec un vis-à-vis`, `${plur(o.length, 'champion')} faced in ${nf(d.report.lane_games)} ranked game${d.report.lane_games !== 1 ? 's' : ''} with a lane opponent`)}</p></div></header>
    <div class="a-panel-b"><table class="a-tbl" data-sortable><caption>${TX('Résultats contre chaque champion adverse', 'Results against each enemy champion')}</caption><thead><tr><th scope="col" class="a-rk">#</th><th scope="col">${TX('Adversaire', 'Opponent')}</th><th scope="col" data-pri="2">${TX('Type', 'Class')}</th><th scope="col" class="n" data-sort>${TX('Parties', 'Games')}</th><th scope="col" class="n" data-sort>${TX('Victoires', 'Win rate')}</th><th scope="col" class="n" data-sort>${TX('Or à 15 min', 'Gold at 15 min')}</th></tr></thead><tbody>
    ${o.map((x, i) => `<tr><td class="a-rk">${i + 1}</td><th scope="row"><span class="a-champ">${portrait(x.champ, 28)}${esc(x.name)}</span></th><td data-pri="2" class="a-g">${ARCH[x.arch] || ''}</td><td class="n" data-v="${x.g}">${x.g}</td><td class="n" data-v="${pctOf(x.w, x.g)}">${wrB(x.w, x.g)} <small class="a-g">${x.w}${VW} ${x.g - x.w}${VL}</small></td><td class="n" data-v="${x.gd15 || 0}"><span class="${x.gd15 > 0 ? 'up' : x.gd15 < 0 ? 'down' : ''}">${x.gd15 == null ? '' : sg(x.gd15)}</span></td></tr>`).join('')}
    </tbody></table></div></section>` : '';
  sortable(t);
}
function tabChamps(t, d) {
  const c = d.report.champs;
  t.innerHTML = `<section class="a-panel" aria-labelledby="p-champs"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-champs">${TX('Champions joués', 'Champions played')}</h2><p class="a-panel-s">${TX(`${plur(c.length, 'champion')} sur ${plur(d.report.lane_games, 'partie')} classée${d.report.lane_games > 1 ? 's' : ''} avec un vis-à-vis`, `${plur(c.length, 'champion')} in ${nf(d.report.lane_games)} ranked game${d.report.lane_games !== 1 ? 's' : ''} with a lane opponent`)}</p></div></header>
    <div class="a-panel-b"><table class="a-tbl" data-sortable><caption>${TX('Résultats par champion', 'Results by champion')}</caption><thead><tr><th scope="col" class="a-rk">#</th><th scope="col">Champion</th><th scope="col" class="n" data-sort>${TX('Parties', 'Games')}</th><th scope="col" class="n" data-sort>${TX('Victoires', 'Win rate')}</th><th scope="col" class="n" data-sort>KDA</th><th scope="col" class="n" data-sort data-pri="2">CS/min</th><th scope="col" class="n" data-sort data-pri="2">${TX('Or à 15 min', 'Gold at 15 min')}</th></tr></thead><tbody>
    ${c.map((x, i) => `<tr><td class="a-rk">${i + 1}</td><th scope="row"><a class="a-champ" href="/champion/${encodeURIComponent(x.champ)}">${portrait(x.champ, 28)}${esc(x.name)}</a></th><td class="n" data-v="${x.g}">${x.g}</td><td class="n" data-v="${pctOf(x.w, x.g)}">${wrB(x.w, x.g)} <small class="a-g">${x.w}${VW} ${x.g - x.w}${VL}</small></td><td class="n" data-v="${x.kda}">${nf(x.kda, 2)}</td><td class="n" data-pri="2" data-v="${x.csm}">${nf(x.csm, 1)}</td><td class="n" data-pri="2" data-v="${x.gd15 || 0}"><span class="${x.gd15 > 0 ? 'up' : x.gd15 < 0 ? 'down' : ''}">${x.gd15 == null ? '' : sg(x.gd15)}</span></td></tr>`).join('')}
    </tbody></table></div></section>`;
  sortable(t);
}

// ---------------------------------------------------------------- Wrapped (image partageable)
function loadImg(src) { return new Promise((ok) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => ok(null); i.src = src; }); }
async function drawWrapped(cv, d, solo) {
  const BODY = 'Jakarta', COND = 'Jakarta';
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
  if (main) { try { const res = await fetch(`/api/splash/${encodeURIComponent(main.champ)}?v=${encodeURIComponent(status.version || '')}`); if (res.ok) splash = await loadImg(URL.createObjectURL(await res.blob())); } catch (e) { /* sans image */ } }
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
  const when = new Date().toLocaleDateString(LOC, { day: 'numeric', month: 'long', year: 'numeric' });
  x.font = F(400, 28, BODY); const wl = when; glowOn('rgba(0,0,0,.9)', 10); text(wl, W - M - x.measureText(wl).width, 94, F(400, 28, BODY), C.ink); glowOff();

  // nom + rang
  x.font = F(600, 128); let name = fit(d.name, W - 2 * M);
  glowOn(T(0.35), 28); text(name, M - 4, 330, F(600, 128), C.ink); glowOff();
  const sub = `${solo ? rankTxt(solo).replace(' · ', ', ') : TX('Non classé', 'Unranked')}, ${TX('joue', 'plays')} ${(w.role || '').toLowerCase() === 'adc' ? 'ADC' : w.role}`;
  text(sub, M, 386, F(500, 34, BODY), C.accent, W - 2 * M);

  // bilan : victoires / defaites + forme
  const n = s.n, wins = s.wins, losses = n - wins;
  let y = 470;
  x.font = F(600, 64); const p1 = `${wins}${VW}`, p2 = `  ${losses}${VL}`;
  text(p1, M, y, F(600, 64), C.win); const w1 = x.measureText(p1).width;
  text(p2, M + w1, y, F(600, 64), C.loss); const w2 = x.measureText(p2).width;
  text(TX(`sur les ${n} dernières parties classées`, `over the last ${n} ranked games`), M + w1 + w2 + 24, y - 6, F(400, 28, BODY), C.muted, W - M - (M + w1 + w2 + 24));
  const form = (r.form || []).slice(0, 20).reverse();
  const gap = 8, cw = (W - 2 * M - gap * 19) / 20;
  glowOn('rgba(91,141,239,.45)', 12); form.forEach((win, i) => { x.shadowColor = win ? 'rgba(91,141,239,.5)' : 'rgba(224,96,90,.5)'; x.fillStyle = win ? C.win : C.loss; x.fillRect(M + i * (cw + gap), y + 28, cw, 14); }); glowOff();
  text(TX('plus ancienne', 'oldest'), M, y + 76, F(400, 22, BODY), C.muted);
  const newest = TX('plus récente', 'latest');
  x.font = F(400, 22, BODY); text(newest, W - M - x.measureText(newest).width, y + 76, F(400, 22, BODY), C.muted);

  // grille de 6 chiffres
  y = 600;
  const cells = [
    [TX('Victoires', 'Win rate'), `${nf(s.wr)}${PC}`, s.wr >= 50 ? C.win : C.loss], ['KDA', nf(s.kda, 2), C.gold], [TX('Or à 15 min', 'Gold at 15 min'), s.gd15 == null ? '–' : sg(s.gd15), s.gd15 == null ? C.ink : s.gd15 >= 0 ? C.win : C.loss],
    [TX('Sbires par minute', 'CS per minute'), nf(s.csm, 1), '#e0b04f'], [TX('Vision par minute', 'Vision per minute'), nf(s.vpm, 2), '#4fbfa8'], [TX('Temps de jeu', 'Time played'), `${nf(w.hours, 1)} h`, C.accent],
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
  text(TX('Champions les plus joués', 'Most played champions'), M, y, F(600, 26, BODY), C.gold);
  const top = r.champs.slice(0, 3);
  const icons = await Promise.all(top.map((c) => loadImg(img('champion', c.champ))));
  top.forEach((c, i) => {
    const cy = y + 26 + i * 76, wr = Math.round((c.w / c.g) * 100);
    if (icons[i]) { x.save(); x.beginPath(); x.roundRect(M, cy, 60, 60, 6); x.clip(); x.drawImage(icons[i], M, cy, 60, 60); x.restore(); }
    text(c.name, M + 88, cy + 44, F(600, 40), C.ink, 300);
    text(plur(c.g, 'partie'), M + 410, cy + 42, F(400, 28, BODY), C.muted);
    const bx = M + 590, bw = W - M - bx - 110;
    x.fillStyle = 'rgba(255,255,255,.07)'; x.fillRect(bx, cy + 24, bw, 14);
    glowOn(wr >= 50 ? 'rgba(91,141,239,.5)' : 'rgba(224,96,90,.5)', 12); x.fillStyle = wr >= 50 ? C.win : C.loss; x.fillRect(bx, cy + 24, bw * wr / 100, 14); glowOff();
    x.font = F(600, 40); const t = `${wr}${PC}`; text(t, W - M - x.measureText(t).width, cy + 44, F(600, 40), C.ink);
  });

  // deux faits marquants
  y = 1262;
  const facts = [];
  if (w.kills) facts.push([TX(`Meilleur score, avec ${w.kills.name}${w.kills.win ? '' : ' (défaite)'}`, `Best game, on ${w.kills.name}${w.kills.win ? '' : ' (loss)'}`), `${w.kills.k} / ${w.kills.d} / ${w.kills.a}`]);
  if (w.lead && w.lead.gd15 > 0) facts.push([TX(`Plus grosse avance${w.lead.opp ? ', contre ' + w.lead.opp : ''}`, `Biggest lead${w.lead.opp ? ', vs ' + w.lead.opp : ''}`), `${sg(w.lead.gd15)} ${TX('or à 15 min', 'gold at 15 min')}`]);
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
  t.innerHTML = `<section class="a-panel" aria-labelledby="p-wr"><header class="a-panel-h"><div><h2 class="a-panel-t" id="p-wr">${TX('Carte à partager', 'Share card')}</h2><p class="a-panel-s">${TX(`Les ${nf(d.report.stats.n)} dernières parties classées ${de(esc(d.name))} sur une image`, `${de(esc(d.name))} last ${nf(d.report.stats.n)} ranked games in one image`)}</p></div>
    <div class="a-panel-c"><button class="a-btn primary" id="dl" type="button">${TX("Télécharger l'image", 'Download image')}</button><button class="a-btn" id="cp" type="button">${TX("Copier l'image", 'Copy image')}</button></div></header>
    <div class="a-panel-b"><canvas id="wcv" class="a-wcv" width="1080" height="1350" aria-label="${TX(`Carte bilan ${de(esc(d.name))}`, `${de(esc(d.name))} summary card`)}"></canvas></div></section>`;
  const cv = $('#wcv');
  drawWrapped(cv, d, solo);
  $('#dl').addEventListener('click', () => cv.toBlob((b) => { const a = document.createElement('a'); a.href = URL.createObjectURL(b); a.download = `ATM-${d.name}.png`; a.click(); }));
  $('#cp').addEventListener('click', (e) => cv.toBlob(async (b) => {
    try { await navigator.clipboard.write([new ClipboardItem({ 'image/png': b })]); e.target.textContent = TX('Image copiée', 'Image copied'); }
    catch (err) { e.target.textContent = TX('Copie impossible ici : utiliser Télécharger', "Can't copy here: use Download"); }
  }));
}

// ---------------------------------------------------------------- duel
const DUEL = [
  [TX('Victoires', 'Win rate'), (s) => s.wr, (v) => nf(v) + PC, 1],
  ['KDA', (s) => s.kda, (v) => nf(v, 2), 1],
  [TX('Or à 15 min', 'Gold diff at 15 min'), (s) => s.gd15, (v) => sg(v), 1],
  [TX('Sbires à 10 min', 'CS diff at 10 min'), (s) => s.csd10, (v) => sg(v, 1), 1],
  [TX('Sbires par minute', 'CS per minute'), (s) => s.csm, (v) => nf(v, 1), 1],
  [TX('Vision par minute', 'Vision per minute'), (s) => s.vpm, (v) => nf(v, 2), 1],
  [TX('Participation', 'Kill participation'), (s) => s.kp, (v) => nf(v) + PC, 1],
  [TX('Morts avant 14 min', 'Deaths before 14 min'), (s) => s.early, (v) => nf(v, 1), -1],
  [TX('Kills en solo', 'Solo kills'), (s) => s.solo, (v) => nf(v, 1), 1],
];
// bandeau-formulaire des outils (duel, recherche multiple) : refonte-pages.css .rf-hero.rf-tool, splash d'un champion
const toolHero = (champ, title, lead, form) => `<header class="rf-hero rf-tool" style="--rf-img:url(/api/splash/${encodeURIComponent(champ)})"><div class="rf-hero-t"><h1 tabindex="-1">${title}</h1><div class="answer"><p>${lead}</p></div>${form}</div></header>`;
async function duel(reg, a, b) {
  const [J1, J2, VS] = [TX('Joueur 1', 'Player 1'), TX('Joueur 2', 'Player 2'), TX('contre', 'vs')], PH = TX(' : Pseudo#TAG', ': Name#TAG');
  const form = `<form class="rf-form" id="duelForm" autocomplete="off"><label class="sr-only" for="dA">${J1}</label><input class="a-input" id="dA" name="a" placeholder="${J1}${PH}" value="${esc(a || '')}"><span class="rf-x2">${VS}</span><label class="sr-only" for="dB">${J2}</label><input class="a-input" id="dB" name="b" placeholder="${J2}${PH}" value="${esc(b || '')}"><button class="a-btn primary" type="submit">${TX('Comparer', 'Compare')}</button><p class="rf-form-e" id="duelErr" role="status"></p></form>`;
  const lead = TX('Victoires, KDA, or à 15 min, farm, vision et morts en début de partie, sur les dernières parties classées de chacun.', "Win rate, KDA, gold at 15 min, farm, vision and early deaths, from each player's recent ranked games.");
  const page = (champ, err, body) => { view.innerHTML = `<article class="seo">${toolHero(champ, TX('Duel de joueurs', 'Player duel'), lead, form)}${body || ''}</article>`; if (err) $('#duelErr').textContent = err; bind(); };
  const bind = () => { const df = $('#duelForm'); attachSuggest(df.a, () => {}); attachSuggest(df.b, () => {}); df.addEventListener('submit', (e) => {
    e.preventDefault();
    const f = e.target, ok = (v) => /^.{1,32}#.{1,8}$/.test(v.trim());
    if (!ok(f.a.value) || !ok(f.b.value)) { $('#duelErr').textContent = TX('Il manque un joueur : écrire les deux Riot ID complets, avec le #tag.', 'A player is missing: enter both full Riot IDs, including the #tag.'); return; }
    go(`/duel/${region}/${idPath(f.a.value)}/${idPath(f.b.value)}`);
  }); };
  if (!a || !b) { page('Annie'); return; }
  loading(`${a.split('#')[0]} ${VS} ${b.split('#')[0]}`, TX('Analyse des deux joueurs en cours.', 'Analyzing both players.'));
  let A, B;
  try { [A, B] = await Promise.all([api(`/api/profile?region=${reg}&id=${encodeURIComponent(a)}`), api(`/api/profile?region=${reg}&id=${encodeURIComponent(b)}`)]); }
  catch (e) { page('Annie', `${TX('Duel impossible', "Couldn't load the duel")} : ${e.message}`); return; }
  cache[`${reg}|${a}|20`] = A; cache[`${reg}|${b}|20`] = B;
  let sa = 0, sb = 0;
  // valeur meilleure en --ink, l'autre en --muted ; barre vers le meilleur en or, l'autre en gris (pas de couleur victoire/defaite entre deux joueurs)
  const rows = DUEL.map(([lab, f, fmt, dir]) => {
    const va = f(A.report.stats), vb = f(B.report.stats);
    let win = 0;
    if (va != null && vb != null && va !== vb) win = (va - vb) * dir > 0 ? 1 : 2;
    if (win === 1) sa++; if (win === 2) sb++;
    const tot = Math.abs(va || 0) + Math.abs(vb || 0) || 1;
    const pa = Math.round((Math.abs(va || 0) / tot) * 100), pb = 100 - pa;
    return `<li><b class="num${win === 1 ? ' best' : ''}">${va == null ? '' : fmt(va)}</b><span class="rf-db l" aria-hidden="true"><i class="${win === 1 ? 'best' : ''}" style="width:${pa}%"></i></span><span>${lab}</span><span class="rf-db" aria-hidden="true"><i class="${win === 2 ? 'best' : ''}" style="width:${pb}%"></i></span><b class="num${win === 2 ? ' best' : ''}">${vb == null ? '' : fmt(vb)}</b></li>`;
  }).join('');
  const sA = A.ranks.find((r) => r.queue === 'Solo/Duo'), sB = B.ranks.find((r) => r.queue === 'Solo/Duo');
  const verdict = EN
    ? (sa === sb ? `Tied, ${sa} each` : `${sa > sb ? A.name : B.name} leads on ${Math.max(sa, sb)} of ${sa + sb} stats`)
    : sa === sb ? `Égalité, ${sa} partout` : `${sa > sb ? A.name : B.name} devant sur ${Math.max(sa, sb)} stats sur ${sa + sb}`;
  const who = (P_, id, s) => `<a href="/p/${reg}/${idPath(id)}"><img src="${img('profileicon', P_.icon)}" alt="" width="44" height="44"><span><b>${esc(P_.name)}</b><small>${esc(rankTxt(s))}${P_.report.role_fr ? ' · ' + esc(P_.report.role_fr) : ''}</small></span></a>`;
  // bandeau : le champion le plus joue du joueur 1, s'il est connu
  const champ = ((A.report.champs || [])[0] || {}).champ || 'Annie';
  page(champ, '', `<section class="rf-sec" aria-labelledby="p-duel"><h2 id="p-duel">${esc(verdict)}</h2><p>${TX(`Sur les ${A.report.stats.n} et ${B.report.stats.n} dernières parties classées. Pour les morts avant 14 min, le plus bas l'emporte. La barre penche vers le meilleur des deux, sans couleur de victoire ou de défaite.`, `Over the last ${A.report.stats.n} and ${B.report.stats.n} ranked games. For deaths before 14 min, lower wins. The bar leans toward the better of the two, with no win or loss color.`)}</p>
    <div class="rf-duel"><div class="rf-duel-h">${who(A, a, sA)}<span>${VS}</span>${who(B, b, sB)}</div><ol aria-label="${TX('Comparaison stat par stat', 'Stat-by-stat comparison')}">${rows}</ol></div></section>`);
}

// ---------------------------------------------------------------- en direct
async function live(reg, id, local) {
  const pub = typeof publicSite !== 'undefined' && publicSite;
  const form = `<form class="a-pform" id="liveForm" autocomplete="off"><label class="sr-only" for="lId">Riot ID</label><input class="a-input" id="lId" name="id" placeholder="${TX("Pseudo#TAG d'un joueur en partie", 'Name#TAG of a player in game')}" value="${esc(id || '')}"><button class="a-btn primary" type="submit">${TX('Voir la partie', 'Find the game')}</button>${pub ? '' : `<a class="a-btn" href="/live/local">${TX('Ma partie (ce PC)', 'My game (this PC)')}</a>`}</form>`;
  const bind = () => { const lf = $('#liveForm'); attachSuggest(lf.id, (p) => go(`/live/${region}/${idPath(p.name + '#' + p.tag)}`)); lf.addEventListener('submit', (e) => { e.preventDefault(); const v = readId(e.target); if (v) go(`/live/${region}/${idPath(v)}`); }); };
  const head = (t, s) => `<header class="a-ph a-ph-tool"><div class="a-ph-id"><h1 tabindex="-1">${t}</h1><p>${s}</p></div></header>`;
  if (!id && !local) { view.innerHTML = `${head(TX('Partie en direct', 'Live game'), TX('Les dix joueurs d\'une partie en cours : rang, saison, résultats récents sur le champion joué.', 'All ten players in a game in progress: rank, season record and recent results on the champion they picked.'))}${form}`; bind(); return; }
  loading(TX('Recherche de la partie', 'Looking for the game'), local ? TX('Lecture de la partie en cours sur ce PC.', 'Reading the current game on this PC.') : TX(`${id} est-il en jeu ?`, `Is ${id} in a game?`));
  let g;
  try { g = await api(local ? `/api/live?region=${reg}&local=1` : `/api/live?region=${reg}&id=${encodeURIComponent(id)}`); } catch (e) { problem(TX('Partie introuvable', 'Game not found'), e.message, false); view.insertAdjacentHTML('afterbegin', form); bind(); return; }
  if (!g.live) {
    const msg = local
      ? [TX('Aucune partie en cours sur ce PC', 'No game in progress on this PC'), `<p>${TX('League doit être en partie (pas dans le salon ni la sélection des champions). Réessayer une fois l\'écran de chargement passé.', 'League has to be in a game (not in the lobby or champ select). Try again once the loading screen is over.')}</p>`]
      : [TX(`Riot ne trouve pas de partie pour ${esc(g.name)}`, `Riot can't find a game for ${esc(g.name)}`), `<p>${TX(`La partie n'a pas commencé, le mode n'est pas montré par Riot (Arena, Swiftplay, entraînement, partie personnalisée), ou le joueur est sur un autre serveur que ${REG[reg] || reg}.`, `The game hasn't started, Riot doesn't show this mode (Arena, Swiftplay, Practice Tool, custom games), or the player is on a server other than ${REG[reg] || reg}.`)}</p><p>${pub ? '' : `<a class="a-btn primary" href="/live/local">${TX('Ma partie (ce PC)', 'My game (this PC)')}</a> `}<a class="a-btn" href="/p/${reg}/${idPath(id)}">${TX('Voir son profil', 'View profile')}</a></p>`];
    view.innerHTML = `${form}<section class="a-panel a-msg" role="alert"><header class="a-panel-h"><h2 class="a-panel-t">${msg[0]}</h2></header><div class="a-panel-b">${msg[1]}</div></section>`;
    bind(); return;
  }
  const solo = (p) => p.ranks.find((r) => r.queue === 'Solo/Duo');
  // meme affichage que /watch (variante B, choix d'Edwin) : portrait de l'ecran de chargement, stats du joueur dessous
  const row = (p, i) => {
    const r = solo(p), hidden = !p.puuid || /caché|hidden/i.test(p.name);
    const pts = p.mastery && p.mastery.points;
    const st = (lab, v, f) => `<div${f ? ` data-f="${f}"` : ''}><dt>${lab}</dt><dd>${v}</dd></div>`;
    return `<li data-i="${i}"${p.me ? ' class="me"' : ''}>
      <div class="rl-art"${p.champ ? ` style="--rw-ld:url('/api/loading/${encodeURIComponent(p.champ)}')"` : ''}>
        <span class="rl-sp">${p.spells.map((x) => `<img src="${img('spell', x)}" alt="" width="20" height="20">`).join('')}</span>
        <span class="rl-id">${hidden ? `<i>${TX('Profil masqué', 'Hidden profile')}</i>` : `<a href="/p/${reg}/${idPath(p.name + '#' + p.tag)}">${esc(p.name)}</a>`}<small>${esc(p.champ_name || '')}${pts ? ` · ${nf(pts)} pts` : ''}</small></span>
      </div>
      <dl class="rl-st">
        ${st(TX('Rang', 'Rank'), r ? `<span class="a-lv-r"><img src="/ranks/${r.tier}.png" alt="" width="20" height="20">${esc(TIER[r.tier] || r.tier)}${apex(r.tier) ? '' : ' ' + r.div} <span class="num">${nf(r.lp)} LP</span></span>` : `<span class="a-g">${TX('Non classé', 'Unranked')}</span>`)}
        ${r ? st(TX('Saison', 'Season'), `${wlBar(r.w, r.l)}${wrB(r.w, r.w + r.l, 'a-lv-wr')}`) : ''}
        ${hidden ? '' : st(TX('Sur ce champion', 'On this champion'), '<span class="a-g">…</span>', 'champ') + st(TX('Récemment', 'Recent'), '<span class="a-g">…</span>', 'form')}
      </dl>
    </li>`;
  };
  const team = (tid) => {
    const ps = g.players.map((p, i) => [p, i]).filter(([p]) => p.team === tid);
    const bans = (g.bans || []).filter((x) => x.team === tid && x.champ);
    const tn = tid === 100 ? TX('Équipe bleue', 'Blue team') : TX('Équipe rouge', 'Red team');
    return `<section class="rl-t" aria-labelledby="lv${tid}"><header class="rl-h"><h2 id="lv${tid}">${tn}</h2><p data-team-kda="${tid}"></p>
      ${bans.length ? `<div class="a-lv-bans" aria-label="${TX('Champions bannis', 'Banned champions')}">${bans.map((x) => portrait(x.champ, 24)).join('')}</div>` : ''}</header>
      <ol class="rl-ls ${tid === 100 ? 'blue' : 'red'}">${ps.map(([p, i]) => row(p, i)).join('')}</ol></section>`;
  };
  const gmin = Math.max(1, Math.round((g.length || 0) / 60));
  const tids = [...new Set(g.players.map((p) => p.team))];
  view.innerHTML = `${head(esc(g.mode), TX(`Partie de ${esc(g.name)} · commencée il y a ${gmin} min${g.local ? ' · lue sur ce PC' : ''}`, `${de(esc(g.name))} game · started ${gmin} min ago${g.local ? ' · read from this PC' : ''}`))}${form}
    <div class="rl-g">${tids.map(team).join('<div class="rw-vs" aria-hidden="true"><span>VS</span></div>')}</div>`;
  bind();
  // lignes chargees 2 par 2 (la cle Riot limite le rythme) ; KDA d'equipe mis a jour au fil de l'eau
  const kdas = {};
  const fill = async (i) => {
    const p = g.players[i], el = view.querySelector(`li[data-i="${i}"]`);
    if (!el || !p.puuid || /caché|hidden/i.test(p.name)) return;
    let c; try { c = await api(`/api/pcard?region=${g.region || reg}&puuid=${encodeURIComponent(p.puuid)}&champ=${encodeURIComponent(p.champ || '')}&mastery=${(p.mastery && p.mastery.points) || 0}`); } catch (e) { c = null; }
    if (!document.body.contains(el) || !c || !c.n) return;
    el.querySelector('[data-f="champ"] dd').innerHTML = c.champ.g
      ? `${wrB(c.champ.w, c.champ.g)} <small class="a-g">${TX('sur', 'over')} ${plur(c.champ.g, 'partie')}</small><small class="a-g">${nf(c.champ.kda[0], 1)} / ${nf(c.champ.kda[1], 1)} / ${nf(c.champ.kda[2], 1)}</small>`
      : `<span class="a-g">${TX('Pas joué ces dernières parties', 'Not played in recent games')}</span>`;
    el.querySelector('[data-f="form"] dd').innerHTML =`<span class="a-form sm" role="img" aria-label="${TX(`${c.form.filter(Boolean).length} V sur les ${c.form.length} dernières`, `${c.form.filter(Boolean).length}W in the last ${c.form.length}`)}">${c.form.slice().reverse().map((w) => `<i class="${w ? 'w' : 'l'}"></i>`).join('')}</span><small class="a-g">${c.role ? ROLE_FR[c.role] || '' : ''}</small>${c.tags.length ? `<span class="a-lv-tags">${c.tags.map((t) => `<span class="a-chip ${t.c === 'good' || t.c === 'g' ? 'good' : t.c === 'bad' || t.c === 'b' ? 'bad' : ''}">${esc(t.t)}</span>`).join('')}</span>` : ''}`;
    (kdas[p.team] = kdas[p.team] || []).push(c.kda);
    const tk = view.querySelector(`[data-team-kda="${p.team}"]`);
    if (tk) { const L = kdas[p.team]; const m = [0, 1, 2].map((j) => L.reduce((x, y) => x + y[j], 0) / L.length); tk.textContent = `${TX('KDA récent', 'Recent KDA')} ${nf((m[0] + m[2]) / Math.max(0.5, m[1]), 2)}${L.length < 5 ? TX(` (${L.length} joueurs sur 5)`, ` (${L.length} of 5 players)`) : ''}`; }
  };
  const order = g.players.map((p, i) => i).sort((x, y) => (g.players[y].me ? 1 : 0) - (g.players[x].me ? 1 : 0));
  (async () => { for (let k = 0; k < order.length; k += 2) await Promise.all([fill(order[k]), order[k + 1] != null ? fill(order[k + 1]) : null]); })();
}

// ---------------------------------------------------------------- navigation
// survol d'un lien de profil : on commence a le charger (il s'ouvre presque tout de suite au clic)
let hoverT = 0;
document.addEventListener('mouseover', (e) => {
  const a = e.target.closest && e.target.closest('a[href^="/p/"]');
  clearTimeout(hoverT);
  if (!a) return;
  hoverT = setTimeout(() => {
    const m = decodeURIComponent(a.getAttribute('href')).match(/^\/p\/([a-z0-9]+)\/([^/]+)\/([^/]+)/i);
    if (m) profilePrefetch(m[1], `${m[2]}#${m[3]}`);
  }, 150);
});
document.addEventListener('mouseover', (e) => {
  const a = e.target.closest && e.target.closest('a[href^="/champion/"], a[href^="/matchup/"], tr[data-href^="/champion/"]');
  if (!a) return;
  const h = decodeURIComponent(a.getAttribute('href') || a.dataset.href || '');
  let m = h.match(/^\/champion\/([^/]+)(?:\/([^/]+))?(?:\/([^/]+))?/);
  if (m) { const mode = MODES[m[2]] ? m[2] : 'ranked'; apiWarm(`/api/champion?key=${encodeURIComponent(m[1])}&mode=${mode}${m[3] ? '&role=' + m[3] : ''}`); return; }
  m = h.match(/^\/matchup\/([^/]+)-vs-([^/]+)/);
  if (m) apiWarm(`/api/matchup2?a=${encodeURIComponent(m[1])}&b=${encodeURIComponent(m[2])}`);
}, { passive: true });

// ---------------------------------------------------------------- transitions entre les pages
// La page actuelle reste a l'ecran (legerement estompee, fine barre en haut) jusqu'a ce que la
// suivante ait du contenu ; pas d'animation d'entree. Retour arriere : la position de defilement revient.
let navPending = false, navT = 0, navRestore = 0, navType = '', navPrev = location.pathname;
const scrollMem = {};
if (window.navigation) navigation.addEventListener('navigate', (e) => { navType = e.navigationType; });
function navDone() {
  navPending = false; clearTimeout(navT);
  document.body.classList.remove('nav-wait');
  const y = navRestore; navRestore = 0;
  scrollTo(0, y);
  if (y > scrollY + 4) setTimeout(() => scrollTo(0, y), 250);
}
new MutationObserver(() => {
  if (!navPending) return;
  if (isLoading()) return;
  navDone();
}).observe(view, { childList: true });
// ---------------------------------------------------------------- pages rendues par le serveur
// En ligne, les pages publiques gardent le contenu envoye par le serveur : meme H1, memes chiffres que ce
// que lisent les moteurs, rien n'est remplace au chargement. La vue interactive (patch, rang, tri) ne
// s'ouvre qu'au clic sur le bouton [data-live] rendu par le serveur, puis reste choisie pour la visite.
const SSR_PAGES = ['', 'champion', 'tierlist', 'matchup', 'matchups', 'studio', 'ladder', 'pros', 'a-propos', 'contact', 'conditions', 'confidentialite', 'mentions-legales'];
const SSR_ONLY = ['', 'a-propos', 'contact', 'conditions', 'confidentialite', 'mentions-legales'];
// premiers segments d'adresse que le site sait afficher (seo.rs SPA + pages du serveur) ; tout autre : 404
const KNOWN_PAGES = SSR_PAGES.concat(['p', 'game', 'live', 'multi', 'duel', 'watch', 'search', 'settings', 'overlays', 'recordings', 'champselect', 'collections', 'patch']);
let liveView = false, ssrFirst = true;
function ssrWire() {
  view.querySelectorAll('[data-live]').forEach((b) => b.addEventListener('click', () => { liveView = true; route(); }));
  if (view.querySelector('[data-tl-controls]')) tlWire(view, null);
  homeWire(view); pickWire(view); homeRoles(view);
  // videos de Challengers : jamais dans la page du serveur (pas de nom de createur pour les moteurs), chargees ici
  const vs = view.querySelector('#vid-slot[data-champ]');
  if (vs) videoShelf(view, vs.dataset.champ, vs.dataset.name);
  // page 404 : grande barre de recherche (meme comportement que la recherche du haut)
  const nfs = view.querySelector('form[data-nf]');
  if (nfs) {
    nfs.region.innerHTML = regionOptions();
    attachSuggest(nfs.id, (p, reg) => { setRegion(reg); go(`/p/${reg}/${idPath(p.name + '#' + p.tag)}`); });
    nfs.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(nfs); if (id) { setRegion(nfs.region.value); go(`/p/${region}/${idPath(id)}`); } });
  }
  // detail d'un patch : filtres des tableaux des fichiers du jeu (type, poste, nom)
  const pf = view.querySelector('form[data-pf]');
  if (pf) {
    pf.hidden = false;
    const run = () => {
      const ty = pf.t.value, r = pf.r.value, q = pf.q.value.trim().toLowerCase();
      view.querySelectorAll('table.pt tbody').forEach((tb) => {
        let any = false;
        tb.querySelectorAll('tr[data-t]').forEach((tr) => { const ok = !ty || tr.dataset.t === ty; tr.hidden = !ok; any = any || ok; });
        tb.hidden = !any || (r && tb.dataset.r !== r) || (q && !(tb.dataset.n || '').includes(q));
      });
    };
    pf.addEventListener('input', run);
    pf.addEventListener('submit', (e) => e.preventDefault());
  }
}
async function ssrPage(first) {
  if (first && view.querySelector('article.seo')) {
    navPending = false; clearTimeout(navT);
    ssrWire();
    return;
  }
  const nav = NAV;
  try {
    const r = await fetch(location.pathname + location.search, { cache: 'no-store' });
    const html = await r.text();
    if (nav !== NAV) return;
    const doc = new DOMParser().parseFromString(html, 'text/html');
    const art = doc.querySelector('article.seo');
    if (!art) throw new Error('vide');
    if (r.redirected) { const u = new URL(r.url); history.replaceState(null, '', u.pathname + u.search); navPrev = u.pathname; }
    document.title = doc.title;
    view.replaceChildren(document.importNode(art, true));
    ssrWire();
  } catch (e) { if (nav === NAV) problem(TX('Page indisponible', 'Page unavailable'), TX('Réessaie dans un instant.', 'Try again in a moment.')); }
}
function route() {
  NAV++;
  const ssrFirstLoad = ssrFirst; ssrFirst = false;
  const prevBase = (navPrev.match(/^(\/fr)?\/p\/[^/]+\/[^/]+\/[^/]+/) || [''])[0];
  scrollMem[navPrev] = scrollY;
  navRestore = navType === 'traverse' ? (scrollMem[location.pathname] || 0) : (prevBase && location.pathname.startsWith(prevBase + '/') ? scrollY : 0);
  navType = ''; navPrev = location.pathname;
  dispatchEvent(new Event('atm-nav'));
  navPending = true; navLoad = null; clearTimeout(navT);
  navT = setTimeout(() => {
    if (!navPending) return;
    document.body.classList.add('nav-wait');
    // chargement long (profil jamais vu, page qui attend le serveur) : ecran de chargement classique
    navT = setTimeout(() => {
      if (!navPending) return;
      document.body.classList.remove('nav-wait');
      const l = navLoad; navLoad = null;
      if (!isLoading()) {
        view.innerHTML = '';
        if (l) loading(l[0], l[1]); else view.innerHTML = skelPanel('', '');
      }
      scrollTo(0, 0);
    }, 2500);
  }, 90);
  document.body.classList.remove('home');
  document.querySelectorAll('.sugg').forEach((b) => { b.hidden = true; });
  langSwitch();
  const parts = LP().replace(/^\/+/, '').replace(/\/+$/, '').split('/').map((x) => { try { return decodeURIComponent(x); } catch (e) { return x; } });
  const [page, reg, n1, t1, n2, t2] = parts;
  // le serveur d'une page (#/p/kr/...) s'affiche dans la recherche, sans devenir le serveur par defaut
  const pageReg = reg && REG[reg] ? reg : region;
  $('#topSearch').region.value = pageReg;
  if (typeof sideActive === 'function') sideActive();
  const pub = typeof publicSite !== 'undefined' && publicSite;
  // adresse inconnue (ou 404 rendue par le serveur) : la page 404 du serveur, jamais le tableau de bord
  if (!KNOWN_PAGES.includes(page) || (ssrFirstLoad && view.querySelector('form[data-nf]'))) return ssrPage(ssrFirstLoad);
  // matchups et stats du patch : la page du serveur est la seule vue, aussi dans l'appli
  if (page === 'matchup' || page === 'matchups' || page === 'studio' || page === 'patch') return ssrPage(ssrFirstLoad);
  // /ladder/<serveur>/<file> n'a pas de page serveur (seul /ladder en a une) : vue du script
  // appli sans compte relie : l'accueil du site (recherche, tier list, classement) ; « Relier ton compte » en haut
  if (!page && !pub && typeof meGet === 'function' && !meGet()) return ssrPage(ssrFirstLoad);
  // appli comme site en ligne : la page du serveur est la vue (meme dessin) ; l'accueil de l'appli reste le tableau de bord
  if ((pub || page) && SSR_PAGES.includes(page) && !(page === 'ladder' && reg) && (!liveView || SSR_ONLY.includes(page) || (page === 'champion' && n1 === 'counters'))) return ssrPage(ssrFirstLoad);
  // titre de l'onglet / de la fenetre (les pages qui en ont un plus precis le remplacent)
  const TITLES = EN
    ? { tierlist: 'Tier list & builds', champion: 'Tier list & builds', p: n1 ? `${n1}#${t1 || ''}` : 'Profile', live: 'Live game', game: 'Game', ladder: 'Leaderboards', watch: 'Watch', pros: 'Pro teams', studio: 'Stats', matchups: 'Matchups', matchup: 'Matchups', multi: 'Multi-search', recordings: 'Recordings', champselect: 'Champ select', collections: 'Collections', settings: 'Settings', overlays: 'Overlays', duel: 'Duel', search: 'Find a player' }
    : { tierlist: 'Tier list & builds', champion: 'Tier list & builds', p: n1 ? `${n1}#${t1 || ''}` : 'Profil', live: 'Partie en direct', game: 'Partie', ladder: 'Classements', watch: 'Regarder', pros: 'Équipes pros', studio: 'Statistiques', matchups: 'Matchups', matchup: 'Matchups', multi: 'Recherche multiple', recordings: 'Enregistrements', champselect: 'Sélection', collections: 'Collections', settings: 'Réglages', overlays: 'Overlays', duel: 'Duel', search: 'Chercher un joueur' };
  document.title = TITLES[page] ? `${TITLES[page]} | ATMapp` : TX('ATMapp : stats, builds et overlay League of Legends', 'ATMapp: League of Legends stats, builds and overlay');
  if (pub && (['overlays', 'recordings', 'champselect', 'collections'].includes(page) || (page === 'live' && reg === 'local'))) return appOnly(page);
  if (page === 'p' && n1 && t1) return profile(reg, `${n1}#${t1}`, n2 || 'bilan');
  if (page === 'game' && n1) return gamePage(reg, n1, t1, n2);
  if (page === 'ladder') return ladderPage(reg, n1);
  if (page === 'overlays') return overlaysPage();
  if (page === 'watch') return watchPage(reg);
  if (page === 'pros') return prosPage(reg);
  if (page === 'recordings') return recordingsPage(reg);
  if (page === 'champselect') return champSelectPage();
  if (page === 'collections') return collectionsPage(reg);
  if (page === 'settings') return settingsPage();
  if (page === 'search') return home();
  if (SSR_ONLY.includes(page) && page) return legalPage(page);
  if (page === 'multi') return multiPage(REG[reg] ? reg : region, n1 || '');
  if (page === 'duel') return duel(pageReg, n1 && t1 ? `${n1}#${t1}` : '', n2 && t2 ? `${n2}#${t2}` : '');
  if (page === 'live') return reg === 'local' ? live(region, '', true) : live(pageReg, n1 && t1 ? `${n1}#${t1}` : '');
  if (page === 'tierlist') return tierlist(reg || 'ranked', n1);
  if (page === 'champion' && reg && n1 === 'counters') return legalPage(LP().slice(1));
  if (page === 'champion' && reg) return championPage(reg, n1, t1);
  dashboard();
}

// navigation : tiroir sur telephone (bouton ☰, jamais la recherche), menu « Outils » sur le site en ligne
(function () {
  const b = $('#nav-menu'), nav = $('#a-nav'), tools = $('.a-tools');
  if (!b || !nav) return;
  const narrow = matchMedia('(max-width: 899px)');
  const isOpen = () => document.body.classList.contains('menu-open');
  // « Outils » (et « Tier list ») : menus deroulants dans la barre du haut du site en ligne ; liste ouverte dans la
  // colonne de l'appli et dans le tiroir du telephone
  const app = document.documentElement.classList.contains('app');
  const menuTools = () => false; // plus de menus deroulants : « Tier list » et « Outils » sont des liens visibles
  const set = (on) => {
    document.body.classList.toggle('menu-open', on);
    b.setAttribute('aria-expanded', on ? 'true' : 'false');
    // la page derriere le tiroir ne se lit pas et ne prend pas le focus
    [view, $('.a-top'), $('.a-foot'), $('#banner')].forEach((el) => { if (el) el.inert = on; });
    if (on) { const a = nav.querySelector('a.on') || nav.querySelector('a:not([hidden])'); if (a) a.focus(); }
    else if (nav.contains(document.activeElement)) b.focus();
  };
  const syncTools = () => { if (tools) tools.open = !menuTools(); };
  syncTools();
  document.querySelectorAll('.a-dd').forEach((d) => { d.open = true; });
  narrow.addEventListener('change', () => { if (isOpen()) set(false); syncTools(); });
  b.addEventListener('click', () => set(!isOpen()));
  document.addEventListener('click', (e) => {
    if (isOpen() && !e.target.closest('#a-nav') && !e.target.closest('#nav-menu')) set(false);
    if (menuTools() && tools.open && !e.target.closest('.a-tools')) tools.open = false;
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      if (isOpen()) set(false);
      else if (menuTools() && tools.open) { tools.open = false; tools.querySelector('summary').focus(); }
      return;
    }
    // « / » : aller a la recherche (Ctrl K aussi, dans client.js)
    const a = document.activeElement;
    if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey && !(a && (/^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName) || a.isContentEditable))) {
      const i = $('#topSearch input[name=id]');
      if (i) { e.preventDefault(); i.focus(); }
    }
  });
  addEventListener('atm-nav', () => { if (isOpen()) set(false); if (menuTools()) tools.open = false; });
})();

(async function init() {
  try { status = await api('/api/status', true); } catch (e) { /* serveur injoignable : la recherche affichera l'erreur */ }
  // client.js doit etre charge avant la premiere page (sinon le tableau de bord n'existe pas encore)
  if (document.readyState === 'loading') await new Promise((r) => addEventListener('DOMContentLoaded', r, { once: true }));
  // une seule fois : le serveur par defaut redevient celui de ton compte (avant, chaque page visitee le changeait)
  try { if (!localStorage.getItem('atm-region-fix')) { const me = typeof meGet === 'function' && meGet(); if (me && me.region && REG[me.region]) setRegion(me.region); localStorage.setItem('atm-region-fix', '1'); } } catch (e) { /* ignore */ }
  const ts = $('#topSearch');
  ts.region.innerHTML = regionOptions();
  attachSuggest(ts.id, (p, reg) => { setRegion(reg); ts.id.value = ''; go(`/p/${reg}/${idPath(p.name + '#' + p.tag)}`); });
  ts.addEventListener('submit', (e) => { e.preventDefault(); const id = readId(ts); if (id) { setRegion(ts.region.value); ts.id.value = ''; go(`/p/${region}/${idPath(id)}`); } });
  const b = $('#banner');
  if (status.demo) { b.hidden = false; b.textContent = TX('Mode démo : les joueurs et les parties sont fictifs. Lance site.bat (sans démo) pour analyser de vrais joueurs.', 'Demo mode: players and games are made up. Run site.bat (without demo) to analyze real players.'); }
  else if (!status.key) { b.hidden = false; b.textContent = TX('Aucune clé Riot : copie ta clé du jour sur developer.riotgames.com puis lance cle-riot.bat.', 'No Riot key: copy your daily key from developer.riotgames.com, then run cle-riot.bat.'); }
  // un simple changement d'ancre (#otp) ne recharge pas la page : le navigateur defile seul
  let lastUrl = location.pathname + location.search;
  window.addEventListener('popstate', () => { const u = location.pathname + location.search; if (u === lastUrl && location.hash) return; lastUrl = u; route(); });
  // onglets de la fiche champion : l'onglet actif suit la section visible
  addEventListener('scroll', () => {
    const t = document.querySelectorAll('.a-ctabs a[href^="#"]');
    if (!t.length) return;
    let cur = t[0];
    t.forEach((a) => { const el = document.getElementById(a.getAttribute('href').slice(1)); if (el && el.getBoundingClientRect().top <= 260) cur = a; });
    t.forEach((a) => { if (a === cur) a.setAttribute('aria-current', 'true'); else a.removeAttribute('aria-current'); });
  }, { passive: true });
  route();
  setTimeout(() => {
    apiWarm(`/api/tierlist?mode=ranked${tlRank ? '&rank=' + tlRank : ''}`); apiWarm('/api/dd');
    const me = typeof meGet === 'function' && meGet();
    if (me && me.name && me.tag) profilePrefetch(me.region || region, `${me.name}#${me.tag}`);
  }, 1200);
})();

// ---------------------------------------------------------------- bulle des icones (objets, runes, sorts, competences)
// Une seule bulle pour toute la page : nom de l'icone (son alt) au survol d'un vrai pointeur, apres 120 ms ; une fois
// une bulle ouverte, la voisine s'affiche tout de suite. Rien sur un ecran tactile, rien pour une icone sans nom.
(() => {
  if (!matchMedia('(hover: hover) and (pointer: fine)').matches) return;
  const SEL = '.a-rpages img, .a-fb img, .a-fb-g img, .a-bc img, .a-rt img, .a-abil img, .a-otp-ics img, .a-otp-it img, .a-otpg img, .a-m-it img, .a-ics img, .a-otp-k img, .a-otp-p img, .a-its img, .a-go-i img, .a-kic img';
  const tip = document.createElement('div');
  tip.className = 'a-ttip'; tip.setAttribute('role', 'tooltip'); tip.hidden = true;
  document.body.appendChild(tip);
  let timer = 0, lastHide = 0, cur = null;
  let runes = null;
  const runeOf = (el) => { const m = /\/api\/img\/rune\/(\d+)\.png/.exec(el.getAttribute('src') || ''); return m && runes ? runes[m[1]] : null; };
  fetch('/api/runes').then((r) => r.json()).then((j) => { runes = j; }).catch(() => {});
  const show = (el) => {
    const r0 = runeOf(el);
    tip.textContent = '';
    if (r0 && r0.n) {
      const b = document.createElement('b'); b.textContent = r0.n; tip.appendChild(b);
      if (r0.d) { const d = document.createElement('span'); d.textContent = r0.d; tip.appendChild(d); }
      tip.classList.add('rich');
    } else { tip.textContent = el.alt; tip.classList.remove('rich'); }
    tip.hidden = false;
    const r = el.getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight;
    tip.style.left = `${Math.round(Math.min(innerWidth - w - 8, Math.max(8, r.left + r.width / 2 - w / 2)))}px`;
    tip.style.top = `${Math.round(r.top - h - 8 < 4 ? r.bottom + 8 : r.top - h - 8)}px`;
    tip.classList.toggle('now', Date.now() - lastHide < 300);
  };
  document.addEventListener('pointerover', (e) => {
    const el = e.target.closest && e.target.closest('img');
    if (!el || !el.matches(SEL) || el === cur || !(el.alt || runeOf(el))) return;
    cur = el; clearTimeout(timer);
    if (!tip.hidden || Date.now() - lastHide < 300) show(el); else timer = setTimeout(() => cur === el && show(el), 120);
  });
  document.addEventListener('pointerout', (e) => {
    if (!cur || e.target !== cur) return;
    cur = null; clearTimeout(timer);
    if (!tip.hidden) { tip.hidden = true; lastHide = Date.now(); }
  });
  addEventListener('scroll', () => { if (!tip.hidden) { tip.hidden = true; lastHide = Date.now(); cur = null; } }, { passive: true });
})();

// ---------------------------------------------------------------- maquette du 2026-12-13 (accueil, tier list)
// accueil : les onglets de poste du bloc tier list basculent sur place (chaque poste a son <tbody>, « Tous » compris).
// Sans script, ce sont des liens vers la tier list du poste.
function homeRoles(root) {
  const nav = root.querySelector('[data-home-roles]');
  if (!nav || nav.__w) return;
  nav.__w = true;
  nav.addEventListener('click', (e) => {
    const a = e.target.closest('a[data-hrole]');
    if (!a) return;
    e.preventDefault();
    const r = a.dataset.hrole;
    nav.querySelectorAll('a').forEach((x) => (x === a ? x.setAttribute('aria-current', 'true') : x.removeAttribute('aria-current')));
    root.querySelectorAll('tbody[data-hrole]').forEach((tb) => { tb.hidden = tb.dataset.hrole !== r; });
    const t = root.querySelector('#tier-t a');
    if (t) t.textContent = t.textContent.replace(/—.*$/, `— ${r ? (a.textContent.trim()) : TX('tous les postes', 'all roles')}`);
  });
}

// barre du haut trop etroite : fondu a droite tant qu'il reste des liens a faire defiler
(() => {
  const n = document.getElementById('a-nav');
  if (!n) return;
  const upd = () => n.classList.toggle('a-nav-more', n.scrollWidth > n.clientWidth + 1 && n.scrollLeft + n.clientWidth < n.scrollWidth - 2);
  n.addEventListener('scroll', upd, { passive: true });
  addEventListener('resize', upd);
  upd();
  if (document.fonts) document.fonts.ready.then(upd);
  addEventListener('load', upd);
})();

// accueil : « Comparer deux autres champions » ouvre directement la page du duel (/matchup/a-vs-b/poste)
document.addEventListener('submit', (e) => {
  const f = e.target.closest && e.target.closest('.a-hm-cmp');
  if (!f) return;
  e.preventDefault();
  let map = {}; try { map = JSON.parse(f.dataset.champs || '{}'); } catch (x) { /* ignore */ }
  const a = map[(f.querySelector('#hm-a').value || '').trim().toLowerCase()];
  const b = map[(f.querySelector('#hm-b').value || '').trim().toLowerCase()];
  const err = f.querySelector('.a-hm-err');
  if (!a || !b || a[0] === b[0]) {
    if (err) { err.hidden = false; err.textContent = TX('Choisis deux champions différents dans la liste.', 'Pick two different champions from the list.'); }
    return;
  }
  const [x, y] = [a[0], b[0]].sort();
  location.href = `${location.pathname.startsWith('/fr') ? '/fr' : ''}/matchup/${x}-vs-${y}/${a[1]}`;
});

// accueil : liste des champions avec leur portrait (la datalist native n'affiche pas d'icones)
document.addEventListener('focusin', (e) => {
  const inp = e.target.closest && e.target.closest('.a-hm-cmp input');
  if (!inp || inp.dataset.ac) return;
  inp.dataset.ac = '1';
  inp.removeAttribute('list');
  const f = inp.form;
  let map = {}; try { map = JSON.parse(f.dataset.champs || '{}'); } catch (x) { /* ignore */ }
  const names = [...f.querySelectorAll('datalist option')].map((o) => o.value);
  const ul = document.createElement('ul');
  ul.className = 'a-ac'; ul.hidden = true; ul.setAttribute('role', 'listbox');
  inp.parentNode.appendChild(ul);
  let act = -1;
  const draw = () => {
    const q = inp.value.trim().toLowerCase();
    const hits = names.filter((n) => n.toLowerCase().includes(q))
      .sort((a, b) => b.toLowerCase().startsWith(q) - a.toLowerCase().startsWith(q)).slice(0, 8);
    act = -1;
    ul.innerHTML = hits.map((n) => {
      const id = (map[n.toLowerCase()] || [])[2];
      return `<li role="option" data-v="${esc(n)}">${id ? `<img src="/api/img/champion/${esc(id)}.png" width="28" height="28" alt="" loading="lazy">` : ''}<span>${esc(n)}</span></li>`;
    }).join('');
    ul.hidden = !hits.length;
  };
  const pick = (v) => { inp.value = v; ul.hidden = true; };
  inp.addEventListener('input', draw);
  inp.addEventListener('focus', draw);
  inp.addEventListener('blur', () => setTimeout(() => { ul.hidden = true; }, 150));
  ul.addEventListener('mousedown', (ev) => { const li = ev.target.closest('li'); if (li) { ev.preventDefault(); pick(li.dataset.v); } });
  inp.addEventListener('keydown', (ev) => {
    const li = [...ul.children];
    if (ul.hidden || !li.length) return;
    if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') {
      ev.preventDefault();
      act = (act + (ev.key === 'ArrowDown' ? 1 : -1) + li.length) % li.length;
      li.forEach((x, i) => x.classList.toggle('on', i === act));
      li[act].scrollIntoView({ block: 'nearest' });
    } else if (ev.key === 'Enter' && act >= 0) { ev.preventDefault(); pick(li[act].dataset.v); }
    else if (ev.key === 'Escape') ul.hidden = true;
  });
  draw();
});
