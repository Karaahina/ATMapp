// Overlays facon DPM : plus de panneau, chaque widget est pose a son endroit sur l'ecran du jeu.
// La fenetre couvre tout l'ecran (transparente, traversee par la souris). Ctrl+P : mode edition,
// on glisse les widgets ou on veut ; les positions sont gardees dans les reglages (features.pos).
const HUD = [ // positions par defaut (= celles choisies en jeu le 4 decembre), en % de l'ecran : centre horizontal, haut
  ['timers', () => t('Objectifs', 'Objectives'), 82.92, 83.13],
  ['wp', () => t('Écart d\'or · victoire', 'Gold lead · win'), 90.78, 14.8],
  ['lanes', () => t('Écart d\'or par voie (Tab)', 'Gold lead per lane (Tab)'), 50.1, 12.34],
  ['buffs', () => t('Buffs Nashor / Ancien', 'Baron / Elder buffs'), 82.9, 78.3],
  ['bench', () => 'Benchmarking', 91.06, 6.63],
  ['skillup', () => t('Montée de compétence', 'Skill level-up'), 25.42, 94.26],
  ['alerts', () => 'Notifications', 47.38, 84.44],
];
const hudOn = () => !prefs.features || prefs.features.hud !== false;
function hudPos(id) {
  const d = HUD.find((h) => h[0] === id);
  const p = ((prefs.features || {}).pos || {})[id];
  return p && p.length === 2 ? p : [d[2], d[3]];
}
function hudApply() {
  const on = hudOn();
  document.body.classList.toggle('hud', on);
  HUD.forEach(([id, label]) => {
    const el = document.getElementById(id);
    if (!el) return;
    el.classList.toggle('hw', on);
    el.dataset.label = label();
    if (on) { const [x, y] = hudPos(id); el.style.left = x + '%'; el.style.top = y + '%'; } else { el.style.left = el.style.top = ''; }
  });
}
// barre du mode edition
const hudBar = document.createElement('div');
hudBar.id = 'hudbar';
function hudBarHtml() {
  hudBar.innerHTML = `<b>${t('Mode édition', 'Edit mode')}</b><span>${t('Glisse les overlays où tu veux sur l\'écran.', 'Drag the overlays anywhere on the screen.')}</span><button type="button" data-a="hud-reset">${t('Replacer par défaut', 'Reset to default')}</button><button type="button" data-a="hud-done">${t('Terminé (Ctrl+P)', 'Done (Ctrl+P)')}</button>`;
}
hudBarHtml();
document.getElementById('panel').appendChild(hudBar);
hudBar.addEventListener('click', (e) => {
  const a = e.target.closest('[data-a]');
  if (a && a.dataset.a === 'hud-reset') hudReset();
  if (a && a.dataset.a === 'hud-done') window.api.toggleMove();
});
function hudSave() { window.api.setPrefs(prefs); }
function hudReset() { prefs.features = prefs.features || {}; prefs.features.pos = {}; hudApply(); hudSave(); }
// glisser un widget (seulement en mode edition : la fenetre recoit alors la souris)
let hudDrag = null;
document.addEventListener('pointerdown', (e) => {
  if (!hudOn() || !document.body.classList.contains('move')) return;
  const el = e.target.closest('.hw');
  if (!el || e.target.closest('button')) return;
  e.preventDefault();
  const r = el.getBoundingClientRect();
  hudDrag = { el, dx: e.clientX - (r.left + r.width / 2), dy: e.clientY - r.top };
  el.setPointerCapture(e.pointerId);
});
document.addEventListener('pointermove', (e) => {
  if (!hudDrag) return;
  const x = Math.min(99, Math.max(1, ((e.clientX - hudDrag.dx) / window.innerWidth) * 100));
  const y = Math.min(97, Math.max(0, ((e.clientY - hudDrag.dy) / window.innerHeight) * 100));
  hudDrag.el.style.left = x.toFixed(2) + '%';
  hudDrag.el.style.top = y.toFixed(2) + '%';
});
document.addEventListener('pointerup', () => {
  if (!hudDrag) return;
  const el = hudDrag.el;
  hudDrag = null;
  prefs.features = prefs.features || {};
  prefs.features.pos = Object.assign({}, prefs.features.pos || {}, { [el.id]: [parseFloat(el.style.left), parseFloat(el.style.top)] });
  hudSave();
});
window.api.onPrefs(() => hudApply());
if (window.api.onHudReset) window.api.onHudReset(() => hudReset());
hudApply();
window.addEventListener('langchange', () => { hudBarHtml(); hudApply(); });
