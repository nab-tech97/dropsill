'use strict';
let say = TEXTS[window.LANGUAGE] ?? TEXTS.en;
const T = window.__TAURI__;
const call = (n, a) => T.core.invoke(n, a);
const $ = s => document.querySelector(s);
const tab = $('#tab'), panel = $('#panel'), content = $('#content');

const icon = (d, s = 22, w = 1.6) => `<svg aria-hidden="true" width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
const FOLDER = icon('<path d="M4 7a2 2 0 0 1 2-2h3.5l2 2.500H18a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/>', 18);
const REDO = icon('<path d="M5 12a7 7 0 1 0 2.200-5.100M5 4v4h4"/>', 18);
const WARN = icon('<path d="M12 4l9 16H3z"/><path d="M12 10v4M12 17h.01"/>', 24, 1.8);
const closeButton = () => `<button class="close" data-action="close" aria-label="${say.close}">${icon('<path d="M7 7l10 10M17 7L7 17"/>', 18, 1.8)}</button>`;
const CROSS = icon('<path d="M7 7l10 10M17 7L7 17"/>', 16, 1.8);
const paper = (t, color) => `<svg role="img" aria-label="${t}" width="30" height="36" viewBox="0 0 40 48" style="filter:drop-shadow(0 3px 6px rgba(0,0,0,.22))"><path d="M6 1h20l12 12v29a5 5 0 0 1-5 5H6a5 5 0 0 1-5-5V6a5 5 0 0 1 5-5z" fill="#FFF"/><path d="M26 1l12 12H30a4 4 0 0 1-4-4z" fill="#D4D8E2"/><text x="19.500" y="36" text-anchor="middle" font-size="12" font-weight="700" fill="${color}">${t}</text></svg>`;
const PDF = paper('PDF', '#D92D3A'), SMALL_PAPER = PDF.replace('width="30" height="36"', 'width="20" height="24"');
const IMAGE = '<svg aria-hidden="true" width="30" height="36" viewBox="0 0 40 48" style="filter:drop-shadow(0 3px 6px rgba(0,0,0,.22))"><path d="M6 1h20l12 12v29a5 5 0 0 1-5 5H6a5 5 0 0 1-5-5V6a5 5 0 0 1 5-5z" fill="#FFF"/><path d="M26 1l12 12H30a4 4 0 0 1-4-4z" fill="#D4D8E2"/><circle cx="12.500" cy="21" r="3.500" fill="#F2A33A"/><path d="M6 40l9-11 6 7 4-5 8 9z" fill="#1E9E6A"/></svg>';
const sheet = (w, h) => `<svg aria-hidden="true" width="26" height="26" viewBox="0 0 26 26" fill="none"><rect x="4" y="2" width="18" height="22" rx="4" stroke="currentColor" stroke-opacity=".6" stroke-width="1.4"/><rect x="${13 - w / 2}" y="${21.5 - h}" width="${w}" height="${h}" rx="2" fill="currentColor"/></svg>`;
const SLIDERS = '<svg aria-hidden="true" width="26" height="26" viewBox="0 0 26 26" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M4 8h18M4 18h18"/><circle cx="16" cy="8" r="3" fill="currentColor"/><circle cx="9" cy="18" r="3" fill="currentColor"/></svg>';
const MERGE = icon('<rect x="4" y="8" width="11" height="12" rx="2"/><path d="M9 8V6a2 2 0 0 1 2-2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-3"/>');
const SPLIT = icon('<rect x="3" y="4" width="8" height="16" rx="2"/><path d="M15 4h2M21 8V6a2 2 0 0 0-2-2M21 12v0M21 16v2a2 2 0 0 1-2 2M15 20h2"/>');
const TOPDF = icon('<path d="M13 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9z"/><path d="M13 3v4a2 2 0 0 0 2 2h4M8 18l3-4 2 2.500 1.500-1.500L16 18z"/>');
const SWAP = icon('<path d="M4 9h13M13.500 5.500L17 9l-3.500 3.500M20 15H7M10.500 11.500L7 15l3.500 3.500"/>');
const FORMATS = { jpg: 'JPG', png: 'PNG', webp: 'WebP' };
const TICK = icon('<path d="M5 12.500l4.500 4.500L19 7.500"/>', 12, 3);
const GRIP = `<svg aria-hidden="true" width="12" height="18" viewBox="0 0 12 18" fill="currentColor">${[3, 9, 15].map(y => `<circle cx="3" cy="${y}" r="1.5"/><circle cx="9" cy="${y}" r="1.5"/>`).join('')}</svg>`;
const LEVELS = [['small', sheet(6, 8)], ['balanced', sheet(9, 12)], ['sharp', sheet(13, 17)], ['limit', SLIDERS]];

const esc = s => String(s).replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`);
/** 1 KB = 1000 bytes, the same as in the engine */
function size(b) {
  if (b < 999500) return [String(Math.max(1, Math.round(b / 1000))), 'KB'];
  const m = b / 1e6;
  return [(m < 99.95 ? m.toFixed(1).replace('.0', '') : String(Math.round(m))).replace('.', say.decimal), 'MB'];
}
const sizeText = b => size(b).join(' ');

// ---------- State ----------
let k = blank();
function blank() {
  return { screen: 'hide', dragging: false, dropped: false, file: null, estimate: {}, mode: null, highlight: null, result: null, open: 0, list: null, split: null, add: null, info: '' };
}
let turn = 0, pending = 0, openTurn = 0;

const isImage = () => k.file.kind === 'image';
const badge = () => k.list || k.split ? PDF : k.file.mini ? `<span class="mini" role="img" aria-label="${say.image}" style="background-image:url(${k.file.mini})"></span>` : k.file.kind === 'pdf' ? PDF : IMAGE;
const heading = () => k.file.n > 1 ? say.count(k.file.n, k.file.kind) : esc(k.file.name);
const header = () => `<div class="head">${badge()}<div><span class="name">${heading()}</span><span class="dim">${sizeText(k.file.total)}</span></div></div>`;

const estimateText = u => u > k.file.total * .97 ? say.noGain : say.about(sizeText(u));

const SCREENS = {
  pick() {
    const boxes = LEVELS.map(([m, i]) => {
      const u = k.estimate[m], s = m === 'limit' ? (k.file.n > 1 ? say.perFile : say.example(isImage() ? '200 KB' : '1 MB')) : u ? estimateText(u) : say.counting;
      return `<button class="box ${(k.highlight ?? 'balanced') === m ? 'active' : ''}" data-mode="${m}">${i}<span><b>${say.levels[m]}</b><small>${s}</small></span></button>`;
    }).join('');
    const low = (m, i, t, c = '') => `<button class="box low ${c} ${k.highlight === m ? 'active' : ''}" data-mode="${m}">${i}<b>${t}</b></button>`;
    const merge = isImage() ? low('album', TOPDF, say.toPdf) + low('format', SWAP, say.convert) : k.file.kind !== 'pdf' ? '' : k.file.n > 1 ? low('merge', MERGE, say.mergeAll, 'wide') : low('merge', MERGE, say.merge) + low('split', SPLIT, say.split);
    return header() + `<div class="pair">${boxes}${merge}</div>` + (k.file.signed ? `<span class="dim">${say.signedShrink}</span>` : '');
  },
  merge() {
    const d = k.list, n = d.length, signed = d.some(f => f.signed), album = k.mode.mode === 'album', ready = n > (album ? 0 : 1);
    const rows = d.map((f, i) => `<li class="row" data-i="${i}" tabindex="0" aria-label="${esc(album ? say.imageLabel(f.name, i + 1, n) : say.rowLabel(f.name, f.pages, i + 1, n))}">${GRIP}${album ? `<span class="thumb" style="background-image:url(${f.mini})"></span>` : SMALL_PAPER}<span class="name">${esc(f.name)}</span><span class="pages">${album ? sizeText(f.size) : say.pages(f.pages)}</span><button data-remove="${i}" aria-label="${esc(say.removeFile(f.name))}">${CROSS}</button></li>`).join('');
    return `<div class="title">${album ? say.albumTitle(n) : say.mergeTitle(n)}</div><div class="stack tight">${n ? `<ol class="list ${k.info || signed ? 'short' : ''}">${rows}</ol>` : ''}<button class="dropzone" data-action="pickfile">${k.reading ? say.reading : album ? say.dropImages : say.dropMore}</button></div>
      ${k.info ? `<span class="dim">${esc(k.info)}</span>` : ''}${signed ? `<span class="dim">${say.signedMerge}</span>` : ''}
      ${album ? `<div class="toggle"><span id="la">${say.a4}</span><button role="switch" aria-labelledby="la" aria-checked="${a4}" data-action="a4"></button></div>` : ''}
      <button class="primary" data-action="mergeNow" ${ready ? '' : 'disabled'}>${album ? ready ? say.makePdf : say.addImage : ready ? say.mergeNow : say.addFirst}</button>`;
  },
  split() {
    const d = k.split, head = `<div class="head">${PDF}<div><span class="name">${esc(k.file.name)}</span><span class="dim">${d.pages ? say.allPages(d.pages) : say.reading}</span></div></div>`;
    if (!d.pages) return head;
    const leaves = Array.from({ length: d.pages }, (_, i) => `<button class="leaf" data-leaf="${i + 1}" tabindex="${i ? -1 : 0}" aria-label="${say.leaf(i + 1)}" aria-pressed="${d.picked.has(i + 1)}"><span class="page">${d.url[i + 1] ? `<img src="${d.url[i + 1]}" alt="">` : ''}</span><span class="no">${TICK}${i + 1}</span></button>`).join('');
    return head + `<div class="leaves ${d.signed ? 'short' : ''}" role="group" aria-label="${say.pagesLabel}">${leaves}</div>
      <form class="entry" id="choose"><label class="dim" for="numbers">${say.pagesLabel}</label><input id="numbers" autocomplete="off" spellcheck="false" placeholder="${say.example(d.pages > 7 ? '1-3, 8' : '1-2')}" value="${esc(d.text)}"></form>
      <div class="toggle"><span id="le">${say.eachPage}</span><button role="switch" aria-labelledby="le" aria-checked="${d.each}" data-action="each"></button></div>
      ${d.signed ? `<span class="dim">${say.signedSplit}</span>` : ''}<button class="primary" data-action="splitNow" ${splitReady() ? '' : 'disabled'}>${splitText()}</button>`;
  },
  format() {
    const same = f => k.paths.every(p => new RegExp(`\\.${f === 'jpg' ? 'jpe?g' : f}$`, 'i').test(p));
    const boxes = Object.entries(FORMATS).map(([f, t]) => `<button class="box low format" data-format="${f}" ${same(f) ? 'disabled' : ''}><b>${t}</b><small>${same(f) && k.file.n === 1 ? say.already(t) : say.formats[f]}</small></button>`).join('');
    return header() + `<div class="stack tight"><span class="dim">${say.changeFormat}</span>${boxes}</div>`;
  },
  limit() {
    const p = (isImage() ? [100, 200, 500, 1000] : [200, 500, 1000, 2000]).map(v => `<button class="pill" data-kb="${v}">${sizeText(v * 1000)}</button>`).join('');
    return header() + `<div class="stack" style="gap:10px"><span class="dim">${k.file.n > 1 ? say.underEach : say.under}</span><div class="pair">${p}</div>
      <label class="dim" for="other" style="margin-top:4px">${say.orType}</label>
      <form class="entry" id="typing"><input id="other" inputmode="numeric" autocomplete="off" maxlength="6" placeholder="${say.example('800')}"><span class="dim">KB</span><button class="active">${say.shrink}</button></form></div>`;
  },
  working() {
    const m = k.mode.mode;
    return `<div><div class="ring"><svg width="124" height="124" role="img" aria-label="${say.progress}"><circle cx="62" cy="62" r="52"/><circle class="bar" cx="62" cy="62" r="52" stroke-dasharray="326.7" stroke-dashoffset="326.7"/></svg><span>0%</span></div>
      <div class="center dim" style="padding-top:14px;font-size:14px">${m === 'format' ? say.converting(k.file.n, FORMATS[k.mode.to]) : m === 'merge' ? say.merging(k.list?.length) : m === 'album' ? say.makingPdf : m === 'split' ? say.extracting(chosen().length) : m === 'limit' ? say.shrinkingTo(sizeText(k.mode.kb * 1000)) : say.shrinking[m]}</div></div>
      <button class="secondary" data-action="cancel">${say.cancel}</button>`;
  },
  result() {
    const h = k.result, [a, s] = size(h.after), t = `${a} ${s}`;
    const from = h.folder ? say.onePageEach(t) : k.split ? say.takenFrom(esc(k.file.name), t) : h.pages ? (k.mode.mode === 'album' ? say.fromImages : say.mergedInto)(k.list?.length, t) : k.mode.to ? say.asFormat(FORMATS[k.mode.to], sizeText(h.before)) : say.fromSize(sizeText(h.before));
    return `<div class="center"><div class="figure"><b>${h.pages ?? a}</b>${h.folder ? say.fileWord : h.pages ? say.pageWord(h.pages) : s}</div><span class="dim name" style="font-size:14px;font-weight:400;max-width:100%">${from}</span></div>
      <button class="out" id="out">${badge()}<div><b>${say.dragOut}</b><small>${h.folder ? esc(h.folder) : h.file.length > 1 ? say.count(h.file.length) : esc(h.file[0])}</small></div></button>
      ${h.note ? `<span class="dim">${esc(h.note)}</span>` : ''}
      <div class="pair" style="margin:0"><button class="secondary" data-action="folder">${FOLDER}${say.folder}</button><button class="secondary" data-action="redo">${REDO}${say.redo}</button></div>`;
  },
  blurry() {
    const h = k.result, b = sizeText(k.mode.kb * 1000), s = h.suggestion && sizeText(h.suggestion), i = isImage();
    return `<div class="title">${WARN}${i ? say.blurryImage : say.blurryText}</div><div class="sample" role="img" aria-label="${say.sample}"${h.sample ? ` style="background-image:url(${h.sample})"` : ''}></div>
      <span class="dim">${say.looksLike(b)}${s ? ' ' + (i ? say.clearImage(s) : say.clearText(s)) : ''}</span>
      <div class="stack">${s ? `<button class="primary" data-kb="${h.suggestion / 1000}">${say.use(s)}</button>` : ''}<button class="secondary" data-action="save">${say.keep(b)}</button></div>`;
  },
  missed() {
    const h = k.result, [a, s] = size(h.after);
    return `<div class="title">${WARN}${say.cannot(sizeText(k.mode.kb * 1000))}</div><div class="stack" style="gap:6px"><div class="figure medium"><b>${a}</b>${s}</div>
      <span class="dim">${h.changed ? say.smallestClear : isImage() ? say.smallest : say.smallestText}</span></div>
      <div class="stack">${h.changed ? `<button class="primary" data-action="save">${say.saveAs(`${a} ${s}`)}</button>` : ''}<button class="secondary" data-action="redo">${say.otherSize}</button></div>`;
  },
  unchanged() {
    const why = k.mode.kb ? say.alreadyUnder(sizeText(k.mode.kb * 1000)) : say.noSmaller;
    return `<div class="title" style="color:inherit">${say.alreadySmall}</div><span class="dim">${why} ${say.noCopy(sizeText(k.result.before))}</span><button class="secondary" data-action="close">${say.close}</button>`;
  },
  error() {
    return `<div class="title">${WARN}${esc(k.error[0])}</div><span class="dim">${esc(k.error[1])}</span><button class="secondary" data-action="close">${say.close}</button>`;
  },
  welcome() {
    return `<div class="title">${say.welcome}</div><span class="dim">${say.welcomeText}</span>
      <button class="primary" data-action="pickfile">${say.pickFiles}</button>
      <div class="toggle"><span id="ls">${say.autostart}</span><button role="switch" aria-labelledby="ls" aria-checked="${!!k.autostart}" data-action="autostart"></button></div>`;
  },
};

/** Redrawing replaces the buttons, and Windows drops a click whose button vanished before the release.
 *  So work that finishes in the background waits until the mouse button is up. */
let pressed = false, waitingDraw = [];
const calm = f => pressed ? waitingDraw.push(f) : f();
const released = () => { pressed = false; setTimeout(() => waitingDraw.splice(0).forEach(f => f())); };
addEventListener('pointerdown', () => { pressed = true; }, true);
for (const n of ['pointerup', 'pointercancel']) addEventListener(n, released, true);
addEventListener('pointermove', e => { if (pressed && !e.buttons) released(); }, true);   // released outside the window

/** Screens with a text field need the keyboard */
const types = screen => screen === 'limit' || screen === 'split';

function show(screen) {
  const before = k.screen;
  k.screen = screen;
  document.body.dataset.screen = screen;
  tab.hidden = screen !== 'tab';
  panel.hidden = screen === 'hide' || screen === 'tab';
  if (!panel.hidden) content.innerHTML = SCREENS[screen]() + (k.dragging ? '' : closeButton());
  if (panel.hidden && screen === 'hide') content.innerHTML = '';
  backdrop();
  if (screen !== 'hide') report();
  if (types(screen) !== types(before)) call('typing', { allowed: types(screen) });
  if (types(screen)) setTimeout(() => $('.entry input')?.focus(), 60);
  if (screen === 'split') watchLeaves();
}
/** Only the visible part catches the mouse; the rest passes through to the window behind */
function report() {
  const screen = k.screen, r = (tab.hidden ? panel : tab), w = r.offsetWidth, h = r.offsetHeight;
  call('area', { x: innerWidth - w - (tab.hidden ? 16 : 0), y: (innerHeight - h) / 2, w, h, panel: tab.hidden, list: screen === 'merge' || (!!k.list && screen === 'working') });
}
/** The blurred piece of the screen has to line up with the real screen */
function backdrop() {
  for (const e of [tab, panel]) if (!e.hidden) {
    const p = e.querySelector('.backdrop'), w = e.offsetWidth, h = e.offsetHeight;
    Object.assign(p.style, { width: innerWidth + 'px', height: innerHeight + 'px', left: -(innerWidth - w - (e === panel ? 16 : 0)) + 'px', top: -(innerHeight - h) / 2 + 'px' });
  }
}
function hide() {
  clearTimeout(pending);
  if (k.screen === 'working') call('cancel');
  k = blank(); turn++; openTurn = 0;
  show('hide');
  call('hide');
}

async function open(paths) {
  const g = ++turn;
  openTurn = g;
  k.estimate = {};
  try {
    const f = await call('open', { paths, turn: g });
    if (g !== turn) return;
    k.file = f;
    if (k.waiting) { const m = k.waiting; k.waiting = null; return start(m); }
    calm(() => { if (g === turn && (k.screen === 'pick' || k.screen === 'format')) show(k.screen); });
  } catch (e) { if (g === turn && e !== 'cancel') error(e); }
}
function error(e) {
  k.error = Array.isArray(say.errors[e]) ? say.errors[e] : [say.errors.other, String(e)];
  if (k.dragging && !k.dropped) return;   // wait for the drop, do not disturb the drag
  show('error');
}
async function start(mode) {
  if (k.error) return showError();
  if (!k.file.ready) { k.mode = mode; k.waiting = mode; return show('working'); }
  const g = turn;
  k.mode = mode;
  show('working');
  try {
    const h = await call('compress', { mode: mode.mode, kb: mode.kb ?? 0 });
    if (g !== turn) return;
    k.result = h;
    show(h.status);
  } catch (e) { if (g === turn && e !== 'cancel') error(e); }
}
const showError = () => show('error');
function pickMode(m) { m === 'merge' || m === 'album' ? openList(m) : m === 'split' ? openSplit() : m === 'format' ? openFormat() : m === 'limit' ? show('limit') : start({ mode: m }); }

// ---------- Merge PDFs, or put images in a PDF ----------
let a4 = true;
const fits = f => /\.pdf$/i.test(f) === (k.mode.mode === 'merge');
const sorted = v => [...v].sort((a, b) => a.localeCompare(b, 'en', { numeric: true }));
function openList(mode) {
  if (k.error && k.file.n === 1) return showError();
  turn++; openTurn = 0;
  Object.assign(k, { list: [], error: null, mode: { mode } });
  return addFiles(k.paths);
}
/** New files always go to the bottom; files that cannot be used are named */
async function addFiles(paths) {
  const usable = sorted(paths.filter(fits)), g = turn;
  if (!usable.length) return;
  k.reading = (k.reading ?? 0) + 1; k.info = '';
  show('merge');
  try {
    const v = await call('list', { paths: usable });
    if (g !== turn) return;
    const bad = v.filter(f => f.error);
    k.list.push(...v.filter(f => !f.error));
    if (bad.length) k.info = bad.length > 1 ? say.skippedMany(bad.length) : bad[0].error === 'locked' ? say.skippedLocked(bad[0].name) : bad[0].error === 'animated' ? say.skippedAnimated(bad[0].name) : say.skippedDamaged(bad[0].name);
  } catch (e) { if (g === turn) k.info = say.cannotRead; }
  if (g !== turn) return;
  k.reading--;
  calm(() => {
    if (g !== turn || k.screen !== 'merge') return;
    show('merge');
    const d = $('.list'); if (d) d.scrollTop = d.scrollHeight;
  });
}
async function mergeNow() {
  const g = turn;
  show('working');
  try {
    const paths = k.list.map(f => f.path);
    const h = await (k.mode.mode === 'album' ? call('album', { paths, a4 }) : call('merge', { paths }));
    if (g !== turn) return;
    k.result = h;
    show('result');
  } catch (e) { if (g === turn && e !== 'cancel') error(e); }
}
function moveRow(from, to) {
  k.list.splice(to, 0, ...k.list.splice(from, 1));
  const y = $('.list').scrollTop;
  show('merge');
  $('.list').scrollTop = y;
}
const PITCH = 60;   // row height plus the gap
content.addEventListener('pointerdown', e => {
  const b = e.target.closest('.row');
  if (!b || e.button || e.target.closest('button')) return;
  const d = b.parentElement, i = +b.dataset.i, y0 = e.clientY, s0 = d.scrollTop, others = [...d.children];
  let y = y0, to = i, running = true;
  b.setPointerCapture(e.pointerId);
  d.classList.add('moving'); b.classList.add('lifted');
  const draw = () => {
    if (!running) return;
    const r = d.getBoundingClientRect();
    if (y < r.top + 24) d.scrollTop -= 6; else if (y > r.bottom - 24) d.scrollTop += 6;
    const limit = v => Math.max(-i * PITCH, Math.min((others.length - 1 - i) * PITCH, v)), dy = limit(y - y0 + d.scrollTop - s0);
    to = i + Math.round(dy / PITCH);
    b.style.transform = `translateY(${dy}px)`;
    others.forEach((l, j) => { if (l !== b) l.style.transform = j > i && j <= to ? `translateY(${-PITCH}px)` : j < i && j >= to ? `translateY(${PITCH}px)` : ''; });
    requestAnimationFrame(draw);
  };
  const move = m => { y = m.clientY; }, stop = m => {
    running = false;
    b.removeEventListener('pointermove', move); b.removeEventListener('pointerup', stop); b.removeEventListener('pointercancel', stop);
    if (k.screen === 'merge' && b.isConnected) moveRow(i, m.type === 'pointerup' ? to : i);
  };
  b.addEventListener('pointermove', move); b.addEventListener('pointerup', stop); b.addEventListener('pointercancel', stop);
  requestAnimationFrame(draw);
});
content.addEventListener('keydown', e => {
  const b = e.target.closest('.row'), g = { ArrowUp: -1, ArrowDown: 1 }[e.key];
  if (!b || !g) return;
  e.preventDefault();
  const i = +b.dataset.i, j = i + g;
  if (j < 0 || j >= k.list.length) return;
  moveRow(i, j);
  $(`.row[data-i="${j}"]`).focus();
});
const armAdd = ya => $('.dropzone')?.classList.toggle('active', ya);
function dragAdd(e) {
  if (!k.add) return;
  if (e.type === 'leave') return armAdd(false);
  if (e.type !== 'drop') return armAdd(true);
  const j = k.add; k.add = null;
  addFiles(j);
}

// ---------- Change the image format ----------
function openFormat() { return k.error ? showError() : show('format'); }
async function convert(to) {
  const g = ++turn; openTurn = 0;
  k.mode = { mode: 'format', to };
  show('working');
  try {
    const h = await call('convert', { paths: k.paths, to });
    if (g !== turn) return;
    k.result = h;
    show('result');
  } catch (e) { if (g === turn && e !== 'cancel') error(e); }
}

// ---------- Split a PDF ----------
async function openSplit() {
  if (k.error) return showError();
  const g = ++turn; openTurn = 0;
  k.split = { pages: 0, picked: new Set(), each: false, text: '', bad: false, url: {}, last: 0 };
  k.mode = { mode: 'split' };
  show('split');
  try {
    const f = await call('leaves', { path: k.paths[0] });
    if (g !== turn) return;
    if (f.pages < 2) return error('single');
    Object.assign(k.split, f);
    show('split');
  } catch (e) { if (g === turn && e !== 'cancel') error(e); }
}
/** The picked pages in order; with one file per page and nothing picked, all of them */
const chosen = () => k.split.picked.size || !k.split.each ? [...k.split.picked].sort((a, b) => a - b) : Array.from({ length: k.split.pages }, (_, i) => i + 1);
const splitReady = () => !k.split.bad && chosen().length > 0;
const splitText = () => { const d = k.split, n = chosen().length; return d.bad ? say.hasPages(d.pages) : !n ? say.pickFirst : d.each && n > 1 ? say.splitInto(n) : say.extract(n); };
/** "1-3, 8" to page numbers, or null if it cannot be read or a page does not exist */
function parsePages(text, n) {
  const v = new Set();
  for (const t of text.replace(/\s*[-–—]\s*/g, '-').split(/[\s,;.]+/).filter(Boolean)) {
    const m = /^(\d{1,6})(?:-(\d{1,6}))?$/.exec(t);
    if (!m) return null;
    const a = +m[1], b = +(m[2] ?? a), low = Math.min(a, b), high = Math.max(a, b);
    if (low < 1 || high > n) return null;
    for (let i = low; i <= high; i++) v.add(i);
  }
  return v;
}
function pagesText(set) {
  const v = [...set].sort((a, b) => a - b), out = [];
  for (let i = 0; i < v.length; i++) { const a = v[i]; while (v[i + 1] === v[i] + 1) i++; out.push(a === v[i] ? a : `${a}-${v[i]}`); }
  return out.join(', ');
}
/** Redraw only what changed, so that the scroll position and the cursor stay where they are */
function refreshSplit() {
  const d = k.split, b = $('[data-action=splitNow]');
  for (const l of content.querySelectorAll('.leaf')) l.setAttribute('aria-pressed', d.picked.has(+l.dataset.leaf));
  $('[data-action=each]').setAttribute('aria-checked', d.each);
  $('#choose').classList.toggle('bad', d.bad);
  b.disabled = !splitReady(); b.textContent = splitText();
}
function clickLeaf(i, range) {
  const d = k.split, on = !d.picked.has(i), from = range && d.last ? d.last : i;
  for (let j = Math.min(from, i); j <= Math.max(from, i); j++) on || range ? d.picked.add(j) : d.picked.delete(j);
  Object.assign(d, { last: i, bad: false, text: pagesText(d.picked) });
  $('#numbers').value = d.text;
  refreshSplit();
}
content.addEventListener('input', e => {
  if (e.target.id !== 'numbers') return;
  const d = k.split, v = parsePages(e.target.value, d.pages);
  d.text = e.target.value; d.bad = !v;
  if (v) {
    d.picked = v;
    if (v.size) $(`.leaf[data-leaf="${Math.min(...v)}"]`).scrollIntoView({ block: 'nearest' });
  }
  refreshSplit();
});
content.addEventListener('keydown', e => {
  const l = e.target.closest('.leaf'), g = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -3, ArrowDown: 3 }[e.key];
  if (!l || !g) return;
  e.preventDefault();
  const t = $(`.leaf[data-leaf="${+l.dataset.leaf + g}"]`);
  if (t) { l.tabIndex = -1; t.tabIndex = 0; t.focus(); }
});
/** Page pictures are made only for pages in view, a few at a time */
let watcher;
function watchLeaves() {
  watcher?.disconnect();
  const d = k.split, box = $('.leaves'), g = turn, wanted = new Set();
  if (!box) return;
  let running = 0;
  const next = async () => {
    if (running >= 3 || g !== turn || k.split !== d) return;
    const i = [...wanted].pop();
    if (!i) return;
    wanted.delete(i); running++;
    const slow = new Promise(r => setTimeout(r, 5000));
    try {
      d.url[i] = await Promise.race([call('picture', { page: i }), slow]) ?? '';
      const p = $(`.leaf[data-leaf="${i}"] .page`);
      if (d.url[i] && p && k.split === d) p.innerHTML = `<img src="${d.url[i]}" alt="">`;
    } catch { d.url[i] = ''; }
    running--; next();
  };
  watcher = new IntersectionObserver(v => {
    for (const e of v) { const i = +e.target.dataset.leaf; if (e.isIntersecting && d.url[i] === undefined) wanted.add(i); else wanted.delete(i); }
    next(); next(); next();
  }, { root: box, rootMargin: '120px' });
  for (const l of box.children) watcher.observe(l);
}
async function splitNow() {
  if (!splitReady()) return;
  const g = ++turn;
  show('working');
  try {
    const h = await call('split', { path: k.paths[0], pages: chosen(), each: k.split.each });
    if (g !== turn) return;
    k.result = h;
    show('result');
  } catch (e) { if (g === turn && e !== 'cancel') error(e); }
}

// ---------- Drags from outside ----------
function startDrag({ paths, name, total, kind, image, plain }) {
  if (k.screen === 'working') return;   // do not interrupt running work
  clearTimeout(pending); turn++; openTurn = 0;
  k = blank();
  Object.assign(k, { dragging: true, paths, file: { n: paths.length, name, total, kind, ready: false } });
  setBackdrop(image, plain);
  show('tab');
}
function setBackdrop(image, plain) {
  document.documentElement.style.setProperty('--backdrop', image ? `url(${image})` : 'none');
  document.body.classList.toggle('plain', plain || !image);
}
function endDrag() {
  if (k.add) return void setTimeout(() => { k.add = null; $('.dropzone')?.classList.remove('ready', 'active'); }, 500);
  if (!k.dragging) return;
  k.dragging = false;
  if (k.dropped) return;
  clearTimeout(pending);
  pending = setTimeout(() => { if (!k.dropped) hide(); }, 500);
}
const boxAt = p => document.elementFromPoint(p.x / devicePixelRatio, p.y / devicePixelRatio)?.closest('[data-mode]')?.dataset.mode ?? null;
function highlight(m) {
  if (k.highlight === m) return;
  k.highlight = m;
  for (const b of content.querySelectorAll('[data-mode]')) b.classList.toggle('active', b.dataset.mode === (m ?? 'balanced'));
}
function drag({ payload: e }) {
  if (k.screen === 'merge') return dragAdd(e);
  if (e.type === 'enter' || e.type === 'over') {
    if (!k.dragging && k.screen !== 'tab') return;
    clearTimeout(pending);
    if (k.screen === 'tab') { show('pick'); if (!openTurn) open(k.paths); }
    highlight(boxAt(e.position));
  } else if (e.type === 'leave') {
    if (k.screen !== 'pick' || !k.dragging || k.dropped) return;
    highlight(null); clearTimeout(pending);
    pending = setTimeout(() => { if (k.dragging && !k.dropped) show('tab'); }, 180);
  } else if (e.type === 'drop' && k.paths && !k.dropped) {
    clearTimeout(pending);
    const m = boxAt(e.position);
    k.dropped = true; k.dragging = false; k.highlight = null;
    if (!openTurn) open(k.paths);
    if (k.error) return show('error');
    m ? pickMode(m) : show('pick');
  }
}

// ---------- Clicks and buttons ----------
content.addEventListener('click', async e => {
  const b = e.target.closest('button');
  if (!b || b.id === 'out' || b.closest('form')) return;
  if (b.dataset.mode) return pickMode(b.dataset.mode);
  if (b.dataset.format) return convert(b.dataset.format);
  if (b.dataset.leaf) return clickLeaf(+b.dataset.leaf, e.shiftKey);
  if (b.dataset.remove) { k.list.splice(+b.dataset.remove, 1); k.info = ''; return show('merge'); }
  if (b.dataset.kb) return start({ mode: 'limit', kb: +b.dataset.kb });
  switch (b.dataset.action) {
    case 'close': return hide();
    case 'cancel': turn++; call('cancel'); k.waiting = null; if (k.list) return show('merge'); if (k.split) return show('split'); if (k.mode?.to) return show('format'); return k.file.ready ? show('pick') : hide();
    case 'mergeNow': return mergeNow();
    case 'a4': a4 = !a4; return b.setAttribute('aria-checked', a4);
    case 'splitNow': return splitNow();
    case 'each': k.split.each = !k.split.each; return refreshSplit();
    case 'redo': k.result = null; return show(k.list ? 'merge' : k.split ? 'split' : k.mode?.to ? 'format' : 'pick');
    case 'folder': return call('folder').catch(error);
    case 'pickfile': return call('pickfile');
    case 'autostart': k.autostart = await call('autostart', { on: !k.autostart }); return show('welcome');
    case 'save': try { k.result = await call('save'); show('result'); } catch (x) { error(x); }
  }
});
content.addEventListener('submit', e => {
  e.preventDefault();
  if (e.target.id === 'choose') return splitNow();
  const v = parseInt($('#other').value.replace(/\D/g, ''), 10);
  if (v >= 10) start({ mode: 'limit', kb: v }); else $('#other').select();
});
// Drag the result out: starts after the mouse moved a little, so a plain click does not trigger it
content.addEventListener('pointerdown', e => {
  if (!e.target.closest('#out') || e.button) return;
  const { screenX: x, screenY: y } = e;
  const g = m => { if (Math.hypot(m.screenX - x, m.screenY - y) > 5) { stop(); call('drag_out').catch(error); } };
  const stop = () => { removeEventListener('pointermove', g); removeEventListener('pointerup', stop); };
  addEventListener('pointermove', g); addEventListener('pointerup', stop);
});
addEventListener('keydown', e => {
  if (e.key === 'Escape') hide();
  if (e.key === 'F5' || (e.ctrlKey && 'rRpPfF'.includes(e.key))) e.preventDefault();
});
addEventListener('contextmenu', e => e.preventDefault());

T.event.listen('drag-start', e => startDrag(e.payload));
T.event.listen('drag-done', endDrag);
T.event.listen('drag-cancel', () => { if (k.dragging && !k.dropped) hide(); });
T.event.listen('estimate', ({ payload: p }) => {
  if (p.turn !== openTurn) return;
  k.estimate[p.mode] = p.size;
  const s = content.querySelector(`[data-mode=${p.mode}] small`);
  if (s) s.textContent = estimateText(p.size);
});
T.event.listen('progress', ({ payload: p }) => {
  const c = content.querySelector('.bar');
  if (!c) return;
  c.style.strokeDashoffset = 326.7 * (1 - p);
  content.querySelector('.ring span').textContent = `${Math.round(p * 100)}%`;
});
// From the tray menu: the welcome panel, or files picked in the Windows dialog
T.event.listen('welcome', ({ payload: p }) => { if (k.screen === 'working') return; turn++; k = blank(); k.autostart = p.autostart; setBackdrop(p.image, p.plain); show('welcome'); });
T.event.listen('picked', ({ payload: p }) => {
  turn++; k = blank();
  Object.assign(k, { dropped: true, paths: p.paths, file: { n: p.paths.length, name: p.name, total: p.total, kind: p.kind, ready: false } });
  setBackdrop(p.image, p.plain); show('pick'); open(p.paths);
});
T.event.listen('language', ({ payload: p }) => { setLanguage(p); if (!panel.hidden && k.screen !== 'working') show(k.screen); });
T.event.listen('drag-move', drag);
// The merge list is open: new files are added and the list is not lost
T.event.listen('drag-add', ({ payload: p }) => {
  if (k.screen !== 'merge') return;
  k.add = p.paths.some(fits) ? p.paths : null;
  if (k.add) { $('.dropzone')?.classList.add('ready'); report(); }
});
T.event.listen('add', ({ payload: j }) => { if (k.screen === 'merge') addFiles(j); });
// Files dropped straight on the page must not be opened here
for (const n of ['dragover', 'drop']) addEventListener(n, e => { e.preventDefault(); if (e.dataTransfer) e.dataTransfer.dropEffect = 'none'; });
function setLanguage(code) {
  say = TEXTS[code];
  document.documentElement.lang = code;
  $('.folder').setAttribute('aria-label', say.dropHere);
}
setLanguage(window.LANGUAGE ?? 'en');
call('ready');
