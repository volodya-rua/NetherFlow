const TERMS = 'netherflow.terms', TERMS_VERSION = '2026-12-25.1'; // bump when the terms change: everyone is asked again (and run npm run site:legal for the website's copy)
if (store.get(TERMS) !== TERMS_VERSION) { $('consent').showModal(); placeWinctl(); }
// its usual port taken (see main.js): the library and settings are kept under that one, so here all looks new; said so
if (window.netherflowApp?.portMoved) setTimeout(() => { toast('Something else is using NetherFlow\'s port, so your library and settings aren\'t shown. Close it (or another NetherFlow) and open NetherFlow again.'); clearTimeout(toastTimer); toastTimer = setTimeout(() => $('toast').hidePopover(), 15000); }, 1500);
$('consent').addEventListener('cancel', e => e.preventDefault()); // Esc doesn't count as agreeing
$('agree').onclick = () => { store.set(TERMS, TERMS_VERSION); $('consent').close(); countAgreed(); resumeDownloads(); castInListen(); };
$('decline').onclick = () => {
  if (window.netherflowApp) netherflowApp.win('close');
  else if (native) Capacitor.Plugins.App.exitApp();
  else $('declined').hidden = false;
};
