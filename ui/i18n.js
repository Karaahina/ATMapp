// Langue de l'overlay (FR / EN). Reglage features.lang : 'fr', 'en' ou 'auto' (defaut).
// Auto : langue du client League (lue par le moteur), sinon celle de Windows.
// t('texte francais', 'English text') partout dans l'interface ; dans index.html, data-en / data-en-title.
let LANG = /^fr/i.test(navigator.language || '') ? 'fr' : 'en';
let LANG_AUTO = LANG, LANG_PREF = 'auto';
const t = (fr, en) => (LANG === 'en' ? en : fr);
const nf = (v) => (v || 0).toLocaleString(LANG === 'en' ? 'en-US' : 'fr-FR');
function i18nStatic(root) {
  (root || document).querySelectorAll('[data-en]').forEach((el) => {
    if (el.dataset.fr == null) el.dataset.fr = el.innerHTML;
    el.innerHTML = LANG === 'en' ? el.dataset.en : el.dataset.fr;
  });
  (root || document).querySelectorAll('[data-en-title]').forEach((el) => {
    if (el.dataset.frTitle == null) el.dataset.frTitle = el.title;
    el.title = LANG === 'en' ? el.dataset.enTitle : el.dataset.frTitle;
  });
  document.documentElement.lang = LANG;
}
function applyLang() {
  const want = LANG_PREF === 'fr' || LANG_PREF === 'en' ? LANG_PREF : LANG_AUTO;
  if (want === LANG) return;
  LANG = want;
  i18nStatic();
  window.dispatchEvent(new Event('langchange')); // chaque module redessine ses textes
}
document.addEventListener('DOMContentLoaded', () => i18nStatic());
window.api.onPrefs((p) => { LANG_PREF = (p && p.features && p.features.lang) || 'auto'; applyLang(); });
// langue du client League : le client peut s'ouvrir apres ATMapp, on la redemande jusqu'a l'avoir
(function askClient() {
  if (!window.api.clientLang) return;
  window.api.clientLang().then((l) => {
    if (l === 'fr' || l === 'en') { LANG_AUTO = l; applyLang(); } else setTimeout(askClient, 60000);
  }).catch(() => setTimeout(askClient, 60000));
})();
