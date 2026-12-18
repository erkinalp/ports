// The Node oracle for `text_font`'s layout: prints the FNV-1a 64 hash of `JSON.stringify(layoutText(...))` for the cases
// in the `layout_matches_the_js_under_node_byte_for_byte` test. Run with:
//   node tests/text_font_oracle.mjs /path/to/js-apps/partcraft/app/text-font.js /path/to/liberation-fonts/2.1.5
import fs from 'node:fs';
import { pathToFileURL } from 'node:url';

const js = process.argv[2] || '../../../js-apps/partcraft/app/text-font.js';
const dir = (process.argv[3] || new URL('../assets/liberation-fonts/2.1.5/', import.meta.url).pathname).replace(/\/?$/, '/');
const { parseFont, layoutText } = await import(pathToFileURL(js).href);
const faces = { sans: 'LiberationSans', serif: 'LiberationSerif', mono: 'LiberationMono' };
const style = (b, i) => (b && i ? 'BoldItalic' : b ? 'Bold' : i ? 'Italic' : 'Regular');
const cache = {};
const font = (family, bold, italic) => {
  const k = `${family}|${bold}|${italic}`;
  return cache[k] || (cache[k] = parseFont(new Uint8Array(fs.readFileSync(`${dir}${faces[family]}-${style(bold, italic)}.ttf`))));
};
const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const cases = [
  ['sans', false, false, 'H', 10, 'left', false, 0, false],
  ['sans', false, false, 'Hi', 10, 'left', false, 0, false],
  ['sans', false, false, 'AV', 12.5, 'left', true, 0, false],
  ['sans', true, false, '123', 8, 'center', false, 0, true],
  ['serif', false, true, 'Hello', 14, 'right', true, 5, false],
  ['mono', false, false, 'A\tB\nC', 9, 'left', false, 0, false],
  ['sans', false, false, 'AV', 10, 'left', true, -5, false],
];
for (const [family, bold, italic, text, size, align, kern, tracking, tabular] of cases) {
  const loops = layoutText(font(family, bold, italic), { text, size, align, kern, tracking, tabular });
  console.log(family, bold, italic, JSON.stringify(text), size, align, kern, tracking, tabular, '=>', hash(JSON.stringify(loops)));
}
