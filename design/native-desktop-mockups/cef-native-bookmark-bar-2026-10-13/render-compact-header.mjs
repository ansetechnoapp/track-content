import {readFile,writeFile} from 'node:fs/promises';
import path from 'node:path';
import sharp from 'sharp';
const folder=path.resolve('design/native-desktop-mockups/cef-native-bookmark-bar-2026-10-13');
const baseline=await readFile('work/gui-diagnostics/native-chrome-cropped-right-v2-2026-10-13/initial.png');
const strip=await sharp(baseline).extract({left:800,top:358,width:800,height:429}).png().toBuffer();
const project=await sharp(baseline).extract({left:800,top:256,width:123,height:29}).png().toBuffer();
const data=bytes=>`data:image/png;base64,${bytes.toString('base64')}`;
const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="787"><image href="${data(baseline)}" width="1600" height="980"/>
<rect x="800" y="213" width="800" height="574" fill="#f5f7ef"/><image href="${data(project)}" x="800" y="220" width="123" height="29"/>
<rect x="987" y="263" width="613" height="524" fill="#245a9a"/><image href="${data(strip)}" x="800" y="263" width="800" height="429"/>
</svg>`;
await writeFile(path.join(folder,'compact-native-target.svg'),svg);
await sharp(Buffer.from(svg)).png().toFile(path.join(folder,'compact-native-target.png'));
