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
  '@font-face { font-family: Mona; src: url(fonts/MonaSans-VF-wdth-opsz-wght.woff2) format("woff2"); font-weight: 200 900; font-stretch: 75% 125%; font-display: swap; }' +
  '@font-face { font-family: "Martian Mono"; src: url(fonts/MartianMono-latin.woff2) format("woff2"); font-weight: 100 800; font-display: swap; }</style>')
  .replaceAll('href="licenses/', 'href="https://github.com/volodya-rua/NetherFlow/blob/main/' + ABOUT + 'licenses/'); // (not on the website)
// the website's look (docs/index.html's): black, its colours and faces, its header with the record
const LOOK = `<meta name="theme-color" content="#000000">
<link rel="icon" href="logo/favicon.png" sizes="128x128">
<style>
:root { --bg: #000; --ink: #f5f5f7; --dim: #a1a1a6; --a: #f5f5f7; --hair: #1c1c1e; }
body { font: 400 clamp(16px, .4vw + 12px, 17px)/1.68 Mona, "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif; letter-spacing: -.006em; -webkit-font-smoothing: antialiased; }
main { padding: 112px 20px 96px; }
.bar { position: fixed; inset: 0 0 auto; z-index: 20; height: 64px; display: flex; align-items: center; padding: 0 clamp(20px, 3.2vw, 56px); background: #000; }
.mark { display: inline-flex; align-items: center; gap: 10px; color: var(--ink); font: 700 18px/1 Mona, sans-serif; font-stretch: 112%; letter-spacing: -.03em; text-decoration: none; }
.mark img { height: 36px; width: auto; }
.kicker { font: 500 15px/1.5 Mona, sans-serif; letter-spacing: 0; text-transform: none; color: var(--dim); }
h1 { font: 800 clamp(40px, 7vw, 72px)/1.04 Mona, sans-serif; font-stretch: 115%; letter-spacing: -.035em; margin: 8px 0 18px; text-wrap: balance; }
h2 { font: 800 clamp(29px, 4.4vw, 42px)/1.1 Mona, sans-serif; font-stretch: 112%; letter-spacing: -.03em; margin: 104px 0 8px; padding: 0; border: 0; scroll-margin-top: 92px; }
h3 { font: 700 19px/1.4 Mona, sans-serif; letter-spacing: -.012em; text-transform: none; color: var(--ink); margin: 40px 0 8px; }
a { color: var(--ink); text-decoration: underline; text-decoration-thickness: 1px; text-underline-offset: 4px; text-decoration-color: rgba(245, 245, 247, .45); }
a:hover { text-decoration-color: currentColor; }
:focus-visible { outline: 2px solid var(--ink); outline-offset: 4px; border-radius: 3px; }
::selection { background: var(--ink); color: #000; }
nav { gap: 10px 26px; margin: 24px 0 8px; font: 600 16px/1.4 Mona, sans-serif; letter-spacing: 0; text-transform: none; }
nav a { border: 0; padding: 0; }
.meta { font: 400 14px/1.6 Mona, sans-serif; }
.box { border: 0; border-radius: 18px; background: #0d0d0d; padding: 6px 24px; margin: 28px 0; }
table { font-size: 15px; }
th { font: 600 14px/1.4 Mona, sans-serif; letter-spacing: 0; text-transform: none; }
code { font: 400 .85em "Martian Mono", ui-monospace, monospace; color: var(--ink); overflow-wrap: anywhere; }
::-webkit-scrollbar { width: 12px; height: 12px; }
::-webkit-scrollbar-track, ::-webkit-scrollbar-corner { background: #000; }
::-webkit-scrollbar-thumb, ::-webkit-scrollbar-thumb:hover { background: #48484a; background-clip: padding-box; border: solid transparent; border-width: 0 2px; border-radius: 0; }
::-webkit-scrollbar-thumb:hover { background-color: #6e6e73; }
@media (max-width: 600px) { main { padding-top: 96px; } h2 { margin-top: 80px; } table, tbody { display: block; font-size: 13.5px; } tr { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); column-gap: 14px; border-bottom: 1px solid var(--hair); } th, td { padding: 8px 0; border: 0; overflow-wrap: anywhere; } tr > :first-child { grid-column: 1 / -1; padding-bottom: 0; color: var(--ink); font-weight: 600; } }
</style>
</head>`;
const HEADER = '<header class="bar"><a class="mark" href="./"><img src="logo/netherflow-record.webp" width="20" height="36" alt="">NetherFlow</a></header>\n<main>';
if (!s.includes('</head>') || !s.includes('<main>')) throw new Error(ABOUT + 'legal.html has no </head> or <main> any more: update tools/site-legal.js');
s = s.replace('</head>', () => LOOK).replace('<main>', () => HEADER);
fs.writeFileSync('docs/legal.html', s);
fs.copyFileSync('NOTICE', ABOUT + 'licenses/NetherFlow-NOTICE.txt'); // (the app's copy of the license's additional terms)
console.log('docs/legal.html written');
