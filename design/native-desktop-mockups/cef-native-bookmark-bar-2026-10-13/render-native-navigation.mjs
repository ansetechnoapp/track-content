import {readFile,writeFile} from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import sharp from 'sharp';
const folder=path.dirname(fileURLToPath(import.meta.url));
const root=path.resolve(folder,'../../..');
const baseline=await readFile(path.join(root,'work/gui-diagnostics/native-chrome-owner-render-2026-10-13/initial.png'));
const native=await sharp(baseline).extract({left:994,top:398,width:599,height:568}).png().toBuffer();
const data=b=>`data:image/png;base64,${b.toString('base64')}`;
const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="960">
<image href="${data(baseline)}" width="1600" height="980"/>
<rect x="932" y="144" width="125" height="36" fill="#f5f7ef"/>
<rect x="800" y="180" width="800" height="36" fill="#f5f7ef"/>
<g font-family="Segoe UI" font-size="12" fill="#4d5960">
<rect x="802" y="185" width="163" height="25" rx="2" fill="#e7e9e7" stroke="#cbd2d6"/><text x="811" y="202">Sélectionner les médias</text>
<rect x="973" y="185" width="83" height="25" rx="2" fill="#e7e9e7" stroke="#cbd2d6"/><text x="981" y="202">Importer (0)</text></g>
<rect x="987" y="358" width="613" height="622" fill="#245a9a"/>
<image href="${data(native)}" x="987" y="358" width="613" height="582"/>
</svg>`;
await writeFile(path.join(folder,'native-navigation-target.svg'),svg);
await sharp(Buffer.from(svg)).png().toFile(path.join(folder,'native-navigation-target.png'));
