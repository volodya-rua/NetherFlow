// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// node tools/pack_br.js <NetherFlow-<v>-windows-x64.exe>   writes <that>.br beside it, published with it: what the app's
// own update downloads (update.rs; less than half the size). Brotli at its best, a 16 MB window, Node's own zlib.
// Unpacked again and compared before it's written.
const fs = require('fs'), zlib = require('zlib');
const from = process.argv[2];
if (!from) throw new Error('usage: node pack_br.js <program.exe>');
const b = fs.readFileSync(from), c = zlib.constants;
const z = zlib.brotliCompressSync(b, { params: { [c.BROTLI_PARAM_QUALITY]: 11, [c.BROTLI_PARAM_LGWIN]: 24, [c.BROTLI_PARAM_SIZE_HINT]: b.length } });
if (!zlib.brotliDecompressSync(z).equals(b)) throw new Error('packed wrong: it does not unpack to the same bytes');
fs.writeFileSync(from + '.br', z);
console.log(`${from}.br: ${b.length} -> ${z.length} bytes`);
