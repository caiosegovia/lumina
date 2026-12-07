// Runs inside the isolated real Tauri/WebView2 curation scenario.
import { expect } from '@playwright/test';
import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync, readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { deflateSync } from 'node:zlib';

export async function exercisePlaces({ page, invoke, root, audit }) {
  await page.getByRole('button', { name: 'Biblioteca', exact: true }).click();
  const library = page.getByRole('region', { name: 'Biblioteca centralizada' });
  await library.getByRole('button', { name: 'Explorar lugares e períodos' }).click();
  const places = library.getByRole('region', { name: 'Lugares do acervo' });
  await expect(places).toContainText('1 captura(s) com GPS e 0 sem GPS');
  await audit('library-places-world');
  const region = places.getByRole('group', { name: 'Regiões no mapa' }).getByRole('button').first();
  await region.click();
  await expect(places.getByRole('button', { name: 'Ver capturas desta região' })).toBeVisible();
  assert(await places.locator('.map-point circle').first().evaluate(circle => {
    const size = circle.getBoundingClientRect();
    return getComputedStyle(circle).vectorEffect === 'non-scaling-stroke' && size.width > 2 && size.width < 32;
  }), 'The zoomed map must keep markers and their borders at a usable screen size');
  const map = places.getByRole('img', { name: /Mapa das capturas/ });
  const beforeMove = await map.getAttribute('viewBox');
  await map.focus(); await page.keyboard.press('ArrowRight');
  await expect(map).not.toHaveAttribute('viewBox', beforeMove);
  await expect(places.getByRole('button', { name: 'Ver capturas da área visível' })).toBeEnabled();
  await region.click();
  await expect(places.getByRole('button', { name: 'Ver capturas desta região' })).toBeVisible();
  await audit('library-places-region');
  await page.setViewportSize({ width: 780, height: 1050 });
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.screenshot({ path: join(root, 'library-places-780.png'), fullPage: true });
  await page.setViewportSize({ width: 1400, height: 1050 });
  await places.getByText('Explorar períodos nesta área', { exact: true }).click();
  await places.getByRole('button', { name: /2024-01/ }).click();
  await expect(library).toContainText('Busca limitada à região escolhida no mapa');
  await expect(library.locator('.library-card')).toHaveCount(1);
  await library.getByText('Organizar tags, álbuns e nomes de equipamentos', { exact: true }).click();
  await library.getByLabel('Nome do álbum ou coleção').fill('Lugares QA');
  await library.getByRole('button', { name: 'Salvar busca atual como coleção' }).click();
  let collection;
  await expect.poll(async () => {
    collection = (await invoke('global_library_options')).albums.find(album => album.name === 'Lugares QA');
    return collection?.smart;
  }).toBe(true);
  await library.getByRole('button', { name: 'Limpar filtros' }).click();
  await expect(library.getByText(/Busca limitada à região/)).toHaveCount(0);
  await page.reload();
  await library.getByRole('combobox', { name: 'Álbum ou coleção', exact: true }).selectOption(collection.id);
  await expect(library.locator('.library-card')).toHaveCount(1);
  await expect(library.getByLabel('Nome, equipamento ou local')).toBeDisabled();
  assert.equal((await invoke('list_global_drive_runs')).length, 0);
}

function crc(bytes) {
  let value = 0xffffffff;
  for (const byte of bytes) {
    value ^= byte;
    for (let bit = 0; bit < 8; bit++) value = (value >>> 1) ^ ((value & 1) ? 0xedb88320 : 0);
  }
  return (value ^ 0xffffffff) >>> 0;
}
function chunk(name, data) {
  const body = Buffer.concat([Buffer.from(name), data]), out = Buffer.alloc(body.length + 8);
  out.writeUInt32BE(data.length); body.copy(out, 4); out.writeUInt32BE(crc(body), out.length - 4);
  return out;
}
function png(width, height, pixel) {
  const header = Buffer.alloc(13); header.writeUInt32BE(width); header.writeUInt32BE(height, 4); header[8] = 8; header[9] = 2;
  const pixels = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const values = pixel(x, y), offset = y * (width * 3 + 1) + 1 + x * 3;
    values.forEach((value, channel) => { pixels[offset + channel] = value; });
  }
  return Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', header), chunk('IDAT', deflateSync(pixels)), chunk('IEND', Buffer.alloc(0))]);
}

export async function exerciseVisualEvidence({ page, invoke, root, audit }) {
  const sourcePath = join(root, 'visual-source'); mkdirSync(sourcePath);
  const pattern = (x, y) => [Math.floor(x * 255 / 160), Math.floor(y * 255 / 120), (Math.floor(x / 16) * 25 + Math.floor(y / 12) * 11) % 255];
  writeFileSync(join(sourcePath, 'scene.png'), png(160, 120, pattern));
  writeFileSync(join(sourcePath, 'crop.png'), png(128, 96, (x, y) => pattern(x + 16, y + 12)));
  writeFileSync(join(sourcePath, 'color.png'), png(160, 120, (x, y) => pattern(x, y).map(value => Math.floor(value * .6 + 50))));
  const fingerprints = () => ['scene.png', 'crop.png', 'color.png'].map(name => createHash('sha256').update(readFileSync(join(sourcePath, name))).digest('hex'));
  const before = fingerprints();
  const source = await invoke('register_global_source', { path: sourcePath, name: 'Synthetic visual cases' });
  await invoke('start_global_inventory', { sourceId: source, resumeId: null });
  await expect.poll(async () => (await invoke('list_global_sources')).find(item => item.id === source)?.run?.state, { timeout: 30000 }).toBe('completed');
  const contents = (await invoke('list_global_contents', { sourceId: source, after: 0, duplicatesOnly: false })).items;
  const original = contents.find(item => item.filename === 'scene.png');
  for (const name of ['crop.png', 'color.png']) {
    const other = contents.find(item => item.filename === name);
    const review = await invoke('global_review', { contentId: original.id, after: 0, otherId: null });
    await invoke('change_global_review', { change: { expectedRevision: review.revision, contentId: original.id, otherId: other.id, relation: 'linked' } });
  }
  let review = await invoke('global_review', { contentId: original.id, after: 0, otherId: null });
  await invoke('change_global_review', { change: { expectedRevision: review.revision, contentId: original.id, decision: 'preserve' } });
  const plan = await invoke('create_global_plan', { sourceId: source });
  await expect.poll(async () => (await invoke('list_global_plans', { sourceId: source })).find(item => item.id === plan)?.state, { timeout: 30000 }).toBe('ready');
  await invoke('start_global_plan', { id: plan, approve: true });
  await expect.poll(async () => (await invoke('list_global_plans', { sourceId: source })).find(item => item.id === plan)?.state, { timeout: 30000 }).toBe('completed');
  for (const [name, classification] of [['crop.png', 'possible_crop'], ['color.png', 'color_change']]) {
    const other = contents.find(item => item.filename === name);
    const proposal = await invoke('global_version_proposal', { left: original.id, right: other.id });
    assert.equal(proposal.visual?.classification, classification); assert.equal(proposal.canReplace, false);
    await assert.rejects(invoke('replace_global_version', { expectedRevision: proposal.revision, previous: other.id, preferred: original.id, confirmed: true }), /Esta proposta/);
    await page.reload();
    await page.getByRole('button', { name: /Synthetic visual cases.*Análise concluída/ }).click();
    await page.getByRole('button', { name: 'Inventário de arquivos', exact: true }).click();
    await page.locator('button.global-content').filter({ hasText: original.filename }).click();
    await page.getByRole('button', { name: 'Escolher outro arquivo para comparar' }).click();
    await page.locator('button.global-content').filter({ hasText: other.filename }).click();
    const dialog = page.getByRole('dialog', { name: 'Comparar versões' });
    await expect(dialog.getByRole('region', { name: 'Indícios visuais das prévias' })).toContainText(proposal.visual.label);
    await expect(dialog.getByRole('button', { name: 'Substituir versão atual no catálogo' })).toHaveCount(0);
    await audit('visual-' + classification);
    await dialog.getByRole('button', { name: 'Fechar comparação', exact: true }).click();
  }
  const queue = await invoke('global_curation_queue', { sourceId: source, after: 0, reason: 'edits' });
  assert.equal(queue.items.length, 1);
  assert(queue.items[0].effects.every(effect => effect.decision === 'preserve'));
  assert.deepEqual(fingerprints(), before);
  assert.equal((await invoke('list_global_drive_runs')).length, 0);
}
