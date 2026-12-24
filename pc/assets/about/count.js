// ---------- the install count (Count me once: in "Before you press play", and Settings › Privacy) ----------
// Roughly how many installs NetherFlow has, for the README's badge: with Count me once ticked when the terms are agreed
// to, this install adds 1 to a single number on NetherFlow's relay (relay/worker.js: POST /c), once. The request is
// empty: no version, platform, language, time or identifier, and no headers or credentials of its own; nothing's kept
// here but how it went. Ticked to start with, except in a build signed by someone else (an app store's, F-Droid's:
// UpdatePlugin.ours), where nothing's sent till it's ticked; unticked once, it stays unticked. Only NetherFlow as people
// install it counts: the desktop app packaged (not run from the source, a test harness or a CI machine, nor on a moved
// port, whose storage isn't its own: it'd count again — main.js), and an APK that isn't a debug build. Anywhere else the
// box and the row are there to try, and nothing is sent. The relay not reached: tried once more the next time NetherFlow
// starts, then left (Settings' button tries again).
const COUNT_URL = 'https://netherflow-relay.netherflow.workers.dev/c', COUNTED = 'netherflow.counted'; // ('1' counted · 'no' unticked · 'retry' once more)
const countGoes = window.netherflowApp ? !!netherflowApp.release && !netherflowApp.portMoved : native && !Capacitor.DEBUG;
let counting = null; // (the request on its way: never two)
function countOnce(last) { // → whether it's counted
  if (!countGoes || store.get(COUNTED) === '1') return Promise.resolve(store.get(COUNTED) === '1');
  return counting ||= fetch(COUNT_URL, { method: 'POST', signal: AbortSignal.timeout(15000) }).then(r => r.ok, () => false).then(ok => {
    store.set(COUNTED, ok ? '1' : last ? '' : 'retry'); counting = null; renderTextPanel(); return ok;
  });
}
// the box as it starts — a phone's once its app says whose signature it has (till then, unticked) — never changed after
// a finger's been on it; and the words above it, which say how it starts
const countSaid = $('countSay').textContent; // (NetherFlow's own builds')
// (counted already: the box hidden and no word about unticking it — Legal)
const COUNTED_SAY = "This install has already been counted once, with nothing about you. It isn't counted again.";
const countBox = fdroid => {
  $('countSay').textContent = store.get(COUNTED) === '1' ? COUNTED_SAY : fdroid ? 'Count me once, off unless you tick it, adds 1 to a public count.' : countSaid;
  if (!$('countMe').dataset.touched) $('countMe').checked = !fdroid && store.get(COUNTED) !== 'no';
};
$('countMe').closest('label').hidden = store.get(COUNTED) === '1'; // (counted: nothing to choose)
if (store.get(COUNTED) === '1') $('countSay').textContent = COUNTED_SAY;
$('countMe').onchange = () => { $('countMe').dataset.touched = 1; };
$('countMe').onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); $('countMe').click(); } }; // (a TV remote's middle button, which a box doesn't take)
countBox(native);
Upd?.info().then(i => countBox(!i.ours), () => {});
function countAgreed() { if ($('countMe').checked) countOnce(); else if (store.get(COUNTED) !== '1') store.set(COUNTED, 'no'); } // (Agree: counted only if it's still ticked)
// the try that didn't get through: once more, a little after this start (offline: at the next start that isn't)
if (store.get(COUNTED) === 'retry') setTimeout(() => { if (navigator.onLine && store.get(TERMS) === TERMS_VERSION) countOnce(true); }, 15000);
function countRow() { // Settings › Privacy (in Classic too: it's where Count me once is found again)
  const counted = store.get(COUNTED) === '1';
  return settingRow('Privacy', [counted ? 'Counted once' : 'Count me once'], counted ? 'Counted once' : '', counted ? () => {} : async () => {
    if (!countGoes) toast('Not counted: NetherFlow run from its source, or a test build, never counts');
    else if (!await countOnce()) toast('Not counted: NetherFlow\'s relay couldn\'t be reached. It tries once more the next time NetherFlow opens.', 6000);
  }, counted ? 'This install added 1 to NetherFlow\'s public count of installs, with nothing about you. It isn\'t counted again.'
    : 'Not counted. Count me once adds 1 to NetherFlow\'s public count of installs, once, with nothing about you.');
}
