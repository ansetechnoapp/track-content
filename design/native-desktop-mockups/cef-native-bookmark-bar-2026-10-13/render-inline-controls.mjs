import {readFile,writeFile} from 'node:fs/promises';
import path from 'node:path';
import sharp from 'sharp';
const folder=path.resolve('design/native-desktop-mockups/cef-native-bookmark-bar-2026-10-13');
const baseline=await readFile('work/gui-diagnostics/native-chrome-viewport-right-2026-10-13/initial.png');
const browser=await sharp(baseline).extract({left:800,top:263,width:800,height:717}).png().toBuffer();
const data=bytes=>`data:image/png;base64,${bytes.toString('base64')}`;
const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="980"><image href="${data(baseline)}" width="1600" height="980"/>
<rect x="932" y="146" width="668" height="117" fill="#f5f7ef"/><rect x="800" y="180" width="132" height="83" fill="#f5f7ef"/>
<g font-family="Segoe UI" font-size="12" fill="#4d5960"><rect x="934" y="148" width="157" height="25" rx="2" fill="#e7e9e7" stroke="#cbd2d6"/><text x="942" y="165">Sélectionner les médias</text><rect x="1099" y="148" width="83" height="25" rx="2" fill="#e7e9e7" stroke="#cbd2d6"/><text x="1107" y="165">Importer (0)</text><rect x="1190" y="148" width="121" height="25" rx="2" fill="#e7e9e7" stroke="#cbd2d6"/><text x="1198" y="165">Choisir un projet</text></g>
<rect x="987" y="186" width="613" height="794" fill="#245a9a"/><image href="${data(browser)}" x="800" y="186" width="800" height="717"/>
</svg>`;
await writeFile(path.join(folder,'inline-native-target.svg'),svg);
await sharp(Buffer.from(svg)).png().toFile(path.join(folder,'inline-native-target.png'));
