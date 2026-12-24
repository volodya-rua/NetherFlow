// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The website's copy of the in-app Terms, Privacy & Licenses page (docs/legal.html), so the policy has a public address
// that shows as a page, not as source. Run it after changing pc/assets/about/legal.html or NOTICE:  node tools/site-legal.js
const fs = require('fs');
const ABOUT = 'pc/assets/about/';
const FONTS = '<link rel="stylesheet" href="fonts/fonts.css">';
let s = fs.readFileSync(ABOUT + 'legal.html', 'utf8');
if (!s.includes(FONTS)) throw new Error(ABOUT + 'legal.html no longer links fonts/fonts.css: update tools/site-legal.js');
s = s.replaceAll('href="licenses/crates.txt"', 'href="https://github.com/volodya-rua/NetherFlow/tree/main/pc/assets/about/licenses"'); // (the app opens its own platform's list; the website, the folder with all three)
s = s.replace(FONTS, '<style>' + // (the website's own copies of the two typefaces the page uses)
  '@font-face { font-family: "Instrument Serif"; src: url(fonts/InstrumentSerif-400i-latin.woff2) format("woff2"); font-style: italic; font-display: swap; }' +
  '@font-face { font-family: "Martian Mono"; src: url(fonts/MartianMono-latin.woff2) format("woff2"); font-weight: 100 800; font-display: swap; }</style>')
  .replaceAll('href="licenses/', 'href="https://github.com/volodya-rua/NetherFlow/blob/main/' + ABOUT + 'licenses/'); // (not on the website)
fs.writeFileSync('docs/legal.html', s);
fs.copyFileSync('NOTICE', ABOUT + 'licenses/NetherFlow-NOTICE.txt'); // (the app's copy of the license's additional terms)
console.log('docs/legal.html written');
