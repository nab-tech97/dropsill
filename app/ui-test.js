// Tests the interface in Chromium with a fake bridge: node ui-test.js OUTDIR
const { chromium } = require('playwright'), path = require('path'), OUT = process.argv[2];
(async () => {
  const b = await chromium.launch(), newPage = b.newPage.bind(b); let failures = 0;
  const check = (n, ok, x = '') => { if (!ok) failures++; console.log(ok ? 'PASS' : 'FAIL', n, x); };
  await Promise.all(['dark', 'light'].map(async theme => {
    const p = await newPage({ viewport: { width: 384, height: 584 }, deviceScaleFactor: 2, colorScheme: theme }); p.setDefaultTimeout(5000);
    p.on('pageerror', e => check('page error', false, e.message));
    await p.addInitScript(() => {
      const L = {}; window.P = []; window.send = (n, d) => L[n]({ payload: d }); window.answer = {};
      window.__TAURI__ = { core: { invoke: async (n, a) => { P.push([n, a]); const j = answer[n]; if (j === undefined) return; const v = typeof j === 'function' ? await j(a) : j; if (v?.error) throw v.error; return v; } },
        event: { listen: (n, f) => { L[n] = f; } } };
    });
    await p.goto('file://' + path.resolve(__dirname, 'ui/index.html'));
    const background = theme === 'dark' ? 'linear-gradient(120deg,#16204A,#4A6BE0,#3B2A5C)' : 'repeating-linear-gradient(0deg,#fff 0 20px,#bcc4d6 20px 26px)';
    await p.addStyleTag({ content: `html{background:${background}!important}` });
    const shot = async n => { await p.waitForTimeout(350); await p.screenshot({ path: `${OUT}/${n}-${theme}.png` }); };
    const k = (f, a) => p.evaluate(f, a), click = s => p.click(s);
    const image = await k(() => { const c = document.createElement('canvas'); c.width = 48; c.height = 70; const g = c.getContext('2d'); g.fillStyle = '#4A6BE0'; g.fillRect(0, 0, 48, 70); g.fillStyle = '#E4775F'; g.fillRect(20, 30, 28, 20); return c.toDataURL(); });
    const S = { paths: ['C:\\a\\Cover-letter.pdf'], name: 'Cover-letter', total: 8.4e6, kind: 'pdf', image, plain: false };
    const begin = () => k(s => send('drag-start', s), S), dd = (type, x, y) => k(d => send('drag-move', d), { type, position: { x: x * 2, y: y * 2 } });
    await k(() => { answer.open = async a => { for (const [m, u] of [['small', 7e5], ['balanced', 1.6e6], ['sharp', 4.2e6]]) send('estimate', { turn: a.turn, mode: m, size: u }); return { n: 1, name: 'Cover-letter', total: 8.4e6, kind: 'pdf', ready: true }; };
      answer.compress = () => new Promise(r => { window.finish = r; }); });
    await begin(); await shot('1-tab');
    await dd('over', 350, 280); await shot('2-pick'); check('estimate is shown', (await p.innerText('[data-mode=small]')).includes('about 700 KB'));
    const r = await p.locator('[data-mode=small]').boundingBox(); await dd('over', r.x + 40, r.y + 40); await shot('3-highlight');
    check('highlight follows the cursor', await p.locator('.box.active').getAttribute('data-mode') === 'small');
    await dd('leave', 0, 0); await p.waitForTimeout(250); check('back to the tab when moving away', await p.isVisible('#tab'));
    await dd('over', 350, 280); await dd('drop', r.x + 40, r.y + 40); await k(() => { send('drag-done'); send('progress', .6); }); await shot('4-working');
    check('dropping on a box starts right away', await k(() => P.some(x => x[0] === 'compress' && x[1].mode === 'small')));
    await k(() => finish({ status: 'result', after: 962000, before: 8.4e6, file: ['Cover-letter small.pdf'] })); await shot('5-result');
    await p.waitForTimeout(400); check('the result stays open', await p.isVisible('#out'));
    await p.hover('#out'); await p.mouse.down(); await p.mouse.move(100, 200, { steps: 4 }); await p.mouse.up(); check('drag out is called once', await k(() => P.filter(x => x[0] === 'drag_out').length === 1));
    await click('[data-action=redo]'); await click('[data-mode=limit]'); await shot('6-limit');
    check('typing is allowed', await k(() => P.filter(x => x[0] === 'typing').at(-1)[1].allowed));
    await p.fill('#other', '200'); await p.keyboard.press('Enter'); check('typed size is used', await k(() => P.at(-1)[1].kb === 200 || P.some(x => x[1]?.kb === 200)));
    await k(g => finish({ status: 'blurry', after: 195000, before: 8.4e6, file: [], suggestion: 1e6, sample: g }), image); await shot('7-blurry');
    await click('.primary'); check('suggestion is used', await k(() => P.filter(x => x[0] === 'compress').at(-1)[1].kb === 1000));
    await k(() => finish({ status: 'missed', after: 306000, before: 8.4e6, file: [], changed: true })); await shot('8-missed');
    await k(() => { answer.save = { status: 'result', after: 306000, before: 8.4e6, file: ['x.pdf'] }; }); await click('.primary'); check('saved', await p.isVisible('#out'));
    await click('.close'); check('closed', await p.isHidden('#panel'));
    // cancel halfway; the old answer must not appear afterwards
    await begin(); await dd('drop', 350, 280); await click('[data-mode=sharp]'); await click('[data-action=cancel]'); await k(() => finish({ status: 'result', after: 1, before: 2, file: ['y'] })); await p.waitForTimeout(50);
    check('cancel goes back to the choices', await p.isVisible('[data-mode=sharp]')); await click('.close');
    await begin(); await k(() => send('drag-done')); await p.waitForTimeout(650); check('tab disappears when dropped elsewhere', await p.isHidden('#tab'));
    await k(() => { answer.open = { error: 'locked' }; }); await begin(); await dd('over', 350, 280); await p.waitForTimeout(50); await dd('drop', 350, 280); await shot('9-locked'); check('locked PDF is explained', (await p.innerText('#content')).includes('locked'));
    // large file: dropped before it has been read
    await click('.close'); await k(() => { answer.open = () => new Promise(r => { window.opened = r; }); }); await begin(); await dd('over', 350, 280); await dd('drop', r.x + 40, r.y + 40); const n = await k(() => P.filter(x => x[0] === 'compress').length);
    await k(() => opened({ n: 1, name: 'Large', total: 9e8, ready: true })); await p.waitForTimeout(50); check('waits for a large file, then runs', await k(n => P.filter(x => x[0] === 'compress').length === n + 1, n)); await click('[data-action=cancel]'); await click('.close');
    await k(g => send('welcome', { autostart: false, image: g }), image); await shot('10-welcome');
    await click('.close'); await k(s => send('picked', { ...s, name: 'A very long file name that does not fit in the small panel.<b>', plain: true }), S); await shot('11-long');
    check('long name does not widen the panel', await k(() => content.scrollWidth <= content.clientWidth));
    // Images
    await click('.close'); await k(g => { answer.open = async a => { for (const [m, u] of [['small', 183e3], ['balanced', 505e3], ['sharp', 5.2e6]]) send('estimate', { turn: a.turn, mode: m, size: u }); return { n: 1, name: 'IMG_2041', total: 5.2e6, kind: 'image', mini: g, ready: true }; }; }, image);
    await k(s => send('picked', { ...s, paths: ['C:\\a\\IMG_2041.png'], name: 'IMG_2041', total: 5.2e6, kind: 'image' }), S); await shot('12-photo'); check('pointless level is marked', (await p.innerText('[data-mode=sharp]')).includes('no smaller'));
    await click('[data-mode=limit]'); await shot('13-limit-photo'); check('limits for images', await p.isVisible('[data-kb="100"]')); await click('[data-kb="100"]');
    await k(g => finish({ status: 'blurry', after: 98000, before: 5.2e6, file: [], suggestion: 15e4, sample: g }), image); await shot('14-blurry'); check('image warning', (await p.innerText('#content')).includes('blurry'));
    await click('.primary'); await k(() => finish({ status: 'result', after: 183000, before: 5.2e6, file: ['IMG_2041 small.jpg'], note: 'PNG photos are saved as JPG, which is much smaller.' })); await shot('15-result-photo'); await click('.close');
    await k(() => { answer.open = { error: 'animated' }; }); await k(s => send('picked', { ...s, kind: 'mixed', paths: ['a', 'b'] }), S); await shot('16-animated'); check('animated image is explained', (await p.innerText('#content')).includes('Animated'));
    // Merge PDFs
    await click('.close'); const D = { 'C:\\a\\2 Diploma.pdf': 2, 'C:\\a\\10 Certificate.pdf': 4, 'C:\\a\\1 Job application letter with a long name.pdf': 1, 'C:\\b\\ID card.pdf': 1 };
    await k(D => { answer.open = async () => ({ n: 3, total: 4.1e6, kind: 'pdf', ready: true }); answer.list = async a => a.paths.map(j => ({ path: j, name: j.split('\\').pop().replace('.pdf', ''), ...(D[j] ? { pages: D[j] } : { error: 'locked' }) })); answer.merge = () => new Promise(r => { window.finish = r; }); }, D);
    const J = Object.keys(D), name = () => p.locator('.row .name').allInnerTexts(), brief = async () => (await name()).map(s => s.split(' ')[0]).join();
    await k(s => send('drag-start', s), { ...S, paths: J.slice(0, 3), total: 4.1e6 }); await dd('over', 350, 280); await p.waitForTimeout(250);
    const q = await p.locator('[data-mode=merge]').boundingBox(); await dd('over', q.x + 50, q.y + 20); await shot('20-pick-merge'); check('merge box is highlighted', await p.locator('.box.active').getAttribute('data-mode') === 'merge');
    await dd('drop', q.x + 50, q.y + 20); await k(() => send('drag-done')); await shot('21-list'); check('sorted by name, numbers in order', await brief() === '1,2,10', await brief());
    await p.waitForTimeout(400); check('list stays open', await p.isVisible('.list'));
    const br = n => p.locator('.row').nth(n).boundingBox(); let x = await br(2);
    await p.mouse.move(x.x + 20, x.y + 25); await p.mouse.down(); await p.mouse.move(x.x + 22, x.y - 85, { steps: 8 }); await shot('22-moving'); await p.mouse.up(); check('row dragged up', await brief() === '10,1,2', await brief());
    await p.focus('.row[data-i="0"]'); await p.keyboard.press('ArrowDown'); check('moved with the arrow key', await brief() === '1,10,2', await brief());
    await k(j => send('drag-add', { paths: j }), ['C:\\b\\photo.jpg']); await dd('over', 250, 300); await dd('drop', 250, 300); check('images stay out of the list', (await name()).length === 3);
    await k(j => send('drag-add', { paths: j }), ['C:\\b\\Secret.pdf', J[3]]); await dd('over', 250, 300); await shot('23-adding'); await dd('drop', 250, 300); await k(() => send('drag-done')); await shot('24-added');
    check('added at the bottom, the locked one is named', await brief() === '1,10,2,ID' && (await p.innerText('#content')).includes('Secret was skipped because it needs a password'), await brief());
    await p.waitForTimeout(400); await p.hover('.row[data-i="1"]'); await shot('25-remove'); await click('[data-remove="1"]'); check('one file removed', await brief() === '1,2,ID');
    await click('[data-action=mergeNow]'); await k(() => send('progress', .4)); await shot('26-working'); check('order is sent', await k(() => P.filter(x => x[0] === 'merge').at(-1)[1].paths.map(s => s.split('\\').pop()[0]).join('')) === '12I');
    await click('[data-action=cancel]'); check('cancel goes back to the list', (await name()).length === 3); await click('[data-action=mergeNow]');
    await k(() => finish({ status: 'result', after: 1.23e6, before: 1.4e6, pages: 4, file: ['1 Job application letter with a long name merged.pdf'] })); await shot('27-result'); await click('[data-action=redo]'); check('Redo goes back to the list', (await name()).length === 3);
    await k(j => send('add', j), [...J, ...J]); await k(() => { k.list[0].signed = true; k.info = 'A file name that is rather long for one line was skipped because it needs a password.'; show('merge'); }); await shot('28-many'); check('long list fits', await k(() => panel.offsetHeight <= innerHeight - 16), await k(() => panel.offsetHeight)); await click('.close');
    await k(() => { answer.list = async a => a.paths.map(j => ({ path: j, name: 'Cover-letter', pages: 12 })); }); await k(s => send('picked', s), S); await k(() => { answer.open = async () => ({ n: 1, name: 'Document', total: 9e5, kind: 'pdf', ready: true }); }); await click('[data-mode=merge]'); await p.waitForTimeout(50); await shot('29-one'); check('one PDF: button waits', await p.isDisabled('[data-action=mergeNow]')); await click('.close');
    // Split a PDF
    await k(() => { const page = i => { const c = document.createElement('canvas'), wide = i % 5 === 4; c.width = wide ? 168 : 119; c.height = wide ? 119 : 168; const g = c.getContext('2d'); g.fillStyle = '#fff'; g.fillRect(0, 0, 168, 168); g.fillStyle = '#39415a'; for (let y = 14; y < c.height - 12; y += 8) g.fillRect(12, y, (c.width - 24) * (.55 + ((y * 7 + i * 13) % 40) / 90), 3); g.fillStyle = ['#4A6BE0', '#E4775F', '#1E9E6A'][i % 3]; g.fillRect(12, 40, 40, 30); return c.toDataURL(); };
      answer.leaves = { pages: 24, signed: false }; answer.picture = async a => a.page === 3 ? { error: 'damaged' } : page(a.page); answer.split = () => new Promise(r => { window.finish = r; }); });
    await begin(); await dd('over', 350, 280); await p.waitForTimeout(250); const z = await p.locator('[data-mode=split]').boundingBox(); await dd('over', z.x + 40, z.y + 20); await shot('40-pick-split');
    check('split box is highlighted', await p.locator('.box.active').getAttribute('data-mode') === 'split'); await dd('drop', z.x + 40, z.y + 20); await k(() => send('drag-done')); await p.waitForTimeout(500); await shot('41-pages');
    const go = () => p.innerText('[data-action=splitNow]'), text = () => p.inputValue('#numbers'), sent = () => k(() => P.filter(x => x[0] === 'split').at(-1)[1]);
    check('nothing picked: button waits', await p.isDisabled('[data-action=splitNow]') && await go() === 'Pick pages first');
    check('only pages in view get a picture', await k(() => P.filter(x => x[0] === 'picture').length < 16), await k(() => P.filter(x => x[0] === 'picture').length)); check('the text field has the cursor', await k(() => document.activeElement.id === 'numbers'));
    await click('[data-leaf="1"]'); await click('[data-leaf="2"]'); await click('[data-leaf="5"]'); await shot('42-picked'); check('clicks appear as text', await text() === '1-2, 5' && await go() === 'Extract 3 pages', await text());
    await click('[data-leaf="2"]'); check('a second click removes a page', await text() === '1, 5'); await click('[data-leaf="7"]'); await p.click('[data-leaf="9"]', { modifiers: ['Shift'] }); check('Shift picks a range', await text() === '1, 5, 7-9', await text());
    await p.fill('#numbers', '20 - 22,3'); await p.waitForTimeout(400); await shot('43-typed'); check('typing picks pages', await p.locator('.leaf[aria-pressed=true]').count() === 4 && await go() === 'Extract 4 pages');
    await p.fill('#numbers', '3, 99'); await shot('44-bad'); check('a page that does not exist is explained', await p.isDisabled('[data-action=splitNow]') && (await go()).includes('24 pages'));
    for (const [t, want] of [['8-6', '6-8'], ['1;2 3', '1-3'], ['0', null], ['x', null], ['5-', null], ['', '']]) { const g = await k(t => { const v = parsePages(t, 24); return v && pagesText(v); }, t); check(`reads "${t}"`, g === want, g); }
    await p.fill('#numbers', ''); await click('[data-action=each]'); check('one file per page, nothing picked: all pages', await go() === 'Split into 24 files'); await p.fill('#numbers', '2-4'); check('one file per page for some pages', await go() === 'Split into 3 files'); await shot('45-each');
    await p.keyboard.press('Enter'); await shot('46-working'); check('pages are sent', JSON.stringify(await sent()) === JSON.stringify({ path: S.paths[0], pages: [2, 3, 4], each: true }));
    await click('[data-action=cancel]'); check('cancel keeps the picked pages', await text() === '2-4'); await click('[data-action=splitNow]'); await k(() => finish({ status: 'result', after: 1.4e6, before: 8.4e6, pages: 3, folder: 'Cover-letter pages', file: ['a', 'b', 'c'] })); await shot('47-result-each'); check('result names the folder', (await p.innerText('#out')).includes('Cover-letter pages'));
    await click('[data-action=redo]'); await click('[data-action=each]'); await click('[data-action=splitNow]'); await k(() => finish({ status: 'result', after: 1.2e6, before: 8.4e6, pages: 3, file: ['Cover-letter pages 2-4.pdf'] })); await shot('48-result-split'); await click('.close');
    await k(() => { answer.leaves = { pages: 1 }; }); await k(s => send('picked', s), S); await click('[data-mode=split]'); await p.waitForTimeout(100); await shot('49-single'); check('a single page is explained', (await p.innerText('#content')).includes('just one page')); await click('.close');
    await k(() => { answer.leaves = { pages: 5000 }; }); await k(s => send('picked', s), S); const t0 = Date.now(); await click('[data-mode=split]'); await p.waitForSelector('.leaf'); await p.fill('#numbers', '4000-5000'); check('5000 pages stay quick', Date.now() - t0 < 2500 && await go() === 'Extract 1001 pages', Date.now() - t0 + ' ms'); await click('.close');
    // Images to PDF
    await k(g => { answer.open = async a => ({ n: a.paths.length, name: 'IMG_2041', total: 5.2e6, kind: 'image', mini: g, ready: true }); answer.list = async a => a.paths.map(j => ({ path: j, name: j.split('\\').pop().replace(/\.\w+$/, ''), ...(j.includes('moving') ? { error: 'animated' } : { size: 2.4e6, mini: g }) })); answer.album = () => new Promise(r => { window.finish = r; }); }, image);
    const G = ['C:\\a\\IMG_2050.jpg', 'C:\\a\\IMG_2041.jpg', 'C:\\a\\Scan 3.png'], I = { ...S, paths: G, name: 'IMG_2050', kind: 'image', total: 7.2e6 };
    await k(s => send('drag-start', s), I); await dd('over', 350, 280); await p.waitForTimeout(250); const u = await p.locator('[data-mode=album]').boundingBox(); await dd('over', u.x + 60, u.y + 20); await shot('50-pick-images'); check('PDF box is highlighted', await p.locator('.box.active').getAttribute('data-mode') === 'album');
    await dd('drop', u.x + 60, u.y + 20); await k(() => send('drag-done')); await shot('51-images'); check('images listed by name', (await name()).join() === 'IMG_2041,IMG_2050,Scan 3', (await name()).join());
    await p.focus('.row[data-i="0"]'); await p.keyboard.press('ArrowDown'); await k(j => send('drag-add', { paths: j }), ['C:\\b\\x.pdf']); await dd('drop', 250, 300); check('PDFs stay out of the image list', (await name()).length === 3);
    await k(j => send('drag-add', { paths: j }), ['C:\\b\\moving.png', 'C:\\b\\ID card.webp']); await dd('drop', 250, 300); await k(() => send('drag-done')); await p.waitForTimeout(600); await shot('52-images-added'); check('animated image is named', (await p.innerText('#content')).includes('moving was skipped because it is animated') && (await name()).length === 4);
    await click('[data-action=a4]'); await shot('53-fit'); await click('[data-action=mergeNow]'); await shot('54-making'); check('order and page size are sent', await k(() => { const a = P.filter(x => x[0] === 'album').at(-1)[1]; return a.a4 === false && a.paths.map(s => s.split('\\').pop().split('.')[0]).join(); }) === 'IMG_2050,IMG_2041,Scan 3,ID card');
    await k(() => finish({ status: 'result', after: 7.2e6, before: 7.2e6, pages: 4, file: ['IMG_2050 images.pdf'] })); await shot('55-images-result'); check('result counts the images', (await p.innerText('#content')).includes('from 4 images')); await click('[data-action=redo]'); check('Redo goes back to the images', (await name()).length === 4); await click('[data-action=a4]');
    for (let i = 0; i < 4; i++) { await p.hover('.row[data-i="0"]'); await click('[data-remove="0"]'); } check('empty list: button waits', await p.isDisabled('[data-action=mergeNow]') && (await p.innerText('[data-action=mergeNow]')) === 'Add an image'); await click('.close');
    await k(s => send('picked', { ...s, paths: s.paths.slice(0, 1) }), I); await click('[data-mode=album]'); await p.waitForTimeout(60); await shot('56-one-image'); check('one image is enough', !await p.isDisabled('[data-action=mergeNow]')); await click('.close');
    // Change the image format
    await k(() => { answer.convert = () => new Promise(r => { window.finish = r; }); });
    await k(s => send('drag-start', s), I); await dd('over', 350, 280); await p.waitForTimeout(250); const o = await p.locator('[data-mode=format]').boundingBox(); await dd('over', o.x + 60, o.y + 20); await shot('60-pick-format'); check('convert box is highlighted', await p.locator('.box.active').getAttribute('data-mode') === 'format');
    await dd('drop', o.x + 60, o.y + 20); await k(() => send('drag-done')); await p.waitForTimeout(600); await shot('61-formats'); check('three formats', await p.locator('[data-format]:enabled').count() === 3);
    await click('[data-format=webp]'); await k(() => send('progress', .5)); await shot('62-converting'); check('files and format are sent', await k(() => { const a = P.filter(x => x[0] === 'convert').at(-1)[1]; return a.to + a.paths.length; }) === 'webp3'); check('progress names the format', (await p.innerText('#content')).includes('Converting 3 images to WebP'));
    await click('[data-action=cancel]'); check('cancel goes back to the formats', await p.isVisible('[data-format=png]')); await k(() => finish({ status: 'result', after: 1, before: 2, file: ['late'] })); await p.waitForTimeout(50); check('the late answer is ignored', await p.isVisible('[data-format=png]'));
    await click('[data-format=png]'); await k(() => finish({ status: 'result', after: 19.8e6, before: 7.2e6, file: ['a.png', 'b.png', 'c.png'], note: 'PNG keeps every detail, so photos take more space. 1 file was skipped because it could not be opened.' })); await shot('63-converted'); check('result names the format', (await p.innerText('#content')).includes('PNG, was 7.2 MB')); await click('[data-action=redo]'); check('Redo goes back to the formats', await p.isVisible('[data-format=jpg]')); await click('.close');
    await k(s => send('picked', { ...s, paths: ['C:\\a\\IMG_2041.JPEG'] , name: 'IMG_2041' }), I); await click('[data-mode=format]'); await p.waitForTimeout(60); await shot('64-already'); check('its own format is off', await p.isDisabled('[data-format=jpg]') && (await p.innerText('[data-format=jpg]')).includes('already JPG')); await click('[data-format=webp]'); await k(() => finish({ status: 'result', after: 3.1e6, before: 5.2e6, file: ['IMG_2041.webp'] })); await shot('65-one-converted'); await click('.close');
    // Reading many photos ends while a button is held down: the click must still count
    await k(() => { window.oldOpen = answer.open; answer.open = () => new Promise(r => { window.opened = r; }); answer.convert = () => new Promise(() => {}); P.length = 0; });
    await k(s => send('picked', s), I); await click('[data-mode=format]'); await p.hover('[data-format=png]'); await p.mouse.down(); await k(() => opened({ n: 60, name: 'IMG', total: 1.9e8, kind: 'image', ready: true })); await p.waitForTimeout(80); await p.mouse.up(); await p.waitForTimeout(80);
    check('a click while the panel refreshes is not lost', await k(() => P.some(x => x[0] === 'convert' && x[1].to === 'png'))); await click('[data-action=cancel]');
    check('the refresh does come after the release', (await p.innerText('.name')).includes('60')); await k(() => { answer.open = oldOpen; }); await click('.close');
    await k(() => { answer.convert = { error: 'toolarge' }; }); await k(s => send('picked', s), I); await click('[data-mode=format]'); await click('[data-format=webp]'); await p.waitForTimeout(50); await shot('66-toolarge'); check('WebP limit is explained', (await p.innerText('#content')).includes('16,383')); await click('.close');
    // Five rows fit without scrolling, a sixth scrolls, and a short screen gets a shorter list instead of a cut-off panel
    const five = (kind, n) => k(([kind, n, g]) => { Object.assign(k, { file: { n, name: 'IMG', total: 5e6, kind, ready: true }, info: '', mode: { mode: kind === 'image' ? 'album' : 'merge' }, list: Array.from({ length: n }, (_, i) => ({ name: 'File ' + (i + 1), pages: 3, size: 2.4e6, mini: g })) }); show('merge'); const l = document.querySelector('.list'), r = panel.getBoundingClientRect(); return { scrolls: l.scrollHeight > l.clientHeight, rows: l.clientHeight / 60, inside: r.top >= 0 && r.bottom <= innerHeight }; }, [kind, n, image]);
    for (const kind of ['image', 'pdf']) { await k(s => send('picked', s), I); const a = await five(kind, 5); if (kind === 'image') await shot('70-five'); const c = await five(kind, 6); check(`five rows fit, six scroll (${kind})`, !a.scrolls && a.inside && c.scrolls && c.inside, JSON.stringify([a, c])); }
    await p.setViewportSize({ width: 384, height: 485 }); const low = await five('image', 5); await shot('71-short-screen'); check('panel fits a short screen', low.inside && low.scrolls && low.rows > 3, JSON.stringify(low)); await p.setViewportSize({ width: 384, height: 584 }); await k(() => hide());
    // Every screen in both languages: nothing may stick out, and the panel must fit the window
    for (const lang of ['id', 'en']) {
      await k(s => send('picked', s), S); await k(l => send('language', l), lang);
      const bad = await k(g => {
        const out = [], result = { before: 184.4e6, after: 162.3e6, file: ['a.pdf', 'b.pdf'], sample: g, suggestion: 164e6, note: say.skippedMany(12) + ' ' + say.noSmaller, changed: true };
        for (const kind of ['pdf', 'image', 'mixed']) for (const n of [1, 12]) for (const name of Object.keys(SCREENS)) {
          Object.assign(k, { file: { n, name: 'Cover-letter', total: 184.4e6, kind, signed: true, ready: true }, estimate: { small: 162.3e6, balanced: 164.4e6, sharp: 184e6 }, paths: ['a.jpg'], mode: name === 'merge' && kind === 'image' ? { mode: 'album' } : kind === 'image' && 'working result'.includes(name) ? { mode: 'format', to: 'webp' } : { mode: 'limit', kb: 160000 }, result, error: say.errors.locked, info: say.skippedLocked('Cover-letter'), split: { pages: 1200, picked: new Set(n > 1 ? [1, 2, 900] : []), each: kind === 'pdf', signed: true, bad: kind === 'mixed', text: '1-2, 900', url: {} },
            list: Array.from({ length: n }, (_, i) => ({ name: 'File ' + i, pages: 120, size: 184.4e6, mini: g, signed: kind !== 'image' })) });
          show(name);
          for (const e of content.querySelectorAll('button, .title, .dim, label')) if (e.scrollWidth > e.clientWidth + 1 && e.clientWidth) out.push(`${name} ${kind} ${n}: ${e.textContent.slice(0, 40)}`);
          if (content.scrollWidth > content.clientWidth || panel.offsetHeight > innerHeight - 16) out.push(`${name} ${kind} ${n}: ${content.scrollWidth}x${panel.offsetHeight}`);
        }
        return out;
      }, image).catch(e => [e.message]);
      check(`all screens fit (${lang})`, !bad.length, bad.join('\n'));
      await k(s => { hide(); send('picked', s); }, S); await shot(`30-pick-${lang}`); check(`language switched (${lang})`, (await p.innerText('[data-mode=small]')).includes(lang === 'id' ? 'Paling kecil' : 'Smallest')); await k(() => hide());
    }
  }));
  await b.close(); process.exit(failures ? 1 : 0);
})();
