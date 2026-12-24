/* Alerte de patch pour les OTP, et filtres des pages /patch. Fichier autonome, charge sur toutes les pages.
 * Compte relie : le meme que le reste du site (localStorage « atm-me », rempli par « Relier ton compte » / reglages).
 * Champion principal : profil deja servi par /api/profile (parties classees analysees). OTP = au moins 40 % de ces
 * parties sur un champion, 10 parties au moins. Resultat garde 24 h (« atm-otp ») : une requete de profil par jour au plus.
 * Si ce champion change au dernier patch (/api/patch/latest), bandeau avec un lien vers sa ligne de la page du patch.
 * Ferme : plus rien pour ce patch (« atm-patch-seen »). */
(function () {
  const EN = !/^\/fr(\/|$)/.test(location.pathname);
  const TX = (fr, en) => (EN ? en : fr);
  const DAY = 864e5;
  const OTP_SHARE = 0.4, OTP_MIN = 10;
  const get = (k) => { try { return JSON.parse(localStorage.getItem(k) || 'null'); } catch (e) { return null; } };
  const put = (k, v) => { try { localStorage.setItem(k, JSON.stringify(v)); } catch (e) { /* stockage indisponible */ } };
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const hdr = { headers: { 'x-lang': EN ? 'en' : 'fr' } };

  /** id du champion joue dans au moins 40 % des parties analysees (10 au moins), sinon null */
  function otpChamp(report) {
    const champs = (report && report.champs) || [];
    const total = champs.reduce((s, c) => s + (c.g || 0), 0);
    if (total < OTP_MIN) return null;
    const top = champs.reduce((a, c) => (!a || (c.g || 0) > a.g ? c : a), null);
    return top && top.g / total >= OTP_SHARE ? top.champ : null;
  }

  async function mainChamp(me) {
    const id = `${me.region}|${me.name}#${me.tag}`.toLowerCase();
    const c = get('atm-otp');
    if (c && c.id === id && Date.now() - c.at < DAY) return c.champ;
    // garde avant la requete : meme si elle echoue, pas d'autre essai avant demain
    put('atm-otp', { id, at: Date.now(), champ: null });
    let champ = null;
    try {
      const r = await fetch(`/api/profile?region=${encodeURIComponent(me.region)}&id=${encodeURIComponent(me.name + '#' + me.tag)}`, hdr);
      if (r.ok) champ = otpChamp((await r.json()).report);
    } catch (e) { /* serveur ou cle Riot indisponible */ }
    put('atm-otp', { id, at: Date.now(), champ });
    return champ;
  }

  function show(hit, lp) {
    const link = `${EN ? '' : '/fr'}${lp.path}#${hit.id.toLowerCase()}`;
    const bar = document.createElement('div');
    bar.className = 'pa-bar';
    bar.setAttribute('role', 'status');
    bar.innerHTML = `<img src="/api/img/champion/${encodeURIComponent(hit.id)}.png" alt="">`
      + `<span>${TX(`Le patch ${esc(lp.patch)} modifie ${esc(hit.name)}, ton champion principal.`, `Patch ${esc(lp.patch)} changes ${esc(hit.name)}, your main champion.`)}</span>`
      + `<a href="${esc(link)}">${TX('Voir les changements', 'See the changes')}</a>`
      + `<button type="button">${TX('Fermer', 'Dismiss')}</button>`;
    bar.querySelector('button').addEventListener('click', () => { put('atm-patch-seen', lp.raw); bar.remove(); });
    const at = document.getElementById('banner') || document.querySelector('header');
    if (at) at.after(bar); else document.body.prepend(bar);
  }

  let busy = false;
  async function check() {
    if (busy || document.querySelector('.pa-bar')) return;
    const me = get('atm-me');
    if (!me || !me.name || !me.tag || !me.region) return;
    busy = true;
    try {
      // dernier patch d'abord (petit fichier) : pas de requete de profil si rien n'a change ou si le bandeau est ferme
      const lp = await (await fetch('/api/patch/latest', hdr)).json();
      if (!lp || !lp.raw || !(lp.champs || []).length || get('atm-patch-seen') === lp.raw) return;
      const champ = await mainChamp(me);
      if (!champ) return;
      const hit = lp.champs.find((c) => c.id.toLowerCase() === String(champ).toLowerCase());
      if (hit && get('atm-patch-seen') !== lp.raw && !document.querySelector('.pa-bar')) show(hit, lp);
    } catch (e) { /* pas de bandeau */ } finally { busy = false; }
  }

  // ---------------------------------------------------------------- filtres des pages /patch (type, poste, nom)
  function filter(form) {
    const root = form.closest('article') || document;
    const t = form.elements.t.value, r = form.elements.r.value, q = form.elements.q.value.trim().toLowerCase();
    root.querySelectorAll('table.pt tbody').forEach((tb) => {
      const keep = (!q || (tb.dataset.n || '').includes(q)) && (!r || tb.dataset.r === r);
      let any = false;
      tb.querySelectorAll('tr[data-t]').forEach((tr) => { const ok = keep && (!t || tr.dataset.t === t); tr.hidden = !ok; any = any || ok; });
      tb.hidden = !any;
    });
    root.querySelectorAll('section.pt-s').forEach((s) => { s.hidden = !s.querySelector('tbody:not([hidden])'); });
  }
  document.addEventListener('input', (e) => { const f = e.target.closest && e.target.closest('form[data-pf]'); if (f) filter(f); });
  document.addEventListener('submit', (e) => { if (e.target.matches && e.target.matches('form[data-pf]')) e.preventDefault(); });
  // sans script, les filtres restent caches (ils ne feraient rien) ; la page change de contenu sans recharger
  const reveal = () => document.querySelectorAll('form[data-pf][hidden]').forEach((f) => { f.hidden = false; });

  const start = () => {
    reveal();
    new MutationObserver(reveal).observe(document.getElementById('view') || document.body, { childList: true, subtree: false });
    check();
    addEventListener('atm-nav', check);
  };
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', start, { once: true }); else start();
})();
