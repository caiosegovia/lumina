// Reopen the UX test catalog using the actual installed executable.
import {launchBeta,qaRoot,expect} from './beta-native-utils.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';

const root=qaRoot(process.argv[2]);
assert(JSON.parse(readFileSync(join(root,'result.json'),'utf8')).passed);
const errors=[];
let native;
try {
  native=await launchBeta({exe:resolve(process.env.LUMINA_TEST_EXE),profile:join(root,'profile'),webview:join(root,'webview'),errors});
  const {page,invoke}=native;
  const request={after:0,filter:{text:'',favorites:false,hasGps:false},albumId:null};
  assert.equal((await invoke('list_known_library',{request,scope:'all'})).items.length,8);
  assert.equal((await invoke('list_known_library',{request,scope:'archived'})).items.length,7);
  assert.equal((await invoke('list_known_library',{request,scope:'review'})).items.length,1);
  await expect(page.locator('.library-card')).toHaveCount(8);
  await page.setViewportSize({width:1400,height:900});
  await page.locator('.library-card .photo-open').first().click();
  const photo=page.getByRole('dialog',{name:'Mídia da biblioteca'}).getByRole('img',{name:/Prévia de/});
  await expect(photo).toBeVisible();
  const bounds=await photo.boundingBox();
  assert(bounds.y+bounds.height<900,'The full preview should fit in the window');
  await page.screenshot({path:join(root,'10-viewer.png'),fullPage:true});
  await page.keyboard.press('Escape');
  await page.getByRole('button',{name:'Configurações',exact:true}).click();
  await expect(page.getByRole('dialog',{name:'Configurações'})).toContainText('0.30.0-beta.3');
  await page.keyboard.press('Escape');
  assert.deepEqual(errors,[]);
  await native.quit();native=undefined;
  const result={passed:true,reopenedCatalog:true,captures:8,copied:7,pending:1,version:'0.30.0-beta.3',errors};
  writeFileSync(join(root,'restart-result.json'),JSON.stringify(result,null,2));
  console.log(JSON.stringify(result));
} finally {if(native)await native.kill();}
