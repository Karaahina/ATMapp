// Onglets, blocs repliables et mode minimal. Les choix sont memorises dans les reglages (config.json).
const UI_TABS = ['all', 'teams', 'builds', 'buys'];
const UI_FOLDS = ['advice', 'feed', 'details'];
const uiGet = (k, d) => { const f = prefs.features || {}; return f[k] === undefined ? d : f[k]; };
function uiSet(k, v) {
  prefs.features = Object.assign({}, prefs.features, { [k]: v });
  window.api.setPrefs(prefs);
  applyLayout();
}

function applyLayout() {
  let tab = uiGet('ui_tab', 'all');
  if (!UI_TABS.includes(tab)) tab = 'all';
  const b = document.body;
  UI_TABS.forEach((t) => b.classList.toggle('tab-' + t, t === tab));
  document.querySelectorAll('#tabs [data-tab]').forEach((x) => x.classList.toggle('on', x.dataset.tab === tab));
  UI_FOLDS.forEach((k) => b.classList.toggle('fold-' + k, !!uiGet('fold_' + k, false)));
  const mini = !!uiGet('ui_mini', false);
  const was = b.classList.contains('mini');
  b.classList.toggle('mini', mini);
  const mb = document.getElementById('mini-b');
  mb.textContent = mini ? t('Complet', 'Full') : 'Mini';
  mb.classList.toggle('on', mini);
  if (mini && !was && last) layoutOnGame(last, lastMe); // affiche tout de suite la version mini
  if (typeof updateScrollbar === 'function') setTimeout(updateScrollbar, 0);
}

document.getElementById('tabs').addEventListener('click', (e) => {
  const t = e.target.closest('[data-tab]');
  if (t) uiSet('ui_tab', t.dataset.tab);
});
document.getElementById('panel').addEventListener('click', (e) => {
  const h = e.target.closest('.blk-h');
  if (h) uiSet('fold_' + h.dataset.fold, !uiGet('fold_' + h.dataset.fold, false));
});
document.getElementById('mini-b').addEventListener('click', () => uiSet('ui_mini', !uiGet('ui_mini', false)));
window.api.onPrefs(() => applyLayout());

// ---- Mode minimal : une ligne par equipe (champion, niveau, K/D/A), total des kills et des objets ----
let lastMiniHtml = '';
function layoutOnGame(game, me) {
  const el = document.getElementById('mini');
  if (!game || !game.allPlayers) { if (lastMiniHtml) { el.innerHTML = ''; lastMiniHtml = ''; } return; }
  if (!document.body.classList.contains('mini')) return; // rien a calculer si la version mini n'est pas affichee
  const order = ['ORDER', 'CHAOS'].concat([...new Set(game.allPlayers.map((p) => p.team))].filter((t) => t !== 'ORDER' && t !== 'CHAOS'));
  const arena = order.length > 2;
  const rows = order.map((tm, i) => {
    const ps = game.allPlayers.filter((p) => p.team === tm);
    if (!ps.length) return '';
    const kills = ps.reduce((n, p) => n + ((p.scores && p.scores.kills) || 0), 0);
    const gold = ps.reduce((n, p) => n + itemValue(p), 0);
    const label = arena ? `Duo ${i + 1}` : tm === 'ORDER' ? t('Bleue', 'Blue') : t('Rouge', 'Red');
    const cls = arena ? 'X' + (i % 4) : tm;
    return `<div class="mn-row ${cls}"><b class="mn-t">${label}<small>${kills} kills</small></b>${ps.map((p) => {
      const s = p.scores || {};
      return `<span class="mn-p${p.isDead ? ' dead' : ''}${me && pname(p) === me ? ' me' : ''}" title="${esc(pname(p))} · ${esc(p.championName)}"><span class="mn-c"><img src="${CDN}${ver}/img/champion/${champKey(p)}.png" alt=""><i>${p.level ?? 1}</i></span><em>${s.kills ?? 0}/<r>${s.deaths ?? 0}</r>/${s.assists ?? 0}</em></span>`;
    }).join('')}<span class="mn-g">${fmtK(gold)}</span></div>`;
  }).join('');
  if (rows !== lastMiniHtml) { el.innerHTML = rows; lastMiniHtml = rows; }
}

applyLayout();
window.addEventListener('langchange', () => { applyLayout(); lastMiniHtml = ''; if (last) layoutOnGame(last, lastMe); });
