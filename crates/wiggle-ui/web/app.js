import { icon, logoMarkSvg, wiggleHeroSvg, wiggleBrandLockupHtml } from './icons.js';
import { esc, renderTranscriptBlocks } from './markdown.js';
import { renderExplorerBody, renderLocalBrowserSitesHtml, renderLocalBrowserHomeHtml } from './explorer.js';
import { renderSettingsOverlay, renderSettingsNav, renderSettingsContentInner, renderModals } from './overlays.js';
import {
  prefersReducedMotion,
  spawnExitGhost,
  playEnterMorph,
  playBackdropEnter,
  recordTriggerOrigin,
  applyOriginToMenu,
  morphPillGroup,
  captureFlipGroup,
  playFlipGroup,
  staggerReveal,
  playThemeMorph,
} from './motion.js';

let currentState = null;
let localPop = { threadMenu: false, manageMenu: false, localMenu: false, effortMenu: false, bellMenu: false, accountMenu: false, homeBranchMenu: false, contextMenu: false, cmdk: false };
let cmdkQuery = '';
let cmdkIdx = 0;
let transcriptPinnedBottom = true;
let settingsSearchQuery = '';
let sidebarSearchOpen = false;
let explorerResize = null;
let slashSelIdx = 0;
let mentionSelIdx = 0;
let lastRenameId = -1;
let skipBlurCommit = false;
let composerHistoryMode = false;
let recentToggleKey = '';
let recentToggleAt = 0;
let lastSettingsOpen = null;
let lastSettingsSec = -1;
let lastRightTab = -1;
let lastSessionId = -1;
let lastIsHome = null;
let lastTranscriptSessionId = -1;
let lastTranscriptItemCount = 0;
let programmaticScrollUntil = 0;
let isPatchingDom = false;
let lastSyncedComposer = '';
let prevModalKey = '';
let prevThemeLight = null;
let suppressNativeUntil = 0;
const prevPopMap = new Map();
const localBrowser = {
  url: '',
  input: '',
  mobile: false,
  lastRectKey: '',
  lastRustUrl: '',
};

function syncNativeBrowserBounds(s) {
  const anyPop = Object.values(localPop).some(Boolean);
  const hasModal = Boolean(
    !s ||
    s.settingsOpen ||
    s.projectPickerOpen ||
    s.helpModalOpen ||
    s.modelPickerOpen ||
    s.permissionPending
  );
  const overlayFading = Date.now() < suppressNativeUntil;
  const stage = document.getElementById('local-browser-stage');
  let payload = { visible: false, x: 0, y: 0, w: 0, h: 0 };
  if (!window.__wiggleSplashActive && !overlayFading && s && s.auxOpen && s.rightTab === 0 && !hasModal && !anyPop && localBrowser.url && stage) {
    const r = stage.getBoundingClientRect();
    const rightPanel = document.getElementById('right-explorer-el');
    const panelRect = rightPanel ? rightPanel.getBoundingClientRect() : r;
    const minLeft = Math.ceil(panelRect.left) + 1;
    const maxRight = Math.floor(panelRect.right) - 1;
    const maxBottom = Math.floor(panelRect.bottom) - 1;

    let x = Math.max(minLeft, Math.ceil(r.left));
    let right = Math.min(maxRight, Math.floor(r.right));
    let w = Math.max(0, right - x);
    if (localBrowser.mobile && w > 422) {
      x = Math.round(x + (w - 390) / 2);
      w = 390;
    }
    const y = Math.ceil(r.top) + (localBrowser.mobile ? 16 : 0);
    const bottom = Math.min(maxBottom, Math.floor(r.bottom) - (localBrowser.mobile ? 16 : 0));
    const h = Math.max(0, bottom - y);
    if (w >= 24 && h >= 24) {
      payload = {
        visible: true,
        x,
        y,
        w,
        h,
      };
    }
  }
  const key = `${payload.visible ? 1 : 0}:${payload.x}:${payload.y}:${payload.w}:${payload.h}`;
  if (key !== localBrowser.lastRectKey) {
    localBrowser.lastRectKey = key;
    callRust('browser_sync_rect', [JSON.stringify(payload)]);
  }
}

let browserStageObserver = null;
function ensureBrowserStageObserver() {
  const stage = document.getElementById('local-browser-stage');
  if (!stage || stage._lbObserved || typeof ResizeObserver === 'undefined') return;
  stage._lbObserved = true;
  if (!browserStageObserver) {
    browserStageObserver = new ResizeObserver(() => {
      if (currentState) syncNativeBrowserBounds(currentState);
    });
  }
  browserStageObserver.observe(stage);
}

function normalizeLocalBrowserUrl(raw) {
  const v = (raw || '').trim();
  if (!v) return '';
  if (/^(https?|wiggle):\/\//i.test(v)) return v;
  if (!/\s/.test(v)) {
    if (/^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?(\/.*)?$/i.test(v)) return `http://${v}`;
    if (/^\d{1,3}(\.\d{1,3}){3}(:\d+)?(\/.*)?$/.test(v)) return `http://${v}`;
    if (/^[\w-]+(\.[\w-]+)+(\/.*)?$/i.test(v)) return `https://${v}`;
  }
  return `https://www.google.com/search?q=${encodeURIComponent(v)}`;
}

function navigateLocalBrowser(raw) {
  const url = normalizeLocalBrowserUrl(raw);
  if (!url) {
    localBrowser.url = '';
    localBrowser.input = '';
    callRust('browser_navigate', ['']);
    if (currentState) syncLocalBrowserDom(currentState);
    return;
  }
  localBrowser.url = url;
  localBrowser.input = url;
  localDrafts['local-browser-url'] = url;
  callRust('browser_navigate', [url]);
  if (currentState) syncLocalBrowserDom(currentState);
}

function syncLocalBrowserDom(s) {
  const shell = document.getElementById('local-browser-shell');
  if (!shell) {
    syncNativeBrowserBounds(s);
    return;
  }
  const backBtn = document.getElementById('lb-back-btn');
  const fwdBtn = document.getElementById('lb-fwd-btn');
  const reloadBtn = document.getElementById('lb-reload-btn');
  const devtoolsBtn = document.getElementById('lb-devtools-btn');
  const extBtn = document.getElementById('lb-ext-btn');
  const mobileBtn = document.getElementById('lb-mobile-btn');
  const addrInp = document.getElementById('local-browser-url');
  const sitesBar = document.getElementById('local-browser-sites');
  const stage = document.getElementById('local-browser-stage');

  if (backBtn) backBtn.disabled = !localBrowser.url;
  if (fwdBtn) fwdBtn.disabled = !localBrowser.url;
  if (reloadBtn) reloadBtn.disabled = !localBrowser.url;
  if (devtoolsBtn) devtoolsBtn.disabled = !localBrowser.url;
  if (extBtn) extBtn.disabled = !localBrowser.url;
  if (mobileBtn) mobileBtn.setAttribute('aria-pressed', localBrowser.mobile ? 'true' : 'false');
  if (addrInp && addrInp !== document.activeElement) {
    const targetVal = localBrowser.input !== undefined ? localBrowser.input : localBrowser.url;
    if (addrInp.value !== targetVal) addrInp.value = targetVal;
  }
  if (sitesBar) {
    const sitesHtml = renderLocalBrowserSitesHtml(s, localBrowser);
    sitesBar.style.display = sitesHtml ? '' : 'none';
    patchRegion('local-browser-sites', sitesHtml);
  }
  if (stage) {
    stage.classList.toggle('is-mobile', Boolean(localBrowser.mobile));
    if (localBrowser.url) {
      if (!document.getElementById('local-browser-native-host')) {
        stage.innerHTML = `<div id="local-browser-native-host" style="flex:1;display:flex;align-items:center;justify-content:center;color:var(--faint);font-size:var(--font-size-ui)">Loading ${esc(localBrowser.url)}...</div>`;
      }
    } else {
      patchRegion('local-browser-stage', renderLocalBrowserHomeHtml(s));
    }
    ensureBrowserStageObserver();
  }
  requestAnimationFrame(() => syncNativeBrowserBounds(currentState || s));
}

function scrollTranscriptToBottom(smooth = false) {
  transcriptPinnedBottom = true;
  programmaticScrollUntil = Date.now() + (smooth ? 420 : 120);
  requestAnimationFrame(() => {
    const el = document.getElementById('transcript-messages');
    if (!el) return;
    if (smooth && typeof el.scrollTo === 'function') {
      el.scrollTo({ top: el.scrollHeight, behavior: 'smooth' });
    } else {
      el.scrollTop = el.scrollHeight;
    }
  });
}

function triggerAnim(el, cls, ms = 620) {
  if (!el) return;
  if (el._animTimer) clearTimeout(el._animTimer);
  el.classList.remove(cls);
  void el.offsetWidth;
  el.classList.add(cls);
  el._animTimer = setTimeout(() => {
    el.classList.remove(cls);
    el._animTimer = null;
  }, ms);
}
const localDrafts = {};
const shellCmdHistory = [];
let shellCmdIdx = 0;

function closeMenus() {
  localPop = { threadMenu: false, manageMenu: false, localMenu: false, effortMenu: false, bellMenu: false, accountMenu: false, homeBranchMenu: false, contextMenu: false, cmdk: false };
}

function buildCmdkItems(s, query = '') {
  if (!s) return [];
  const items = [
    { group: 'Actions', id: 'act:new-chat', label: 'New chat session', ico: 'pencil', kbd: 'Ctrl+N', run: () => callRust('new_session') },
    { group: 'Actions', id: 'act:browser', label: 'Open Local Browser & Google Search', ico: 'globe', kbd: 'Panel', run: () => { if (!s.auxOpen) callRust('toggle_aux_panel'); callRust('select_right_tab', [0]); } },
    { group: 'Actions', id: 'act:files', label: 'Open Workspace Files', ico: 'folder', kbd: 'Panel', run: () => { if (!s.auxOpen) callRust('toggle_aux_panel'); callRust('select_right_tab', [1]); } },
    { group: 'Actions', id: 'act:terminal', label: 'Open Interactive Terminal', ico: 'terminal', kbd: 'Panel', run: () => { if (!s.auxOpen) callRust('toggle_aux_panel'); callRust('select_right_tab', [2]); } },
    { group: 'Actions', id: 'act:changes', label: 'Open Git Changes & Diff', ico: 'gitBranch', kbd: 'Panel', run: () => { if (!s.auxOpen) callRust('toggle_aux_panel'); callRust('select_right_tab', [3]); } },
    { group: 'Actions', id: 'act:theme', label: s.isLight ? 'Switch to Obsidian Dark theme' : 'Switch to Porcelain Light theme', ico: s.isLight ? 'moon' : 'sun', kbd: 'Theme', run: () => callRust('select_palette', [s.isLight ? 'wiggle' : 'wiggle-light']) },
    { group: 'Actions', id: 'act:project', label: 'Switch workspace folder...', ico: 'folderOpen', kbd: 'Ctrl+O', run: () => setProp('projectPickerOpen', true) },
    { group: 'Actions', id: 'act:compact', label: 'Compact conversation context', ico: 'sparkles', kbd: '/compact', run: () => callRust('compact_context') },
    { group: 'Actions', id: 'act:settings', label: 'Open Settings', ico: 'settings', kbd: 'Prefs', run: () => setProp('settingsOpen', true) },
    { group: 'Actions', id: 'act:replay-splash', label: 'Replay startup splash screen', ico: 'sparkles', kbd: 'Intro', run: () => { if (typeof window.__wigglePlaySplash === 'function') window.__wigglePlaySplash({ replay: true }); } },
    { group: 'Actions', id: 'act:restart', label: 'Restart Wiggle Engine', ico: 'refreshCw', kbd: 'ACP', run: () => callRust('restart_engine') },
  ];
  for (const sess of (s.sessions || []).slice(0, 12)) {
    items.push({
      group: 'Chats',
      id: `sess:${sess.id}`,
      label: sess.name || 'Untitled session',
      sub: sess.cwd || '',
      ico: sess.running ? 'zap' : 'messageSquare',
      kbd: sess.active ? 'Active' : '',
      run: () => callRust('select_session', [sess.id]),
    });
  }
  for (const m of (s.models || []).slice(0, 20)) {
    items.push({
      group: 'Models',
      id: `model:${m.value}`,
      label: m.label || m.value,
      sub: m.description || 'Model',
      ico: 'sparkles',
      kbd: m.selected ? 'Active' : '',
      run: () => callRust('select_model', [m.value]),
    });
  }
  const q = query.trim().toLowerCase();
  if (!q) return items.slice(0, 14);
  return items.filter((it) => `${it.label} ${it.sub || ''} ${it.group}`.toLowerCase().includes(q)).slice(0, 18);
}

function renderCmdkListHtml(s) {
  const items = buildCmdkItems(s, cmdkQuery);
  if (cmdkIdx >= items.length) cmdkIdx = Math.max(0, items.length - 1);
  let lastGroup = '';
  const listHtml = items.map((it, idx) => {
    const grp = it.group !== lastGroup ? `<div class="cmdk-group-label">${esc(it.group)}</div>` : '';
    lastGroup = it.group;
    return `${grp}<button type="button" class="cmdk-item${idx === cmdkIdx ? ' is-selected' : ''}" data-action="run-cmdk" data-idx="${idx}">
      <span class="cmdk-item-ico">${icon(it.ico)}</span>
      <span class="cmdk-item-label">${esc(it.label)}</span>
      ${it.sub ? `<span class="cmdk-item-sub">${esc(it.sub)}</span>` : ''}
      ${it.kbd ? `<kbd class="wiggle-kbd cmdk-item-kbd">${esc(it.kbd)}</kbd>` : ''}
    </button>`;
  }).join('');
  return listHtml || '<div class="explorer-empty" style="padding:20px">No matching commands, chats, or models.</div>';
}

function renderCmdkModal(s) {
  if (!localPop.cmdk || !s) return '';
  return `<div class="modal-backdrop" data-action="close-modals">
    <div id="wiggle-cmdk" class="modal modal-panel cmdk-panel">
      <div class="cmdk-head">
        <span class="cmdk-search-ico">${icon('search')}</span>
        <input id="cmdk-search-input" class="cmdk-input" type="text" placeholder="Type a command, switch model, or jump to a chat..." value="${esc(cmdkQuery)}" autocomplete="off" spellcheck="false" />
        <kbd class="wiggle-kbd">Esc</kbd>
      </div>
      <div id="cmdk-list" class="cmdk-list">${renderCmdkListHtml(s)}</div>
    </div>
  </div>`;
}

export function ipc(type, payload = {}) {
  try {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(JSON.stringify({ type, ...payload }));
    }
  } catch (err) {
    console.error('ipc error', err);
  }
}

export function callRust(name, args = [], set = undefined) {
  ipc('call', { name, args, ...(set ? { set } : {}) });
}

export function setProp(prop, value, silent = false) {
  ipc('set', { prop, value, silent });
}

function applyRootAttributes(s) {
  const html = document.documentElement;
  html.setAttribute('data-theme', s.isLight ? 'light' : 'dark');
  html.setAttribute('data-density', s.isCompact ? 'compact' : 'comfortable');
  html.setAttribute('data-contrast', s.isHighContrast ? 'strong' : 'default');
  html.removeAttribute('data-wallpaper');
  html.removeAttribute('data-wallpaper-backdrop');
  html.removeAttribute('data-wallpaper-raw');
  html.style.removeProperty('--wallpaper-backdrop');
  html.style.removeProperty('--wallpaper-raw');
}

function captureFocus() {
  const el = document.activeElement;
  if (!el || !el.id) return null;
  if (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT') {
    return {
      id: el.id,
      start: el.selectionStart ?? null,
      end: el.selectionEnd ?? null,
      val: el.value,
    };
  }
  return { id: el.id };
}

function restoreFocus(snap) {
  if (!snap || !snap.id) return;
  const el = document.getElementById(snap.id);
  if (!el) return;
  el.focus({ preventScroll: true });
  if (typeof snap.start === 'number' && typeof el.setSelectionRange === 'function') {
    if (typeof snap.val === 'string' && el.value !== snap.val) {
      el.value = snap.val;
    }
    try {
      el.setSelectionRange(snap.start, snap.end ?? snap.start);
    } catch {}
  }
}

function syncFooterInPlace(existing, nextNode) {
  const nextFooter = nextNode.querySelector('.msg-footer');
  const curFooter = existing.querySelector('.msg-footer');
  if (!nextFooter) return;
  if (!curFooter) {
    existing.appendChild(nextFooter.cloneNode(true));
    return;
  }
  const curCopy = curFooter.querySelector('.msg-copy');
  const nextCopy = nextFooter.querySelector('.msg-copy');
  if (curCopy && nextCopy) {
    const nextText = nextCopy.getAttribute('data-text') || '';
    if (curCopy.getAttribute('data-text') !== nextText) {
      curCopy.setAttribute('data-text', nextText);
    }
  }
  const curFork = curFooter.querySelector('.msg-fork');
  const nextFork = nextFooter.querySelector('.msg-fork');
  if (curFork && nextFork) {
    for (const attr of ['data-msg-idx', 'data-turn', 'data-id']) {
      const v = nextFork.getAttribute(attr);
      if (v !== null && curFork.getAttribute(attr) !== v) {
        curFork.setAttribute(attr, v);
      }
    }
  }
}

function countProseChars(root) {
  if (!root) return 0;
  let total = 0;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      const p = node.parentElement;
      if (!p || p.closest('.md-code-head, .md-copy')) return NodeFilter.FILTER_REJECT;
      return node.nodeValue ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
    },
  });
  let n;
  while ((n = walker.nextNode())) total += Array.from(n.nodeValue).length;
  return total;
}

function getCharAtProseOffset(root, targetOffset) {
  if (!root || targetOffset < 0) return { ch: '', inCode: false };
  let seen = 0;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      const p = node.parentElement;
      if (!p || p.closest('.md-code-head, .md-copy')) return NodeFilter.FILTER_REJECT;
      return node.nodeValue ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
    },
  });
  let n;
  while ((n = walker.nextNode())) {
    const chars = Array.from(n.nodeValue);
    if (targetOffset < seen + chars.length) {
      return {
        ch: chars[targetOffset - seen],
        inCode: Boolean(n.parentElement && n.parentElement.closest('pre, code')),
      };
    }
    seen += chars.length;
  }
  return { ch: '', inCode: false };
}

function syncStreamTextSegment(seg, targetChars, budgetObj, now) {
  const want = Math.min(targetChars.length, budgetObj.left);
  budgetObj.left -= want;
  const wantText = targetChars.slice(0, want).join('');

  if (seg._renderedText === wantText) {
    // Collapse expired .stream-char spans into plain text to keep DOM light without touching active spans
    const children = seg.childNodes;
    for (let i = 0; i < children.length; i++) {
      const c = children[i];
      if (c.nodeType === 1 && c.classList && c.classList.contains('stream-char')) {
        if (now - (c._born || 0) > 260) {
          const prev = c.previousSibling;
          if (prev && prev.nodeType === 3) {
            prev.nodeValue += c.textContent;
            c.remove();
            i--;
          } else {
            seg.replaceChild(document.createTextNode(c.textContent), c);
          }
        }
      }
    }
    return;
  }

  const prevChars = seg._renderedChars || [];
  const prevLen = prevChars.length;
  const prevText = seg._renderedText || '';
  if (want >= prevLen && wantText.startsWith(prevText)) {
    // Pure append: never touch existing characters or active .stream-char spans
    for (let k = prevLen; k < want; k++) {
      const ch = targetChars[k];
      if (ch === '\n' || ch === '\r') {
        seg.appendChild(document.createTextNode(ch));
      } else {
        const sp = document.createElement('span');
        sp.className = 'stream-char';
        sp._born = now;
        sp.textContent = ch;
        seg.appendChild(sp);
      }
    }
  } else {
    // Prefix changed (e.g. markdown parser split/closed an inline token): preserve matching prefix
    let common = 0;
    const minLen = Math.min(prevLen, want);
    while (common < minLen && prevChars[common] === targetChars[common]) common++;
    if (common === 0) {
      seg.textContent = wantText;
    } else {
      if (common < prevLen) {
        seg.textContent = targetChars.slice(0, common).join('');
      }
      for (let k = common; k < want; k++) {
        const ch = targetChars[k];
        if (ch === '\n' || ch === '\r') {
          seg.appendChild(document.createTextNode(ch));
        } else {
          const sp = document.createElement('span');
          sp.className = 'stream-char';
          sp._born = now;
          sp.textContent = ch;
          seg.appendChild(sp);
        }
      }
    }
  }
  seg._renderedText = wantText;
  seg._renderedChars = targetChars.slice(0, want);
}

function syncElementChildrenInPlace(liveEl, targetEl, budgetObj, now) {
  const targetChildren = Array.from(targetEl.childNodes);
  let liveIdx = 0;

  for (let i = 0; i < targetChildren.length; i++) {
    const tChild = targetChildren[i];
    if (tChild.nodeType === 3) {
      const chars = Array.from(tChild.nodeValue || '');
      if (chars.length === 0) continue;
      if (budgetObj.left <= 0) break;

      let seg = liveEl.childNodes[liveIdx];
      if (!seg || seg.nodeType !== 1 || !seg.classList.contains('stream-text')) {
        const nextSeg = document.createElement('span');
        nextSeg.className = 'stream-text';
        if (seg) {
          liveEl.replaceChild(nextSeg, seg);
        } else {
          liveEl.appendChild(nextSeg);
        }
        seg = nextSeg;
      }
      syncStreamTextSegment(seg, chars, budgetObj, now);
      liveIdx++;
    } else if (tChild.nodeType === 1) {
      const isStaticChrome = tChild.classList.contains('md-code-head') || tChild.classList.contains('md-copy');
      if (!isStaticChrome && budgetObj.left <= 0) break;

      let liveChild = liveEl.childNodes[liveIdx];
      const sameShape =
        liveChild &&
        liveChild.nodeType === 1 &&
        liveChild.tagName === tChild.tagName &&
        liveChild.className === tChild.className;

      if (!sameShape) {
        const cloned = isStaticChrome
          ? tChild.cloneNode(true)
          : document.createElement(tChild.tagName.toLowerCase());
        if (!isStaticChrome) {
          for (const attr of tChild.attributes) {
            cloned.setAttribute(attr.name, attr.value);
          }
        }
        if (liveChild) {
          liveEl.replaceChild(cloned, liveChild);
        } else {
          liveEl.appendChild(cloned);
        }
        liveChild = cloned;
      } else {
        for (const attr of tChild.attributes) {
          if (liveChild.getAttribute(attr.name) !== attr.value) {
            liveChild.setAttribute(attr.name, attr.value);
          }
        }
      }

      if (!isStaticChrome) {
        syncElementChildrenInPlace(liveChild, tChild, budgetObj, now);
      } else if (liveChild.innerHTML !== tChild.innerHTML) {
        liveChild.innerHTML = tChild.innerHTML;
      }
      liveIdx++;
    }
  }

  while (liveEl.childNodes.length > liveIdx) {
    liveEl.lastChild.remove();
  }
}

function ensureArticleStreamState(article) {
  if (article._streamState) return article._streamState;
  const state = {
    targetProse: null,
    totalChars: 0,
    revealedChars: 0,
    nextAt: 0,
    rafId: 0,
    finishing: false,
  };
  article._streamState = state;
  return state;
}

function stepArticleStream(article) {
  const st = article._streamState;
  if (!st || !st.targetProse) return;
  const liveProse = article.querySelector('.prose');
  if (!liveProse) {
    st.rafId = 0;
    return;
  }

  const now = performance.now();
  let advanced = false;
  let emittedThisFrame = 0;
  if (st.nextAt === 0) st.nextAt = now;

  while (st.revealedChars < st.totalChars && now >= st.nextAt && emittedThisFrame < 24) {
    const { ch, inCode } = getCharAtProseOffset(st.targetProse, st.revealedChars);
    st.revealedChars += 1;
    emittedThisFrame += 1;
    advanced = true;

    const backlog = st.totalChars - st.revealedChars;
    const isWordSpace = ch === ' ' || ch === '\t';
    let delay;
    if (ch === '\n' || ch === '\r') {
      delay = 8;
    } else if (st.finishing) {
      delay = isWordSpace ? (inCode ? 10 : backlog > 150 ? 18 : 38) : (backlog > 150 ? 4 : 8);
    } else if (backlog > 220) {
      delay = isWordSpace ? (inCode ? 8 : 20) : 4;
    } else if (backlog > 80) {
      delay = isWordSpace ? (inCode ? 14 : 42) : 8;
    } else {
      delay = isWordSpace ? (inCode ? 18 : 75) : 12;
    }
    if (isWordSpace && !inCode) {
      st.nextAt = now + delay;
      // Stop this frame on word boundary so the current word finishes its morph before the next word starts
      break;
    }
    st.nextAt = Math.max(st.nextAt + delay, now - 16);
  }
  if (emittedThisFrame >= 24) {
    st.nextAt = now;
  }

  if (advanced || st.revealedChars >= st.totalChars) {
    syncElementChildrenInPlace(liveProse, st.targetProse, { left: st.revealedChars }, now);
  }

  // Keep ticking until queue drains and all .stream-char spans have settled
  const hasActiveChars = Boolean(liveProse.querySelector('.stream-char'));
  if (st.revealedChars < st.totalChars || hasActiveChars) {
    st.rafId = requestAnimationFrame(() => stepArticleStream(article));
  } else {
    st.rafId = 0;
    if (st.finishing && st.targetProse) {
      liveProse.innerHTML = st.targetProse.innerHTML;
      article._streamState = null;
    }
  }
}

function updateStreamingArticleInPlace(existing, nextNode, isBusy) {
  syncFooterInPlace(existing, nextNode);
  const nextProse = nextNode.querySelector('.prose');
  if (!nextProse) return;

  const st = ensureArticleStreamState(existing);
  st.targetProse = nextProse;
  st.totalChars = countProseChars(nextProse);
  st.finishing = !isBusy;

  if (st.revealedChars > st.totalChars) {
    st.revealedChars = st.totalChars;
  }

  if (!st.rafId) {
    if (st.nextAt === 0) st.nextAt = performance.now();
    st.rafId = requestAnimationFrame(() => stepArticleStream(existing));
  }
}

function patchTranscriptBlocks(container, blocks, isBusy = false, animateNew = false) {
  if (!container) return;
  const tpl = document.createElement('template');
  while (container.children.length > blocks.length) {
    const last = container.lastElementChild;
    if (last._streamState && last._streamState.rafId) {
      cancelAnimationFrame(last._streamState.rafId);
    }
    last.remove();
  }
  for (let i = 0; i < blocks.length; i++) {
    const html = blocks[i];
    const existing = container.children[i];
    const isLastBlock = i === blocks.length - 1;
    if (existing && existing._rawHtml === html) {
      if (existing._streamState && (!isBusy || !isLastBlock)) {
        existing._streamState.finishing = true;
      }
      continue;
    }
    tpl.innerHTML = html;
    const nextNode = tpl.content.firstElementChild;
    if (!nextNode) continue;

    const isAssistant =
      nextNode.classList.contains('msg') &&
      nextNode.classList.contains('assistant');
    const isLastAssistant = isLastBlock && isAssistant;
    const canStreamInPlace =
      existing &&
      isAssistant &&
      existing.classList.contains('msg') &&
      existing.classList.contains('assistant') &&
      ((isLastAssistant && isBusy) || existing._streamState);

    if (canStreamInPlace) {
      existing._rawHtml = html;
      updateStreamingArticleInPlace(existing, nextNode, isBusy && isLastAssistant);
      continue;
    }

    if (
      existing &&
      existing.classList.contains('acts') &&
      nextNode.classList.contains('acts')
    ) {
      existing._rawHtml = html;
      existing.className = nextNode.className;
      const curList = existing.querySelector('.acts-list');
      const nextList = nextNode.querySelector('.acts-list');
      const curHead = existing.querySelector('.acts-head-row');
      const nextHead = nextNode.querySelector('.acts-head-row');
      if (curHead && nextHead && curHead.innerHTML !== nextHead.innerHTML) {
        const curSpin = curHead.querySelector('.agent-spinner');
        const nextSpin = nextHead.querySelector('.agent-spinner');
        if (curSpin && nextSpin) {
          const curLabel = curHead.querySelector('.acts-label');
          const nextLabel = nextHead.querySelector('.acts-label');
          if (curLabel && nextLabel && curLabel.textContent !== nextLabel.textContent) {
            curLabel.textContent = nextLabel.textContent;
          }
        } else {
          curHead.innerHTML = nextHead.innerHTML;
        }
      }
      if (curList && nextList) {
        if (curList.innerHTML !== nextList.innerHTML) {
          curList.innerHTML = nextList.innerHTML;
        }
      } else if (!curList && nextList) {
        existing.appendChild(nextList);
      } else if (curList && !nextList) {
        curList.remove();
      }
      continue;
    }

    nextNode._rawHtml = html;
    if (existing) {
      if (existing._streamState && existing._streamState.rafId) {
        cancelAnimationFrame(existing._streamState.rafId);
      }
      container.replaceChild(nextNode, existing);
    } else {
      container.appendChild(nextNode);
      if (animateNew) {
        playEnterMorph(nextNode, 'msg');
      }
      if (isBusy && isLastAssistant) {
        const liveProse = nextNode.querySelector('.prose');
        const targetProse = liveProse ? liveProse.cloneNode(true) : null;
        if (liveProse && targetProse) {
          liveProse.innerHTML = '';
          const st = ensureArticleStreamState(nextNode);
          st.targetProse = targetProse;
          st.totalChars = countProseChars(targetProse);
          st.revealedChars = 0;
          st.nextAt = performance.now();
          st.rafId = requestAnimationFrame(() => stepArticleStream(nextNode));
        }
      }
    }
  }
}

function patchRegion(id, html) {
  const el = document.getElementById(id);
  if (!el) return false;
  if (el._lastHtml === html || el.innerHTML === html) return false;
  const focus = el.contains(document.activeElement) ? captureFocus() : null;
  isPatchingDom = true;
  try {
    el.innerHTML = html;
    el._lastHtml = html;
  } finally {
    isPatchingDom = false;
  }
  if (focus) restoreFocus(focus);
  return true;
}

function renderContextRingSvg(percent = 0) {
  const pct = Math.min(100, Math.max(0, Number(percent) || 0));
  const r = 7;
  const c = 2 * Math.PI * r;
  const offset = c * (1 - pct / 100);
  const stroke = pct >= 85 ? 'var(--danger)' : pct >= 70 ? 'var(--warning)' : 'var(--muted)';
  return `<svg width="18" height="18" viewBox="0 0 20 20" aria-hidden="true">
    <circle cx="10" cy="10" r="${r}" fill="none" stroke="var(--border)" stroke-width="2.2" />
    <circle cx="10" cy="10" r="${r}" fill="none" stroke="${stroke}" stroke-width="2.2" stroke-linecap="round" stroke-dasharray="${c.toFixed(2)}" stroke-dashoffset="${offset.toFixed(2)}" transform="rotate(-90 10 10)" />
  </svg>`;
}

function getHubClockInfo() {
  const now = new Date();
  const h24 = now.getHours();
  const period = h24 < 5 ? 'night' : h24 < 12 ? 'morning' : h24 < 17 ? 'afternoon' : 'evening';
  const h12 = h24 % 12 || 12;
  const mins = String(now.getMinutes()).padStart(2, '0');
  const meridiem = h24 >= 12 ? 'PM' : 'AM';
  return { hm: `${h12}:${mins}`, meridiem, period };
}

function patchTopBar(s) {
  const slot = document.getElementById('topbar-slot');
  if (!slot) return;
  if (!document.getElementById('tb-leading-slot')) {
    slot.innerHTML = `<header class="studio-topbar" data-drag-strip="1">
      <div id="tb-leading-slot" class="studio-topbar-left"></div>
      <div id="tb-center-slot" style="display:flex;justify-content:center;min-width:0"></div>
      <div id="tb-right-slot" class="studio-topbar-right">
        <div id="tb-controls-slot" style="display:inline-flex;align-items:center;gap:6px"></div>
        <div id="tb-win-slot" class="window-controls"></div>
      </div>
    </header>`;
  }

  const openTabs = s.openTabs || [];
  const activeTab = openTabs.find((t) => t.active) || {};

  patchRegion('tb-leading-slot', `<button type="button" class="studio-brand-pill" data-action="go-home" title="Wiggle Studio Home" aria-label="Wiggle Studio Home">
      ${wiggleBrandLockupHtml(19)}
    </button>
    <button type="button" class="icon-button quiet" data-action="nav-back" ${s.canGoBack ? '' : 'disabled'} title="Back">${icon('arrowLeft')}</button>
    <button type="button" class="icon-button quiet" data-action="nav-forward" ${s.canGoForward ? '' : 'disabled'} title="Forward">${icon('arrowRight')}</button>
    <button type="button" class="studio-breadcrumb-pill" data-action="pick-project" title="${esc(s.workspaceFull || s.workspace)} · Switch workspace">
      ${icon('folderOpen')}
      <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(s.workspace || 'Workspace')}</span>
      ${s.branch ? `<span class="crumb-sep">/</span><span class="crumb-branch">${esc(s.branch)}</span>` : ''}
    </button>
    <div style="position:relative">
      <button type="button" class="studio-session-pill" data-action="toggle-thread-menu" title="Open sessions & tabs">
        <span class="studio-status-dot${s.isBusy || activeTab.running ? ' busy' : ''}"></span>
        <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(s.activeName || 'New thread')}</span>
        ${icon('chevronDown')}
      </button>
      ${localPop.threadMenu ? `<div class="header-menu" data-pop-key="threadMenu" style="top:calc(100% + 6px);left:0;right:auto;min-width:260px">
        <div class="header-menu-label">Open threads (${openTabs.length})</div>
        ${openTabs.map((t) => `<div style="display:flex;align-items:center">
          <button type="button" class="header-menu-item" style="flex:1" data-action="select-tab" data-id="${t.sessionId}">
            ${t.running ? '<span class="threads-row-dot running"></span>' : t.unread ? '<span class="threads-row-dot" style="background:var(--ok,#4ade80)"></span>' : t.hasBranch ? icon('gitFork') : ''}
            <span style="flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(t.title)}</span>
            ${t.active ? `<span class="header-menu-check">${icon('check')}</span>` : ''}
          </button>
          <button type="button" class="icon-button quiet" data-action="close-tab" data-id="${t.sessionId}">${icon('x')}</button>
        </div>`).join('')}
        <div class="header-menu-sep"></div>
        <button type="button" class="header-menu-item" data-action="new-tab">${icon('plus')} <span>New thread tab</span></button>
      </div>` : ''}
    </div>`);

  patchRegion('tb-center-slot', `<button type="button" class="studio-omni-btn" data-action="toggle-cmdk" title="Command Palette (Ctrl+K)">
      ${icon('search')}
      <span>Search chats, files, models &amp; commands...</span>
      <kbd class="wiggle-kbd">Ctrl K</kbd>
    </button>`);

  const codeMode = (s.codeChatMode ?? 0) === 0;
  patchRegion('tb-controls-slot', `<div class="mode-pills" title="Agent mode">
      <button type="button" class="mode-pill${codeMode ? ' active' : ''}" data-action="set-code-chat" data-val="0">Code</button>
      <button type="button" class="mode-pill${!codeMode ? ' active' : ''}" data-action="set-code-chat" data-val="1">Chat</button>
    </div>
    <div style="position:relative">
      <button type="button" class="studio-session-pill" data-action="toggle-manage-menu" title="Session & engine actions">
        <span>Actions</span>
        ${icon('chevronDown')}
      </button>
      ${localPop.manageMenu ? `<div class="header-menu" data-pop-key="manageMenu" style="top:calc(100% + 6px);right:0;min-width:210px">
        <button type="button" class="header-menu-item" data-action="fork-session">${icon('gitFork')} <span>Fork thread</span></button>
        <button type="button" class="header-menu-item" data-action="compact-context">${icon('sparkles')} <span>Compact context</span></button>
        <button type="button" class="header-menu-item" data-action="run-review">${icon('fileDiff')} <span>Run code review</span></button>
        <div class="header-menu-sep"></div>
        <button type="button" class="header-menu-item" data-action="open-external-terminal">${icon('terminal')} <span>Open external shell</span></button>
        <button type="button" class="header-menu-item" data-action="restart-engine">${icon('refreshCw')} <span>Restart engine</span></button>
      </div>` : ''}
    </div>`);

  patchRegion('tb-win-slot', `<button type="button" class="window-control window-control-min" data-action="win-min" title="Minimize" aria-label="Minimize"><svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M2.6 6h6.8"/></svg></button>
    <button type="button" class="window-control window-control-max" data-action="win-max" title="${s.isMaximized ? 'Restore' : 'Maximize'}" aria-label="${s.isMaximized ? 'Restore' : 'Maximize'}"><svg viewBox="0 0 12 12" fill="currentColor"><path d="M3.2 8.8V4.6l4.2 4.2H3.2zm5.6-5.6v4.2L4.6 3.2h4.2z"/></svg></button>
    <button type="button" class="window-control window-control-close" data-action="win-close" title="Close" aria-label="Close"><svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M3.2 3.2l5.6 5.6M8.8 3.2L3.2 8.8"/></svg></button>`);
}

function renderRail(s) {
  const isHomeActive = !s.settingsOpen && (!s.items || s.items.length === 0);
  const diffCount = (s.changedFiles || []).length;
  const unread = s.unreadCount || 0;
  const dockTools = [
    { id: 0, ico: 'globe', label: 'Local Browser', badge: '' },
    { id: 1, ico: 'files', label: 'Files Explorer', badge: '' },
    { id: 2, ico: 'terminal', label: 'Interactive Terminal', badge: '' },
    { id: 3, ico: 'fileDiff', label: 'Changes & Git Diff', badge: diffCount ? (diffCount > 99 ? '99+' : String(diffCount)) : '' },
    { id: 4, ico: 'barChart', label: 'Usage & Quota', badge: '' },
    { id: 5, ico: 'bookOpen', label: 'Workspace Skills', badge: '' },
  ];
  return `<aside class="studio-dock" aria-label="Activity dock">
    <div class="studio-dock-group" data-morph-group="dock-top">
      <button type="button" class="studio-dock-btn${isHomeActive ? ' is-active' : ''}" data-action="go-home" title="Studio Home">${icon('home')}</button>
      <button type="button" class="studio-dock-btn${s.sidebarOpen && !s.settingsOpen ? ' is-active' : ''}" data-action="toggle-sidebar" title="Toggle Threads Drawer (Ctrl+B)">${icon('panelLeft')}</button>
      <div class="studio-dock-sep"></div>
      ${dockTools.map((t) => {
        const active = Boolean(s.auxOpen && !s.settingsOpen && s.rightTab === t.id);
        return `<button type="button" class="studio-dock-btn${active ? ' is-active' : ''}" data-action="switch-right-tab" data-dock-toggle="1" data-id="${t.id}" title="${t.label}" aria-label="${t.label}">
          ${icon(t.ico)}
          ${t.badge ? `<span class="studio-dock-badge">${t.badge}</span>` : ''}
        </button>`;
      }).join('')}
    </div>
    <div class="studio-dock-group">
      <button type="button" class="studio-dock-btn" data-action="toggle-theme" title="${s.isLight ? 'Switch to Dark Studio theme' : 'Switch to Alabaster Light theme'}">${icon(s.isLight ? 'moon' : 'sun')}</button>
      <div style="position:relative">
        <button type="button" class="studio-dock-btn${localPop.bellMenu ? ' is-active' : ''}" data-action="toggle-bell" title="Notifications (${unread} unread)">
          ${icon('bell')}
          ${unread > 0 ? `<span class="studio-dock-badge">${unread > 9 ? '9+' : unread}</span>` : ''}
        </button>
        ${localPop.bellMenu ? `<div class="header-menu" data-pop-key="bellMenu" style="left:calc(100% + 10px);right:auto;bottom:0;top:auto;min-width:290px;max-height:360px;overflow-y:auto">
          <div style="display:flex;align-items:center;justify-content:space-between;padding:4px 8px">
            <span class="header-menu-label" style="padding:0">Notifications</span>
            <div style="display:flex;gap:6px">
              ${(s.notifications || []).length ? `<button type="button" class="btn" style="min-height:20px;margin:0;padding:0 6px;font-size:var(--font-size-caption)" data-action="clear-notifications">Clear</button>` : ''}
              <button type="button" class="btn" style="min-height:20px;margin:0;padding:0 6px;font-size:var(--font-size-caption)" data-action="open-settings-sec" data-sec="1">Settings</button>
            </div>
          </div>
          <div class="header-menu-note">${esc(s.engineInfo)} · ${esc(s.status)}</div>
          ${(s.notifications || []).slice(0, 8).map((n) => `<div style="padding:6px 8px;border-top:1px solid var(--border);font-size:var(--font-size-ui)">
            <div style="display:flex;justify-content:space-between;gap:6px;font-weight:500;color:${n.kind === 'error' ? 'var(--danger-text)' : 'var(--text)'}">
              <span>${esc(n.title)}</span>
              <span style="font-size:var(--font-size-caption);color:var(--faint)">${esc(n.time)}</span>
            </div>
            <div style="font-size:var(--font-size-label);color:var(--muted);margin-top:2px">${esc(n.detail)}</div>
          </div>`).join('') || (s.notice
            ? `<div style="padding:6px 8px;font-size:var(--font-size-ui);color:${s.noticeIsError ? 'var(--danger-text)' : 'var(--text)'}">${esc(s.notice)}</div>`
            : '<div style="padding:8px;font-size:var(--font-size-label);color:var(--faint)">No notifications yet.</div>')}
        </div>` : ''}
      </div>
      <button id="sb-settings-btn" type="button" class="studio-dock-btn${s.settingsOpen ? ' is-active' : ''}" data-action="open-settings" title="Settings">${icon('settings')}</button>
      <button id="sb-help-btn" type="button" class="studio-dock-btn${s.helpModalOpen ? ' is-active' : ''}" data-action="open-help" title="Help &amp; Shortcuts">${icon('helpCircle')}</button>
      <div style="position:relative">
        <button type="button" class="studio-avatar-btn" data-action="toggle-account-menu" title="Account &amp; Quota (${(s.usageRemaining >= 0 ? s.usageRemaining : 100)}% remaining)">TW</button>
        ${localPop.accountMenu ? `<div class="header-menu" data-pop-key="accountMenu" style="left:calc(100% + 10px);right:auto;bottom:0;top:auto;min-width:240px">
          <div style="padding:8px 10px">
            <div style="font-weight:600;font-size:var(--font-size-ui)">${esc(s.gitAuthor || 'Local Workspace User')}</div>
            <div style="font-size:var(--font-size-label);color:var(--muted);margin-top:2px">Quota: ${s.usageRemaining >= 0 ? s.usageRemaining + '%' : 'Unlimited'} · Streak: ${s.streakDays || 0}d · Today: ${esc(s.dailyHoursLabel)}</div>
          </div>
          <div class="header-menu-sep"></div>
          <button type="button" class="header-menu-item" data-action="open-settings-sec" data-sec="2">${icon('user')} <span>Account &amp; Identity</span></button>
          <button type="button" class="header-menu-item" data-action="open-settings-sec" data-sec="4">${icon('barChart')} <span>Usage &amp; Quota</span></button>
          <button type="button" class="header-menu-item" data-action="open-settings-sec" data-sec="5">${icon('creditCard')} <span>Billing &amp; Plan</span></button>
        </div>` : ''}
      </div>
    </div>
  </aside>`;
}

function patchSidebar(s) {
  const container = document.getElementById('left-sidebar-content');
  if (!container) return;
  if (!document.getElementById('sb-projects-slot')) {
    container.innerHTML = `<div class="studio-drawer-head">
        <span class="studio-drawer-title">Workspaces</span>
        <button type="button" class="icon-button quiet" data-action="pick-project" title="Add or switch folder">${icon('folderPlus')}</button>
        <button type="button" class="icon-button quiet" data-action="toggle-sidebar-search" title="Filter threads">${icon('search')}</button>
        <button type="button" class="icon-button quiet" data-action="toggle-sidebar" title="Hide drawer (Ctrl+B)">${icon('x')}</button>
      </div>
      <div id="sb-search-slot"></div>
      <button type="button" class="studio-new-thread-btn" data-action="new-session">
        ${icon('plus')}
        <span>New thread</span>
        <kbd class="wiggle-kbd" style="margin-left:auto;background:rgba(0,0,0,0.08);border-color:rgba(0,0,0,0.16);color:inherit">Ctrl N</kbd>
      </button>
      <div class="studio-drawer-scroll">
        <div id="sb-projects-slot"></div>
      </div>
      <div id="sb-footer-slot" class="studio-drawer-foot">
        <span style="display:inline-flex;align-items:center;gap:4px;color:var(--warn)">${icon('flame')} <strong id="sb-streak-days">0</strong>d</span>
        <span style="color:var(--faint)">·</span>
        <span id="sb-quota-text" style="flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap"></span>
        <button id="sb-pause-btn" type="button" class="sidebar-mini-btn" data-action="toggle-session-pause"></button>
      </div>`;
  }

  const showSearch = sidebarSearchOpen || Boolean((s.query || '').trim());
  patchRegion('sb-search-slot', showSearch ? `<div style="padding:0 10px 8px">
    <input id="sidebar-query-input" class="control-input" placeholder="Filter threads..." value="${esc(s.query)}" style="width:100%;height:28px;font-size:var(--font-size-ui)" />
  </div>` : '');

  const sessions = s.sessions || [];
  const projects = s.projects || [];
  const needle = (s.query || '').trim().toLowerCase();
  const groupedHtml = projects.map((proj) => {
    const pSessions = sessions.filter((x) => (x.cwd || '').toLowerCase() === (proj.path || '').toLowerCase());
    if (needle && !pSessions.length) return '';
    return `<div>
      <div class="sidebar-project-head" data-action="toggle-project-expand" data-path="${esc(proj.path)}">
        ${icon(proj.expanded ? 'chevronDown' : 'chevronRight')}
        ${icon('folder')}
        <span class="proj-title">${esc(proj.name)}</span>
        <span class="sidebar-project-actions">
          <button type="button" class="sidebar-mini-btn" data-action="new-chat-project" data-path="${esc(proj.path)}" title="New thread in ${esc(proj.name)}">${icon('plus')}</button>
        </span>
      </div>
      ${proj.expanded ? pSessions.map((sess) => {
        if (s.renamingId === sess.id) {
          return `<div style="padding:2px 4px">
            <input id="sidebar-rename-input" class="sidebar-rename control-input" value="${esc(sess.name)}" data-id="${sess.id}" style="width:100%;height:26px;font-size:var(--font-size-ui)" />
          </div>`;
        }
        return `<div class="sidebar-thread${sess.active ? ' active' : ''}${sess.unread ? ' unread' : ''}" role="button" tabindex="0" aria-label="${esc(sess.name)}" data-action="select-session" data-id="${sess.id}">
          ${sess.running ? '<span class="threads-row-dot running"></span>' : sess.hasBranch ? `<span class="thread-fork-ico">${icon('gitFork')}</span>` : ''}
          <span class="sidebar-thread-title">${esc(sess.name)}</span>
          <span class="sidebar-thread-actions">
            <button type="button" class="sidebar-mini-btn" data-action="begin-rename" data-id="${sess.id}" title="Rename">${icon('pencil')}</button>
            <button type="button" class="sidebar-mini-btn" data-action="archive-session" data-id="${sess.id}" title="Archive">${icon('archive')}</button>
            <button type="button" class="sidebar-mini-btn" data-action="delete-session" data-id="${sess.id}" title="Delete">${icon('x')}</button>
          </span>
        </div>`;
      }).join('') : ''}
    </div>`;
  }).join('');

  patchRegion('sb-projects-slot', groupedHtml || '<div class="explorer-empty">No threads yet.</div>');

  const streakEl = document.getElementById('sb-streak-days');
  if (streakEl && streakEl.textContent !== String(s.streakDays || 0)) {
    streakEl.textContent = String(s.streakDays || 0);
  }
  const quotaTextEl = document.getElementById('sb-quota-text');
  const nextQuota = `${s.dailyHoursLabel || '0m'} · ${s.usageRemaining >= 0 ? s.usageRemaining + '%' : '∞'}`;
  if (quotaTextEl && quotaTextEl.textContent !== nextQuota) quotaTextEl.textContent = nextQuota;
  const pauseBtn = document.getElementById('sb-pause-btn');
  if (pauseBtn) {
    const nextTitle = s.sessionPaused ? 'Resume timer' : 'Pause timer';
    if (pauseBtn.getAttribute('title') !== nextTitle) pauseBtn.setAttribute('title', nextTitle);
    const nextIcon = icon(s.sessionPaused ? 'play' : 'pause');
    if (pauseBtn.innerHTML !== nextIcon) pauseBtn.innerHTML = nextIcon;
  }
}

function patchComposerSection(s, isHome) {
  const efforts = s.efforts || [];
  const branches = s.gitBranches || [];
  const modes = (s.modes && s.modes.length) ? s.modes : [
    { value: 'build', label: 'Build' },
    { value: 'plan', label: 'Plan' },
    { value: 'mission', label: 'Mission' },
  ];

  const recentThreads = (s.sessions || []).filter((x) => !x.active).slice(0, 3);
  const suggested = isHome
    ? `<div style="display:flex;flex-direction:column;gap:14px">
        <div class="studio-intent-pills">
          ${[
            ['folderOpen', 'Map repository', 'Explore this repository architecture, entry points, and modules'],
            ['fileDiff', 'Review diff', 'Inspect git status and uncommitted changes for bugs or regressions'],
            ['terminal', 'Run build & tests', 'Detect test suite, run tests, and diagnose any failures'],
            ['key', 'Inspect providers & MCP', 'Explain available model providers and configured MCP servers'],
          ].map(([ico, lbl, prm]) => `<button type="button" class="studio-intent-pill" data-action="send-prompt" data-prompt="${esc(prm)}">
            ${icon(ico)}
            <span>${esc(lbl)}</span>
          </button>`).join('')}
        </div>
        ${recentThreads.length ? `<div class="studio-recent-row">
          <span class="studio-recent-label">Recent</span>
          ${recentThreads.map((sess) => `<button type="button" class="studio-recent-chip" data-action="select-session" data-id="${sess.id}">
            ${icon('messageSquare')}
            <span>${esc(sess.name || 'Thread')}</span>
          </button>`).join('')}
        </div>` : ''}
      </div>`
    : '';

  const todosHtml = (s.todos || []).length
    ? (() => {
        const doneCount = s.todos.filter((t) => t.status === 'completed').length;
        const pct = Math.round((doneCount / s.todos.length) * 100);
        return `<div class="todo-dock">
          <div class="todo-dock-header">
            <span>Agent Plan</span>
            <span class="todo-dock-count" style="font-variant-numeric:tabular-nums">${doneCount} of ${s.todos.length}</span>
          </div>
          <div class="todo-progress-track"><span style="width:${pct}%"></span></div>
          <ul class="todo-dock-list">
            ${s.todos.map((t) => `<li class="todo-dock-item ${t.status === 'in_progress' ? 'active' : t.status === 'completed' ? 'done' : ''}">
              <span class="todo-dock-mark">${t.status === 'completed' ? icon('check') : t.status === 'in_progress' ? '<span class="agent-spinner"></span>' : ''}</span>
              <span class="todo-dock-text">${esc(t.content)}</span>
            </li>`).join('')}
          </ul>
        </div>`;
      })()
    : '';

  const permDiffHtml = s.permissionDiff
    ? `<pre class="md-pre diff" style="max-height:170px;overflow:auto;margin-bottom:8px;padding:6px 8px;border:1px solid var(--border);border-radius:8px">${s.permissionDiff.split('\n').map((ln) => {
        const cls = ln.startsWith('+') ? 'add' : ln.startsWith('-') ? 'del' : ln.startsWith('@@') ? 'hunk' : '';
        return `<div class="diff-line-row ${cls}"><span>${esc(ln)}</span></div>`;
      }).join('')}</pre>`
    : '';

  const permHtml = s.permissionPending
    ? `<div class="question-dock approval-card" style="width:min(calc(100% - 48px),var(--chat-content-max-width));margin:8px auto 0;padding:14px 16px">
        <div class="approval-card-head">
          <span class="approval-card-ico">${icon('shieldCheck')}</span>
          <div style="min-width:0;flex:1">
            <div style="font-weight:600;font-size:13.5px;color:var(--text)">${esc(s.permissionText || 'Permission required')}</div>
            ${s.permissionKind ? `<div style="font-size:11.5px;color:var(--muted)">${esc(s.permissionKind)}</div>` : ''}
          </div>
        </div>
        ${s.permissionDetail ? `<div class="permission-detail approval-card-cmd">${esc(s.permissionDetail)}</div>` : ''}
        ${permDiffHtml}
        <div style="display:flex;gap:6px;align-items:center;margin-bottom:10px">
          <input id="perm-text-input" class="control-input" placeholder="Optional clarification or reply..." value="${esc(localDrafts['perm-text-input'] || '')}" style="flex:1;height:30px;border:1px solid var(--border);background:var(--bg);padding:0 10px;font-size:var(--font-size-ui)" />
          <button type="button" class="btn" style="min-height:30px;margin:0;padding:0 12px" data-action="answer-perm-text">Reply</button>
        </div>
        <div style="display:flex;flex-wrap:wrap;gap:8px;justify-content:flex-end">
          ${(s.permissionOptions || []).length
            ? s.permissionOptions.map((o) => `<button type="button" class="btn" style="margin:0" data-action="answer-perm-opt" data-opt="${esc(o.value)}">${esc(o.label)}</button>`).join('')
            : `<button type="button" class="btn" style="margin:0" data-action="perm-reject">Reject</button>
               ${s.permissionHasAlways ? `<button type="button" class="btn" style="margin:0" data-action="perm-always">Always Allow</button>` : ''}
               <button type="button" class="btn primary" style="margin:0" data-action="perm-once">Allow Once</button>`}
        </div>
      </div>`
    : '';

  const chipsHtml = (s.attachments && s.attachments.length) || (s.diffComments && s.diffComments.length)
    ? `<div style="display:flex;flex-wrap:wrap;gap:6px;padding:8px 12px 0">
        ${(s.attachments || []).map((a) => `<span class="attachment-chip" style="display:inline-flex;align-items:center;gap:6px;padding:3px 8px;border-radius:var(--radius-round);background:var(--raised);border:1px solid var(--border);font-size:var(--font-size-label)">
          ${esc(a.label)}
          <button type="button" style="border:0;background:none;color:var(--faint);cursor:pointer;padding:0" data-action="remove-attachment" data-val="${esc(a.value)}">✕</button>
        </span>`).join('')}
        ${(s.diffComments || []).map((dc) => `<span class="comment-chip" style="display:inline-flex;align-items:center;gap:6px;padding:3px 8px;border-radius:var(--radius-round);background:var(--raised);border:1px solid var(--border);font-size:var(--font-size-label)">
          ${esc(dc.label)}
          <button type="button" style="border:0;background:none;color:var(--faint);cursor:pointer;padding:0" data-action="remove-diff-comment" data-target="${esc(dc.value)}">✕</button>
        </span>`).join('')}
      </div>`
    : '';

  const slashList = s.slashCommands || [];
  if (slashSelIdx >= slashList.length) slashSelIdx = Math.max(0, slashList.length - 1);
  const slashPop = s.slashMenuOpen
    ? `<div class="slash-menu" data-pop-key="slashMenu">${slashList.map((c, idx) => `<button type="button" class="slash-item${idx === slashSelIdx ? ' selected' : ''}" data-action="pick-slash" data-val="${esc(c.value)}">
        <span class="slash-name">/${esc(c.label)}</span>
        <span class="slash-hint">${esc(c.description)}</span>
      </button>`).join('')}</div>`
    : '';

  const mentionList = s.mentionFiles || [];
  if (mentionSelIdx >= mentionList.length) mentionSelIdx = Math.max(0, mentionList.length - 1);
  const mentionPop = s.mentionMenuOpen
    ? `<div class="slash-menu" data-pop-key="mentionMenu">${mentionList.map((f, idx) => `<button type="button" class="slash-item${idx === mentionSelIdx ? ' selected' : ''}" data-action="pick-mention" data-val="${esc(f.value)}">
        <span class="slash-name">@${esc(f.label)}</span>
        <span class="slash-hint">${esc(f.description)}</span>
      </button>`).join('') || '<div class="explorer-empty">No matching files</div>'}</div>`
    : '';

  const modelPop = s.modelPickerOpen
    ? `<div class="agent-menu" data-pop-key="modelPicker" style="left:0;right:auto;bottom:calc(100% + 8px);top:auto;width:390px">
        <div style="display:flex;gap:6px;padding:6px 8px">
          <input id="model-query-input" class="control-input" placeholder="Filter models..." value="${esc(s.modelQuery)}" style="flex:1;height:28px;border:1px solid var(--border);background:var(--bg);padding:0 10px;font-size:var(--font-size-ui)" />
          <button type="button" class="btn" style="min-height:28px;margin:0;${s.freeOnly ? 'background:var(--primary-action);color:var(--primary-action-text)' : ''}" data-action="toggle-free-only">Free only</button>
        </div>
        <div class="agent-menu-scroll" style="max-height:280px">
          ${(s.models || []).map((m) => `<button type="button" class="agent-option${m.selected ? ' active' : ''}" style="width:100%" data-action="select-model" data-val="${esc(m.value)}">
            <div class="agent-option-body">
              <div class="agent-option-title">${esc(m.label)}</div>
              <div class="agent-option-desc">${esc(m.description || 'Built-in model')}</div>
            </div>
            ${m.selected ? icon('check') : ''}
          </button>`).join('')}
        </div>
      </div>`
    : '';

  const worktrees = s.gitWorktrees || [];
  const localPopHtml = localPop.localMenu
    ? `<div class="header-menu workspace-panel" data-pop-key="localMenu" style="right:0;bottom:calc(100% + 8px);top:auto;min-width:290px;max-height:420px;overflow-y:auto">
        <div class="workspace-panel-project">
          ${icon('folderOpen')}
          <div class="workspace-panel-name">${esc(s.workspace)}</div>
          <div class="workspace-panel-path">${esc(s.workspaceFull)}</div>
        </div>
        <div class="workspace-panel-row">
          <span class="workspace-panel-row-label">Policy</span>
          <div class="mode-pills" style="margin-left:auto">
            <button type="button" class="mode-pill${s.approvalMode === 'suggest' ? ' active' : ''}" data-action="set-approval" data-mode="suggest">Ask</button>
            <button type="button" class="mode-pill${s.approvalMode === 'auto' ? ' active' : ''}" data-action="set-approval" data-mode="auto">Auto</button>
          </div>
        </div>
        ${branches.length ? `<div class="workspace-panel-row">
          <span class="workspace-panel-row-label">Branch</span>
          <select class="control-input" style="height:24px;border:1px solid var(--border);margin-left:auto;max-width:155px" data-action="checkout-branch">
            ${branches.map((b) => `<option value="${esc(b.value)}" ${b.selected ? 'selected' : ''}>${esc(b.label)}</option>`).join('')}
          </select>
        </div>
        <div style="display:flex;gap:4px;padding:4px 8px">
          <input id="local-new-branch-input" class="control-input" placeholder="New branch name..." value="${esc(localDrafts['local-new-branch-input'] || '')}" style="flex:1;height:24px;border:1px solid var(--border);background:var(--bg);padding:0 6px;font-size:var(--font-size-label)" />
          <button type="button" class="btn" style="min-height:24px;margin:0;padding:0 7px;font-size:var(--font-size-caption)" data-action="checkout-new-branch-local">Branch</button>
        </div>` : ''}
        <div class="header-menu-sep"></div>
        ${worktrees.length ? `<div class="header-menu-label">Worktrees (${worktrees.length})</div>
          ${worktrees.map((w) => `<div style="display:flex;align-items:center;gap:4px;padding:2px 4px">
            <button type="button" class="header-menu-item" style="flex:1;padding:4px 6px" data-action="switch-worktree" data-path="${esc(w.path)}">
              ${icon('gitFork')}
              <span style="flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(w.name)} (${esc(w.branch)})</span>
              ${w.active ? icon('check') : ''}
            </button>
            ${!w.isMain ? `<button type="button" class="icon-button" data-action="remove-worktree" data-path="${esc(w.path)}" title="Remove worktree">${icon('x')}</button>` : ''}
          </div>`).join('')}` : ''}
        <div style="display:flex;gap:4px;padding:4px 8px">
          <input id="local-new-worktree-input" class="control-input" placeholder="Worktree name..." value="${esc(localDrafts['local-new-worktree-input'] || '')}" style="flex:1;height:24px;border:1px solid var(--border);background:var(--bg);padding:0 6px;font-size:var(--font-size-label)" />
          <button type="button" class="btn" style="min-height:24px;margin:0;padding:0 7px;font-size:var(--font-size-caption)" data-action="create-worktree-named">Worktree</button>
        </div>
        <div class="header-menu-sep"></div>
        <button type="button" class="header-menu-item" data-action="open-settings-general">${icon('settings')} <span>Environment & engine settings...</span></button>
      </div>`
    : '';

  const stoppedBannerHtml = s.sessionStoppedBanner
    ? `<div class="stopped-banner">
        ${icon('alertCircle')}
        <span style="flex:1;color:var(--text)">${(s.queueItems && s.queueItems.length) ? `Turn stopped · ${s.queueItems.length} queued prompt(s) paused.` : 'Turn stopped · Resume or edit your prompt below.'}</span>
        <button type="button" class="btn" style="min-height:24px;margin:0;padding:0 9px;background:var(--primary-action);color:var(--primary-action-text)" data-action="resume-last-turn">Resume</button>
        <button type="button" class="icon-button" data-action="dismiss-stopped-banner" title="Dismiss">${icon('x')}</button>
      </div>`
    : '';

  const trimmedComposer = (s.composer || '').trim();
  const isShellCmd = trimmedComposer.startsWith('!');
  const contextPopHtml = localPop.contextMenu
    ? `<div class="header-menu context-popover" data-pop-key="contextMenu">
        <div class="header-menu-label">Context Window (${s.contextPercent || 0}%)</div>
        <div style="padding:4px 8px 8px">
          <div class="quota-progress" style="margin-bottom:6px"><span style="width:${Math.min(100, Math.max(0, s.contextPercent || 0))}%"></span></div>
          <div style="font-size:var(--font-size-label);color:var(--muted)">${esc(s.contextSummary || '')}</div>
          ${s.tokensLabel ? `<div style="font-size:var(--font-size-caption);color:var(--faint);margin-top:4px">${esc(s.tokensLabel)}</div>` : ''}
        </div>
        <div class="header-menu-sep"></div>
        <button type="button" class="header-menu-item" data-action="compact-context">${icon('sparkles')} <span>Compact context now</span></button>
        <button type="button" class="header-menu-item" data-action="switch-right-tab" data-id="4">${icon('barChart')} <span>Open Usage & Quota tab</span></button>
      </div>`
    : '';

  const slot = document.getElementById('composer-slot');
  if (!slot) return;
  if (!document.getElementById('composer-box-el')) {
    slot.innerHTML = `<div id="composer-todos-slot"></div>
    <div id="composer-perm-slot"></div>
    <div id="composer-stopped-slot"></div>
    <div class="composer">
      <div id="composer-pops-slot"></div>
      <div id="composer-queue-slot"></div>
      <div id="composer-box-el" class="composer-box">
        <div id="composer-chips-slot"></div>
        <div id="composer-shell-pill-slot"></div>
        <textarea id="composer-input" rows="2" placeholder="Ask Wiggle anything... (@ file, / command, ! shell, Shift+Enter newline)"></textarea>
        <div class="composer-row">
          <div class="composer-context">
            <div id="composer-agent-slot" class="composer-context-agent"></div>
            <div id="composer-workspace-slot" class="composer-context-workspace">
              <div id="composer-local-slot" class="composer-menu" style="position:relative"></div>
              <div id="composer-ring-slot" style="position:relative">
                <button id="composer-ring-btn" type="button" class="context-ring-btn" style="border:0;background:transparent;cursor:pointer;padding:0" data-action="toggle-context-menu">${renderContextRingSvg(0)}</button>
                <div id="composer-ring-pop-slot"></div>
              </div>
              <div id="composer-mic-slot"></div>
              <div id="composer-submit-slot"></div>
            </div>
          </div>
        </div>
      </div>
    </div>`;
  }

  patchRegion('composer-todos-slot', todosHtml);
  const permSlot = document.getElementById('composer-perm-slot');
  const hadPerm = Boolean(permSlot && permSlot.innerHTML);
  if (patchRegion('composer-perm-slot', permHtml) && permHtml && !hadPerm) {
    triggerAnim(permSlot.firstElementChild, 'anim-pop-enter', 440);
  }
  const stopSlot = document.getElementById('composer-stopped-slot');
  const hadStop = Boolean(stopSlot && stopSlot.innerHTML);
  if (patchRegion('composer-stopped-slot', stoppedBannerHtml) && stoppedBannerHtml && !hadStop) {
    triggerAnim(stopSlot.firstElementChild, 'anim-pop-enter', 440);
  }
  patchRegion('composer-suggested-slot', suggested);
  patchRegion('composer-pops-slot', `${slashPop}${mentionPop}`);
  patchRegion('composer-queue-slot', (s.queueItems && s.queueItems.length) ? `<div class="queue-dock">
    ${s.queueItems.map((q, idx) => `<div class="composer-redirect">
      ${icon('clock')}
      <span class="composer-redirect-text">#${idx + 1}: ${esc(q.text)}</span>
      <button type="button" class="btn" style="min-height:22px;margin:0;padding:0 8px" data-action="promote-queue" data-idx="${q.index}">Run next</button>
      <button type="button" class="btn" style="min-height:22px;margin:0;padding:0 8px" data-action="remove-queue" data-idx="${q.index}">Remove</button>
    </div>`).join('')}
  </div>` : '');

  const boxEl = document.getElementById('composer-box-el');
  if (boxEl) {
    boxEl.classList.toggle('shell-mode', isShellCmd);
  }
  patchRegion('composer-chips-slot', chipsHtml);
  patchRegion('composer-shell-pill-slot', isShellCmd ? `<div style="padding:6px 12px 0"><span class="shell-mode-pill">${icon('terminal')} ConPTY shell command (!)</span></div>` : '');

  const inp = document.getElementById('composer-input');
  const nextComposer = s.composer || '';
  if (inp) {
    const clearedByRust = nextComposer === '' && lastSyncedComposer !== '';
    if ((inp !== document.activeElement || clearedByRust) && inp.value !== nextComposer) {
      inp.value = nextComposer;
    }
  }
  lastSyncedComposer = nextComposer;

  patchRegion('composer-agent-slot', `<button type="button" class="icon-button" data-action="pick-attachment" title="Attach file or image">${icon('paperclip')}</button>
    <div class="mode-pills">
      ${modes.map((m) => `<button type="button" class="mode-pill${(s.modeId || 'build') === m.value ? ' active' : ''}" data-action="select-mode" data-val="${esc(m.value)}">${esc(m.label)}</button>`).join('')}
    </div>
    <div class="context-group" style="position:relative">
      <button type="button" class="agent-trigger" data-action="toggle-model-picker">
        <span class="agent-name">${esc(s.modelLabel)}</span>
        ${icon('chevronDown')}
      </button>
      ${modelPop}
    </div>
    ${efforts.length ? `<div class="context-group" style="position:relative">
      <button type="button" class="effort-trigger" data-action="toggle-effort-menu">
        <span class="effort-trigger-value">${esc(s.effortLabel)}</span>
        ${icon('chevronDown')}
      </button>
      ${localPop.effortMenu ? `<div class="effort-menu" data-pop-key="effortMenu">
        ${efforts.map((ef) => `<button type="button" class="effort-option${ef.selected ? ' active' : ''}" data-action="select-effort" data-val="${esc(ef.value)}">
          <div class="effort-option-body"><span class="effort-option-name">${esc(ef.label)}</span></div>
          ${ef.selected ? icon('check') : ''}
        </button>`).join('')}
      </div>` : ''}
    </div>` : ''}`);

  patchRegion('composer-local-slot', `<button type="button" class="picker-trigger" data-action="toggle-local-menu">
      ${icon('laptop')}
      <span>Local</span>
      ${icon('chevronDown')}
    </button>
    ${localPopHtml}`);

  const ringBtn = document.getElementById('composer-ring-btn');
  if (ringBtn) {
    const pct = Math.min(100, Math.max(0, Number(s.contextPercent) || 0));
    const titleStr = s.contextSummary || '0% context used';
    if (ringBtn.getAttribute('title') !== titleStr) ringBtn.setAttribute('title', titleStr);
    const ariaStr = `Context usage ${pct}%`;
    if (ringBtn.getAttribute('aria-label') !== ariaStr) ringBtn.setAttribute('aria-label', ariaStr);
    const circles = ringBtn.querySelectorAll('circle');
    if (circles.length >= 2) {
      const c = 2 * Math.PI * 7;
      const offset = (c * (1 - pct / 100)).toFixed(2);
      const stroke = pct >= 85 ? 'var(--danger)' : pct >= 70 ? 'var(--warning)' : 'var(--muted)';
      if (circles[1].getAttribute('stroke-dashoffset') !== offset) circles[1].setAttribute('stroke-dashoffset', offset);
      if (circles[1].getAttribute('stroke') !== stroke) circles[1].setAttribute('stroke', stroke);
    }
  }
  patchRegion('composer-ring-pop-slot', contextPopHtml);

  patchRegion('composer-mic-slot', `<button type="button" class="icon-button dictation-trigger" aria-pressed="${s.isDictating ? 'true' : 'false'}" data-action="dictate" title="Dictate voice">${icon('mic')}</button>`);

  patchRegion('composer-submit-slot', s.isBusy
    ? `<div style="display:inline-flex;align-items:center;gap:4px">
        ${trimmedComposer && s.supportsSteering ? `<button type="button" class="btn" style="min-height:28px;margin:0;padding:0 8px;font-size:var(--font-size-caption)" data-action="steer-turn" title="Steer active turn mid-stream">Steer</button>` : ''}
        ${trimmedComposer ? `<button type="button" class="btn" style="min-height:28px;margin:0;padding:0 8px;font-size:var(--font-size-caption)" data-action="send-composer" title="Queue after active turn (Enter)">Queue</button>` : ''}
        <button type="button" class="stop" data-action="cancel-turn" title="Stop turn">${icon('square')}</button>
      </div>`
    : `<button type="button" class="btn send-key${trimmedComposer ? ' ready' : ''}" data-action="send-composer" title="Send (Enter)">${icon('arrowUp')}</button>`);
}

function patchHomeHero(s) {
  const { hm, meridiem, period } = getHubClockInfo();
  patchRegion('home-hero-slot', `<div class="studio-hub-header">
      <div class="studio-hub-clock-row">
        <span id="studio-clock-hm" class="studio-hub-clock">${hm}</span>
        <span id="studio-clock-ampm" class="studio-hub-meridiem">${meridiem}</span>
        <div style="margin-left:auto;position:relative;display:inline-flex;align-items:center;gap:6px">
          <button type="button" class="studio-hub-status" data-action="toggle-home-branch" title="Workspace status &amp; git branch">
            <span class="studio-status-dot${s.isBusy ? ' busy' : ''}"></span>
            <span>${esc(s.status || 'Engine ready')}</span>
            ${s.branch ? `<span class="crumb-sep">·</span><span style="color:var(--iris);font-family:var(--font-mono);font-size:11px">${esc(s.branch)}</span>` : ''}
          </button>
          ${localPop.homeBranchMenu ? `<div class="header-menu" data-pop-key="homeBranchMenu" style="right:0;left:auto;top:calc(100% + 6px);min-width:230px;max-height:280px;overflow-y:auto">
            <div class="header-menu-label">Switch Branch</div>
            ${(s.gitBranches || []).map((b) => `<button type="button" class="header-menu-item" data-action="checkout-branch-btn" data-branch="${esc(b.value)}">
              <span>${esc(b.label)}</span>
              ${b.selected ? icon('check') : ''}
            </button>`).join('')}
            <div class="header-menu-sep"></div>
            <button type="button" class="header-menu-item" data-action="create-worktree">${icon('gitFork')} <span>New Git Worktree</span></button>
            <button type="button" class="header-menu-item" data-action="pick-project">${icon('folderOpen')} <span>Switch workspace folder</span></button>
          </div>` : ''}
        </div>
      </div>
      <p class="studio-hub-greeting">Good ${period} — ready to build in <strong>${esc(s.workspace || 'your workspace')}</strong></p>
    </div>`);
}

function updateComposerStatusSlot(s) {
  const wrap = document.getElementById('composer-status-slot');
  const left = document.getElementById('composer-status-left');
  const right = document.getElementById('composer-status-right');
  if (!wrap || !left || !right) return;
  left.style.color = s.noticeIsError ? 'var(--danger-text)' : 'var(--faint)';
  right.style.color = 'var(--faint)';
  const leftText = s.notice || s.status || '';
  const rightText = s.tokensLabel || (s.elapsedLabel || (s.approvalMode === 'auto' ? 'Auto-approve' : 'Ask policy · Enter send'));
  if (left.textContent !== leftText) left.textContent = leftText;
  if (right.textContent !== rightText) right.textContent = rightText;
}

function patchThreadRibbon(s) {
  const ribbonSlot = document.getElementById('thread-ribbon-slot');
  if (!ribbonSlot) return;
  const openTabs = s.openTabs || [];
  const nextIds = new Set(openTabs.map((t) => String(t.sessionId)));
  const prevRibbon = ribbonSlot.querySelector('.studio-thread-ribbon');
  if (prevRibbon) {
    captureFlipGroup('ribbon', prevRibbon, '.studio-tab-chip', (el) => el.getAttribute('data-id'));
    for (const chip of prevRibbon.querySelectorAll('.studio-tab-chip[data-id]')) {
      const id = chip.getAttribute('data-id');
      if (id && !nextIds.has(id)) {
        spawnExitGhost(chip, 'tab-chip');
      }
    }
  }
  if (openTabs.length <= 1) {
    if (ribbonSlot.innerHTML !== '') ribbonSlot.innerHTML = '';
    return;
  }
  patchRegion('thread-ribbon-slot', `<div class="studio-thread-ribbon">
    ${openTabs.map((t) => `<div class="studio-tab-chip${t.active ? ' active' : ''}" data-action="select-tab" data-id="${t.sessionId}">
      ${t.running ? '<span class="threads-row-dot running"></span>' : t.hasBranch ? icon('gitFork') : icon('messageSquare')}
      <span style="overflow:hidden;text-overflow:ellipsis">${esc(t.title || 'Thread')}</span>
      <span class="studio-tab-close" role="button" tabindex="-1" data-action="close-tab" data-id="${t.sessionId}" title="Close thread">${icon('x')}</span>
    </div>`).join('')}
    <button type="button" class="icon-button quiet" style="width:24px;height:24px" data-action="new-tab" title="New thread tab">${icon('plus')}</button>
  </div>`);
  const nextRibbon = ribbonSlot.querySelector('.studio-thread-ribbon');
  if (nextRibbon) {
    playFlipGroup('ribbon', nextRibbon, '.studio-tab-chip', (el) => el.getAttribute('data-id'));
  }
}

function patchChatPane(s, { animateNewMsgs = false } = {}) {
  const slot = document.getElementById('chat-pane-slot');
  if (!slot) return;
  const isHome = !s.items || s.items.length === 0;
  const freshToggle = (Date.now() - recentToggleAt) < 420 ? recentToggleKey : '';

  if (isHome) {
    if (document.getElementById('transcript-messages') || !document.getElementById('home-hero-slot')) {
      slot.innerHTML = `<div class="studio-home">
        <div class="studio-home-inner">
          <div id="home-hero-slot"></div>
          <div class="studio-composer-dock">
            <div id="composer-slot"></div>
            <div id="composer-status-slot" class="composer-status-bar">
              <span id="composer-status-left" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap"></span>
              <span id="composer-status-right" style="flex-shrink:0"></span>
            </div>
          </div>
          <div id="composer-suggested-slot"></div>
        </div>
      </div>`;
    }
    patchHomeHero(s);
    patchComposerSection(s, true);
    updateComposerStatusSlot(s);
    return;
  }

  if (!document.getElementById('transcript-messages')) {
    slot.innerHTML = `<div id="thread-ribbon-slot"></div>
      <div class="threadview" style="display:flex;flex:1;flex-direction:column;min-height:0">
        <div class="thread-transcript">
          <div id="transcript-messages" class="messages"></div>
        </div>
        <div id="scroll-bottom-slot"></div>
        <div id="followup-chips-slot"></div>
        <div class="studio-composer-dock" style="padding-bottom:10px">
          <div id="composer-slot"></div>
          <div id="composer-status-slot" class="composer-status-bar">
            <span id="composer-status-left" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap"></span>
            <span id="composer-status-right" style="flex-shrink:0"></span>
          </div>
        </div>
      </div>`;
  }

  patchThreadRibbon(s);

  const blocks = renderTranscriptBlocks(s.items, {
    diffComments: s.diffComments,
    diffCommentTarget: s.diffCommentTarget,
    diffCommentDraft: s.diffCommentDraft,
    diffSplitView: s.diffSplitView,
    recentToggleKey: freshToggle,
  });
  const msgContainer = document.getElementById('transcript-messages');
  const hadMessagesBefore = Boolean(msgContainer && msgContainer.children.length > 0);
  patchTranscriptBlocks(msgContainer, blocks, Boolean(s.isBusy), Boolean(animateNewMsgs && hadMessagesBefore));

  const scrollBottomHtml = !transcriptPinnedBottom
    ? `<div class="scroll-bottom-anchor"><button type="button" class="scroll-bottom-btn" data-action="scroll-bottom" title="Jump to latest">${icon('chevronDown')}</button></div>`
    : '';
  patchRegion('scroll-bottom-slot', scrollBottomHtml);

  const followupsHtml = !s.isBusy && (s.followups || []).length
    ? `<div class="followup-chips">${s.followups.map((f) => `<button type="button" class="followup-chip" data-action="send-prompt" data-prompt="${esc(f.prompt)}">${icon('sparkles')}<span>${esc(f.label)}</span></button>`).join('')}</div>`
    : '';
  patchRegion('followup-chips-slot', followupsHtml);

  patchComposerSection(s, false);
  updateComposerStatusSlot(s);
}

function patchExplorerHead(s) {
  if (!s.auxOpen || s.settingsOpen) return;
  const metaMap = {
    0: { label: 'Browser', icon: 'globe' },
    1: { label: 'Files', icon: 'files' },
    2: { label: 'Terminal', icon: 'terminal' },
    3: { label: 'Changes', icon: 'fileDiff' },
    4: { label: 'Usage', icon: 'barChart' },
    5: { label: 'Skills', icon: 'bookOpen' },
    6: { label: 'Tools', icon: 'layoutGrid' },
  };
  const activeMeta = metaMap[s.rightTab] || metaMap[6];
  const pills = [
    { id: 0, lbl: 'Web' },
    { id: 1, lbl: 'Files' },
    { id: 2, lbl: 'Term' },
    { id: 3, lbl: (s.changedFiles || []).length ? `Diff (${s.changedFiles.length})` : 'Diff' },
    { id: 4, lbl: 'Usage' },
    { id: 5, lbl: 'Skills' },
  ];
  patchRegion('explorer-head-slot', `<div class="explorer-head-title">
      ${icon(activeMeta.icon)}
      <span>${esc(activeMeta.label)}</span>
    </div>
    <div class="explorer-head-actions">
      ${pills.map((p) => `<button type="button" class="explorer-head-pill${s.rightTab === p.id ? ' is-active' : ''}" data-action="switch-right-tab" data-id="${p.id}">${esc(p.lbl)}</button>`).join('')}
      <button type="button" class="icon-button quiet" style="width:24px;height:24px" data-action="toggle-aux" title="Collapse workbench (Ctrl+\\)">${icon('x')}</button>
    </div>`);
}

function collectOpenPops(s) {
  return {
    threadMenu: Boolean(localPop.threadMenu),
    manageMenu: Boolean(localPop.manageMenu),
    bellMenu: Boolean(localPop.bellMenu),
    accountMenu: Boolean(localPop.accountMenu),
    slashMenu: Boolean(s.slashMenuOpen && !s.settingsOpen),
    mentionMenu: Boolean(s.mentionMenuOpen && !s.settingsOpen),
    modelPicker: Boolean(s.modelPickerOpen && !s.settingsOpen),
    effortMenu: Boolean(localPop.effortMenu && !s.settingsOpen),
    localMenu: Boolean(localPop.localMenu && !s.settingsOpen),
    contextMenu: Boolean(localPop.contextMenu && !s.settingsOpen),
    homeBranchMenu: Boolean(localPop.homeBranchMenu && !s.settingsOpen && (!s.items || !s.items.length)),
  };
}

function captureClosingPopGhosts(nextPops) {
  for (const [key, isOpen] of Object.entries(nextPops)) {
    const wasOpen = Boolean(prevPopMap.get(key));
    if (wasOpen && !isOpen) {
      const el = document.querySelector(`#root [data-pop-key="${key}"]`);
      if (el) spawnExitGhost(el, 'popover');
    }
  }
}

function animateOpenedPops(nextPops) {
  for (const [key, isOpen] of Object.entries(nextPops)) {
    const wasOpen = Boolean(prevPopMap.get(key));
    if (!wasOpen && isOpen) {
      const el = document.querySelector(`#root [data-pop-key="${key}"]`);
      if (el) {
        applyOriginToMenu(el);
        playEnterMorph(el, 'popover');
      }
    }
    prevPopMap.set(key, isOpen);
  }
}

function choreographHomeHub() {
  const home = document.querySelector('.studio-home-inner');
  if (!home) return;
  staggerReveal(
    home,
    '.studio-hub-clock-row, .studio-hub-greeting, .studio-composer-dock, .studio-intent-pill, .studio-recent-row',
    26,
    10
  );
}

function syncMorphIndicators() {
  morphPillGroup('dock-top', document.querySelector('[data-morph-group="dock-top"]'), document.querySelector('[data-morph-group="dock-top"] .studio-dock-btn.is-active'));
  morphPillGroup('topbar-mode', document.querySelector('#tb-controls-slot .mode-pills'), document.querySelector('#tb-controls-slot .mode-pill.active'));
  morphPillGroup('composer-mode', document.querySelector('#composer-agent-slot .mode-pills'), document.querySelector('#composer-agent-slot .mode-pill.active'));
  morphPillGroup('explorer-pills', document.querySelector('#explorer-head-slot .explorer-head-actions'), document.querySelector('#explorer-head-slot .explorer-head-pill.is-active'));
  morphPillGroup('thread-ribbon', document.querySelector('#thread-ribbon-slot .studio-thread-ribbon'), document.querySelector('#thread-ribbon-slot .studio-tab-chip.active'));
  morphPillGroup('settings-nav', document.getElementById('settings-nav-slot'), document.querySelector('#settings-nav-slot button[aria-current="page"]'));
}

function wireDrawerBoundsSync() {
  for (const id of ['left-sidebar-el', 'right-explorer-el']) {
    const el = document.getElementById(id);
    if (!el || el._boundsSyncWired) continue;
    el._boundsSyncWired = true;
    el.addEventListener('transitionend', (ev) => {
      if (ev.target === el && (ev.propertyName === 'width' || ev.propertyName === 'flex-basis')) {
        if (currentState) syncNativeBrowserBounds(currentState);
      }
    });
  }
}

function render(s) {
  currentState = s;
  if (typeof window.__wiggleSyncSplashBoot === 'function') {
    window.__wiggleSyncSplashBoot(s);
  }
  applyRootAttributes(s);

  const root = document.getElementById('root');
  if (!root) return;

  const isLightNow = Boolean(s.isLight);
  const themeSwitched = prevThemeLight !== null && prevThemeLight !== isLightNow;
  prevThemeLight = isLightNow;

  const nextPops = collectOpenPops(s);
  captureClosingPopGhosts(nextPops);

  const firstShellMount = !document.getElementById('topbar-slot');
  if (firstShellMount) {
    root.innerHTML = `<div class="studio-shell matte-controls" data-window-controls="" data-explorer="${s.auxOpen ? 'open' : 'collapsed'}" data-sidebar-collapsed="${s.sidebarOpen ? 'false' : 'true'}">
        <div id="topbar-slot"></div>
        <div class="studio-body">
          <div id="rail-slot"></div>
          <aside id="left-sidebar-el" class="studio-drawer" data-collapsed="true">
            <div id="left-sidebar-content" class="studio-drawer-inner"></div>
          </aside>
          <main class="studio-stage">
            <div id="workspace-frame-content" style="flex:1;min-width:0;min-height:0;display:flex;flex-direction:column"></div>
          </main>
        </div>
        <div id="modals-slot"></div>
      </div>`;
    wireDrawerBoundsSync();
  } else {
    const shell = root.querySelector('.studio-shell');
    if (shell) {
      shell.setAttribute('data-explorer', s.auxOpen ? 'open' : 'collapsed');
      shell.setAttribute('data-sidebar-collapsed', s.sidebarOpen ? 'false' : 'true');
      if (themeSwitched) playThemeMorph(shell);
    }
  }

  const msgEl = document.getElementById('transcript-messages');
  const prevScrollTop = msgEl ? msgEl.scrollTop : 0;

  patchTopBar(s);
  patchRegion('rail-slot', renderRail(s));

  const leftSb = document.getElementById('left-sidebar-el');
  const showLeft = Boolean(s.sidebarOpen && !s.settingsOpen);
  if (leftSb) {
    leftSb.setAttribute('data-collapsed', showLeft ? 'false' : 'true');
    if (showLeft) {
      patchSidebar(s);
    }
  }

  const frameContent = document.getElementById('workspace-frame-content');
  const isHome = !s.items || s.items.length === 0;
  const activeSessId = s.activeId ?? -1;
  const sec = s.settingsSection ?? 0;

  if (frameContent) {
    if (s.settingsOpen) {
      const firstMount = !document.getElementById('settings-content-slot');
      if (firstMount) {
        if (lastSettingsOpen === false) {
          spawnExitGhost(frameContent.querySelector('.studio-panes'), 'screen-fade');
        }
        frameContent.innerHTML = renderSettingsOverlay(s, settingsSearchQuery);
        const settingsEl = frameContent.querySelector('.settings-embedded');
        if (lastSettingsOpen === false && settingsEl) {
          playEnterMorph(settingsEl, 'screen');
          staggerReveal(settingsEl, '.settings-card', 22, 6);
        }
      } else {
        patchRegion('settings-nav-slot', renderSettingsNav(s, settingsSearchQuery));
        const contentSlot = document.getElementById('settings-content-slot');
        const secChanged = lastSettingsSec !== -1 && lastSettingsSec !== sec;
        const secDir = sec >= lastSettingsSec ? 'panel-fwd' : 'panel-back';
        if (secChanged && contentSlot) {
          spawnExitGhost(contentSlot, secDir);
        }
        patchRegion('settings-content-slot', renderSettingsContentInner(s));
        if (secChanged && contentSlot) {
          playEnterMorph(contentSlot, secDir);
          staggerReveal(contentSlot, '.settings-card', 20, 6);
        }
      }
      lastSettingsSec = sec;
    } else {
      const switchedFromSettings = lastSettingsOpen === true;
      if (!document.getElementById('chat-pane-slot')) {
        if (switchedFromSettings) {
          spawnExitGhost(frameContent.querySelector('.settings-embedded'), 'screen-fade');
        }
        frameContent.innerHTML = `<div class="studio-panes">
          <section id="chat-pane-slot" class="chat-pane"></section>
          <aside id="right-explorer-el" class="explorer">
            <div class="pane-resize-handle"></div>
            <div id="explorer-head-slot" class="explorer-head"></div>
            <div id="explorer-body" class="explorer-content"></div>
          </aside>
        </div>`;
        wireDrawerBoundsSync();
        if (switchedFromSettings) {
          playEnterMorph(frameContent.querySelector('.studio-panes'), 'screen');
        }
      }
      const rightExp = document.getElementById('right-explorer-el');
      const expBody = document.getElementById('explorer-body');
      if (rightExp && expBody) {
        rightExp.classList.toggle('collapsed', !s.auxOpen);
        expBody.style.pointerEvents = s.auxOpen ? 'auto' : 'none';
      }
      patchExplorerHead(s);
      const chatChanged = lastSessionId !== -1 && (lastSessionId !== activeSessId || lastIsHome !== isHome);
      if (chatChanged && !switchedFromSettings) {
        const chatSlot = document.getElementById('chat-pane-slot');
        const outgoingView = chatSlot?.querySelector('.studio-home, .threadview');
        if (outgoingView) spawnExitGhost(outgoingView, 'screen-fade');
      }
      patchChatPane(s, { animateNewMsgs: !chatChanged && !switchedFromSettings });
      if ((chatChanged || switchedFromSettings || firstShellMount) && !window.__wiggleSplashActive) {
        const chatSlot = document.getElementById('chat-pane-slot');
        const incomingView = chatSlot?.querySelector('.studio-home, .threadview');
        if (chatChanged && !switchedFromSettings && incomingView) {
          playEnterMorph(incomingView, 'screen');
        }
        if (isHome && (chatChanged || switchedFromSettings || firstShellMount)) {
          choreographHomeHub();
        }
      }

      if (s.browserUrl && s.browserUrl !== localBrowser.lastRustUrl) {
        localBrowser.lastRustUrl = s.browserUrl;
        if (localBrowser.url) {
          localBrowser.url = s.browserUrl;
          localBrowser.input = s.browserUrl;
          localDrafts['local-browser-url'] = s.browserUrl;
        }
      }
      const freshToggle = (Date.now() - recentToggleAt) < 420 ? recentToggleKey : '';
      const tabChanged = s.auxOpen && lastRightTab !== -1 && lastRightTab !== s.rightTab;
      const tabDir = s.rightTab >= lastRightTab ? 'panel-fwd' : 'panel-back';
      if (tabChanged && !switchedFromSettings && expBody) {
        spawnExitGhost(expBody, tabDir);
      }
      if (s.auxOpen && s.rightTab === 0 && document.getElementById('local-browser-shell')) {
        syncLocalBrowserDom(s);
      } else {
        patchRegion('explorer-body', renderExplorerBody(s, freshToggle, localBrowser));
        syncNativeBrowserBounds(s);
      }
      if (tabChanged && !switchedFromSettings && expBody) {
        playEnterMorph(expBody, tabDir);
        if (s.rightTab === 6) {
          staggerReveal(expBody, '.new-tab-item', 22, 6);
        }
      }
      lastRightTab = s.rightTab;
      lastSessionId = activeSessId;
      lastIsHome = isHome;
    }
    lastSettingsOpen = Boolean(s.settingsOpen);
  }

  const currModalKey = s.projectPickerOpen ? 'project' : s.helpModalOpen ? 'help' : localPop.cmdk ? 'cmdk' : '';
  const modalsSlot = document.getElementById('modals-slot');
  if (prevModalKey && prevModalKey !== currModalKey && modalsSlot) {
    const ghosted = spawnExitGhost(modalsSlot.querySelector('.modal-backdrop'), 'modal-backdrop');
    if (ghosted && !currModalKey && s.auxOpen && s.rightTab === 0 && localBrowser.url) {
      suppressNativeUntil = Date.now() + 185;
      setTimeout(() => {
        if (currentState) syncNativeBrowserBounds(currentState);
      }, 190);
    }
  }
  const rustModalHtml = renderModals(s);
  if (rustModalHtml) {
    patchRegion('modals-slot', rustModalHtml);
  } else if (localPop.cmdk) {
    if (document.getElementById('wiggle-cmdk') && document.getElementById('cmdk-list')) {
      patchRegion('cmdk-list', renderCmdkListHtml(s));
    } else {
      patchRegion('modals-slot', renderCmdkModal(s));
      setTimeout(() => document.getElementById('cmdk-search-input')?.focus(), 0);
    }
  } else {
    patchRegion('modals-slot', '');
  }
  if (currModalKey && currModalKey !== prevModalKey && modalsSlot) {
    playBackdropEnter(modalsSlot.querySelector('.modal-backdrop'));
  }
  prevModalKey = currModalKey;

  animateOpenedPops(nextPops);
  syncMorphIndicators();
  syncNativeBrowserBounds(s);

  for (const [id, val] of Object.entries(localDrafts)) {
    const inp = document.getElementById(id);
    if (inp && inp !== document.activeElement && inp.value !== val) {
      inp.value = val;
    }
  }
  if (s.renamingId >= 0 && s.renamingId !== lastRenameId) {
    lastRenameId = s.renamingId;
    const ren = document.getElementById('sidebar-rename-input');
    if (ren) {
      ren.focus();
      ren.select();
    }
  } else if (s.renamingId < 0) {
    lastRenameId = -1;
  }

  const ptyScroll = document.getElementById('pty-scroll-box');
  if (ptyScroll && s.ptyRunning) {
    const ptyPinned = (ptyScroll.scrollTop + ptyScroll.clientHeight) >= (ptyScroll.scrollHeight - 40);
    if (ptyPinned) {
      ptyScroll.scrollTop = ptyScroll.scrollHeight;
    }
  }

  const newMsgEl = document.getElementById('transcript-messages');
  const itemCount = Array.isArray(s.items) ? s.items.length : 0;
  const sessId = s.activeId ?? -1;
  const switchedChat = sessId !== lastTranscriptSessionId;
  const newMessageArrived = !switchedChat && itemCount > lastTranscriptItemCount;
  lastTranscriptSessionId = sessId;
  lastTranscriptItemCount = itemCount;

  if (newMsgEl) {
    if (switchedChat) {
      scrollTranscriptToBottom(false);
    } else if (newMessageArrived && transcriptPinnedBottom) {
      scrollTranscriptToBottom(true);
    } else if (transcriptPinnedBottom && Date.now() >= programmaticScrollUntil) {
      scrollTranscriptToBottom(false);
    } else if (!transcriptPinnedBottom) {
      newMsgEl.scrollTop = prevScrollTop;
    }
  } else {
    transcriptPinnedBottom = true;
  }
}

window.__wiggleRender = function (snapshot) {
  render(snapshot);
};

// --- Global Event Delegation (Single-Click Responsive & Input Safe) ---

document.addEventListener('mousedown', (e) => {
  const resizeHandle = e.target.closest('.pane-resize-handle');
  if (resizeHandle) {
    e.preventDefault();
    const currentW = parseInt(getComputedStyle(document.documentElement).getPropertyValue('--explorer-width'), 10) || 440;
    explorerResize = { startX: e.clientX, startW: currentW };
    const shell = document.querySelector('.studio-shell');
    if (shell) shell.setAttribute('data-resizing', 'true');
    return;
  }
  const drag = e.target.closest('[data-drag-strip]');
  if (drag && !e.target.closest('button, input, select, textarea, a, .picker-trigger, .segmented-control')) {
    if (e.detail === 2) {
      callRust('toggle_maximize');
    } else if (e.button === 0) {
      callRust('start_drag');
    }
  }
});

document.addEventListener('mousemove', (e) => {
  if (!explorerResize) return;
  const delta = explorerResize.startX - e.clientX;
  const maxW = Math.max(680, Math.floor(window.innerWidth * 0.65));
  const next = Math.min(maxW, Math.max(280, explorerResize.startW + delta));
  document.documentElement.style.setProperty('--explorer-width', `${next}px`);
  if (currentState) syncNativeBrowserBounds(currentState);
});

document.addEventListener('mouseup', () => {
  if (explorerResize) {
    explorerResize = null;
    const shell = document.querySelector('.studio-shell');
    if (shell) shell.removeAttribute('data-resizing');
    if (currentState) requestAnimationFrame(() => syncNativeBrowserBounds(currentState));
  }
});

window.addEventListener('resize', () => {
  if (currentState) syncNativeBrowserBounds(currentState);
});

document.addEventListener('pointerdown', (e) => {
  const trigger = e.target.closest('button, [data-action]');
  if (trigger) recordTriggerOrigin(trigger);
}, true);

document.addEventListener('click', (e) => {
  const ext = e.target.closest('[data-ext-url]');
  if (ext) {
    e.preventDefault();
    callRust('open_external', [ext.getAttribute('data-ext-url') || '']);
    return;
  }

  const insidePopover = Boolean(e.target.closest('.header-menu, .agent-menu, .effort-menu, .context-popover, .workspace-panel'));
  const btn = e.target.closest('[data-action]');
  if (!btn) {
    if (!insidePopover) {
      const anyOpen = Object.values(localPop).some(Boolean);
      if (anyOpen) {
        closeMenus();
        if (currentState) render(currentState);
      }
      if (currentState?.modelPickerOpen) {
        setProp('modelPickerOpen', false);
      }
    }
    return;
  }

  const action = btn.getAttribute('data-action');
  if (action !== 'toggle-model-picker' && !btn.closest('.agent-menu') && currentState?.modelPickerOpen) {
    setProp('modelPickerOpen', false);
  }

  switch (action) {
    case 'win-min': callRust('minimize'); break;
    case 'win-max': callRust('toggle_maximize'); break;
    case 'win-close': callRust('close_app'); break;
    case 'toggle-sidebar':
      if (currentState.settingsOpen) {
        setProp('settingsOpen', false);
        setProp('sidebarOpen', true);
      } else {
        setProp('sidebarOpen', !currentState.sidebarOpen);
      }
      break;
    case 'nav-back': callRust('nav_back'); break;
    case 'nav-forward': callRust('nav_forward'); break;
    case 'set-code-chat': callRust('toggle_code_chat_mode', [Number(btn.getAttribute('data-val'))]); break;
    case 'toggle-aux': callRust('toggle_aux_panel'); break;
    case 'switch-right-tab': {
      const nextId = Number(btn.getAttribute('data-id'));
      const isDockToggle = btn.hasAttribute('data-dock-toggle');
      closeMenus();
      setProp('settingsOpen', false);
      if (isDockToggle && currentState?.auxOpen && currentState.rightTab === nextId) {
        callRust('toggle_aux_panel');
      } else {
        callRust('switch_right_tab', [nextId]);
      }
      break;
    }
    case 'toggle-theme':
      closeMenus();
      callRust('select_palette', [currentState?.isLight ? 'wiggle' : 'wiggle-light']);
      break;
    case 'close-right-tab':
      closeMenus();
      callRust('close_right_tab', [Number(btn.getAttribute('data-id'))]);
      break;
    case 'go-home':
      closeMenus();
      setProp('settingsOpen', false);
      callRust('go_home');
      break;
    case 'open-settings':
      closeMenus();
      setProp('settingsOpen', true);
      break;
    case 'open-settings-general':
      closeMenus();
      setProp('settingsSection', 0);
      setProp('settingsOpen', true);
      break;
    case 'open-settings-sec':
      closeMenus();
      setProp('settingsSection', Number(btn.getAttribute('data-sec')) || 0);
      setProp('settingsOpen', true);
      break;
    case 'open-account':
      closeMenus();
      setProp('settingsSection', 2);
      setProp('settingsOpen', true);
      break;
    case 'close-settings':
      setProp('settingsOpen', false);
      break;
    case 'select-settings-section':
      setProp('settingsSection', Number(btn.getAttribute('data-sec')));
      break;
    case 'open-help':
      closeMenus();
      setProp('helpModalOpen', true);
      break;
    case 'close-modals':
      if (btn.classList.contains('modal-backdrop') && e.target.closest('.modal-panel')) break;
      localPop.cmdk = false;
      cmdkQuery = '';
      setProp('projectPickerOpen', false);
      setProp('helpModalOpen', false);
      if (currentState) render(currentState);
      break;
    case 'toggle-cmdk':
      localPop = { ...localPop, cmdk: !localPop.cmdk, threadMenu: false, manageMenu: false, localMenu: false, bellMenu: false, accountMenu: false, contextMenu: false };
      cmdkQuery = '';
      cmdkIdx = 0;
      if (currentState) render(currentState);
      break;
    case 'run-cmdk': {
      const items = buildCmdkItems(currentState, cmdkQuery);
      const item = items[Number(btn.getAttribute('data-idx'))];
      closeMenus();
      cmdkQuery = '';
      if (item && item.run) item.run();
      if (currentState) render(currentState);
      break;
    }
    case 'toggle-thread-menu':
      localPop = { ...localPop, threadMenu: !localPop.threadMenu, manageMenu: false, localMenu: false, bellMenu: false, accountMenu: false, contextMenu: false };
      render(currentState);
      break;
    case 'toggle-manage-menu':
      localPop = { ...localPop, manageMenu: !localPop.manageMenu, threadMenu: false, localMenu: false, bellMenu: false, accountMenu: false, contextMenu: false };
      render(currentState);
      break;
    case 'toggle-local-menu':
      localPop = { ...localPop, localMenu: !localPop.localMenu, threadMenu: false, manageMenu: false, effortMenu: false, contextMenu: false };
      render(currentState);
      break;
    case 'toggle-effort-menu':
      localPop = { ...localPop, effortMenu: !localPop.effortMenu, localMenu: false, contextMenu: false };
      render(currentState);
      break;
    case 'toggle-bell':
      localPop = { ...localPop, bellMenu: !localPop.bellMenu, threadMenu: false, manageMenu: false, accountMenu: false };
      if (localPop.bellMenu) callRust('mark_notifications_read');
      render(currentState);
      break;
    case 'toggle-account-menu':
      localPop = { ...localPop, accountMenu: !localPop.accountMenu, bellMenu: false, threadMenu: false, manageMenu: false };
      render(currentState);
      break;
    case 'toggle-home-branch':
      localPop = { ...localPop, homeBranchMenu: !localPop.homeBranchMenu };
      render(currentState);
      break;
    case 'toggle-context-menu':
      localPop = { ...localPop, contextMenu: !localPop.contextMenu, localMenu: false, effortMenu: false };
      render(currentState);
      break;
    case 'toggle-model-picker':
      closeMenus();
      setProp('modelPickerOpen', !currentState.modelPickerOpen);
      break;
    case 'select-tab': closeMenus(); callRust('select_tab', [Number(btn.getAttribute('data-id'))]); break;
    case 'close-tab': closeMenus(); callRust('close_tab', [Number(btn.getAttribute('data-id'))]); break;
    case 'new-tab': closeMenus(); callRust('new_tab'); break;
    case 'new-session': setProp('settingsOpen', false); callRust('new_session'); break;
    case 'new-chat-project': setProp('settingsOpen', false); callRust('new_chat_in_project', [btn.getAttribute('data-path') || '']); break;
    case 'toggle-project-expand': callRust('toggle_project_expand', [btn.getAttribute('data-path') || '']); break;
    case 'select-project': setProp('projectPickerOpen', false); callRust('select_project', [btn.getAttribute('data-path') || '']); break;
    case 'pick-project': setProp('projectPickerOpen', false); callRust('pick_project'); break;
    case 'select-session': setProp('settingsOpen', false); callRust('select_session', [Number(btn.getAttribute('data-id'))]); break;
    case 'begin-rename': callRust('begin_rename', [Number(btn.getAttribute('data-id'))]); break;
    case 'archive-session': case 'restore-session': callRust('toggle_archive_session', [Number(btn.getAttribute('data-id'))]); break;
    case 'delete-session': callRust('delete_session', [Number(btn.getAttribute('data-id'))]); break;
    case 'focus-search':
    case 'toggle-sidebar-search':
      sidebarSearchOpen = !sidebarSearchOpen || action === 'focus-search';
      if (currentState) render(currentState);
      if (sidebarSearchOpen) {
        setTimeout(() => document.getElementById('sidebar-query-input')?.focus(), 0);
      } else if (currentState?.query) {
        callRust('query_changed', ['']);
      }
      break;
    case 'fork-session': closeMenus(); callRust('fork_session'); break;
    case 'compact-context': closeMenus(); callRust('compact_context'); break;
    case 'run-review': closeMenus(); callRust('run_review'); break;
    case 'restart-engine': closeMenus(); callRust('restart_engine'); break;
    case 'open-external-terminal': closeMenus(); callRust('open_external_terminal'); break;
    case 'create-worktree': closeMenus(); callRust('create_worktree', ['']); break;
    case 'create-worktree-named': {
      const val = document.getElementById('local-new-worktree-input')?.value || '';
      localDrafts['local-new-worktree-input'] = '';
      closeMenus();
      callRust('create_worktree', [val]);
      break;
    }
    case 'switch-worktree': closeMenus(); callRust('switch_worktree', [btn.getAttribute('data-path') || '']); break;
    case 'remove-worktree': callRust('remove_worktree', [btn.getAttribute('data-path') || '']); break;
    case 'checkout-branch-btn': closeMenus(); callRust('checkout_branch', [btn.getAttribute('data-branch') || '']); break;
    case 'checkout-new-branch-local': {
      const b = document.getElementById('local-new-branch-input')?.value || '';
      localDrafts['local-new-branch-input'] = '';
      closeMenus();
      callRust('checkout_new_branch', [b]);
      break;
    }
    case 'send-prompt': callRust('send_prompt', [btn.getAttribute('data-prompt') || '']); break;
    case 'send-composer': {
      const box = document.getElementById('composer-input');
      const val = box ? box.value : (currentState?.composer || '');
      composerHistoryMode = false;
      callRust('send_composer', [val]);
      break;
    }
    case 'steer-turn': {
      const box = document.getElementById('composer-input');
      const val = box ? box.value : (currentState?.composer || '');
      composerHistoryMode = false;
      callRust('steer_turn', [val]);
      break;
    }
    case 'cancel-turn': callRust('cancel_turn'); break;
    case 'resume-last-turn': callRust('resume_last_turn'); break;
    case 'dismiss-stopped-banner': callRust('dismiss_stopped_banner'); break;
    case 'dictate': callRust('dictate'); break;
    case 'pick-attachment': callRust('pick_attachment'); break;
    case 'remove-attachment': callRust('remove_attachment', [btn.getAttribute('data-val') || '']); break;
    case 'pick-slash': callRust('pick_slash_command', [btn.getAttribute('data-val') || '']); break;
    case 'pick-mention': callRust('pick_mention_file', [btn.getAttribute('data-val') || '']); break;
    case 'select-mode': callRust('select_mode', [btn.getAttribute('data-val') || 'build']); break;
    case 'select-model': setProp('modelPickerOpen', false); callRust('select_model', [btn.getAttribute('data-val') || '']); break;
    case 'toggle-free-only': callRust('toggle_free_only'); break;
    case 'select-effort': closeMenus(); callRust('select_effort', [btn.getAttribute('data-val') || '']); break;
    case 'set-approval': closeMenus(); callRust('set_approval_mode', [btn.getAttribute('data-mode') || 'suggest']); break;
    case 'toggle-block': {
      const id = btn.getAttribute('data-id') || '';
      recentToggleKey = `block:${id}`;
      recentToggleAt = Date.now();
      callRust('toggle_block', [id]);
      break;
    }
    case 'toggle-turn-group': {
      const tid = Number(btn.getAttribute('data-turn'));
      recentToggleKey = `turn:${tid}`;
      recentToggleAt = Date.now();
      callRust('toggle_turn_group', [tid]);
      break;
    }
    case 'copy-text': {
      callRust('copy_text', [btn.getAttribute('data-text') || '']);
      btn.classList.add('is-copied');
      const prevLabel = btn.classList.contains('md-copy') ? btn.textContent : null;
      if (prevLabel !== null) btn.textContent = 'Copied';
      clearTimeout(btn._copyTimer);
      btn._copyTimer = setTimeout(() => {
        btn.classList.remove('is-copied');
        if (prevLabel !== null && btn.isConnected) btn.textContent = prevLabel;
      }, 1200);
      break;
    }
    case 'thumbs': callRust('thumbs_feedback', [btn.getAttribute('data-id') || '', Number(btn.getAttribute('data-vote'))]); break;
    case 'fork-turn': callRust('fork_from_turn', [Number(btn.getAttribute('data-turn'))]); break;
    case 'edit-user': callRust('edit_user_message', [btn.getAttribute('data-text') || '']); break;
    case 'revert-turn': callRust('revert_turn', [Number(btn.getAttribute('data-turn'))]); break;
    case 'promote-queue': callRust('promote_queued_turn', [Number(btn.getAttribute('data-idx'))]); break;
    case 'remove-queue': callRust('remove_queued_turn', [Number(btn.getAttribute('data-idx'))]); break;
    case 'perm-once': callRust('allow_permission'); break;
    case 'perm-always': callRust('allow_always_permission'); break;
    case 'perm-reject': callRust('reject_permission'); break;
    case 'answer-perm-opt': callRust('answer_permission_option', [btn.getAttribute('data-opt') || '']); break;
    case 'answer-perm-text': {
      const inp = document.getElementById('perm-text-input');
      const ans = inp ? inp.value : (localDrafts['perm-text-input'] || '');
      localDrafts['perm-text-input'] = '';
      if (ans.trim()) callRust('answer_permission_text', [ans]);
      break;
    }
    case 'scroll-bottom': {
      scrollTranscriptToBottom(true);
      patchRegion('scroll-bottom-slot', '');
      break;
    }
    case 'open-dir-entry':
      callRust('open_dir_entry', [btn.getAttribute('data-path') || '', btn.getAttribute('data-folder') === '1']);
      break;
    case 'navigate-dir-up': callRust('navigate_dir_up'); break;
    case 'toggle-new-file': setProp('newFileOpen', !currentState.newFileOpen); break;
    case 'submit-new-file': {
      const inp = document.getElementById('new-file-input');
      callRust('create_file', [inp ? inp.value : '']);
      break;
    }
    case 'attach-preview-file': callRust('attach_preview_file'); break;
    case 'close-file-preview': callRust('close_file_preview'); break;
    case 'open-in-explorer': callRust('open_in_explorer', [btn.getAttribute('data-path') || '']); break;
    case 'open-external': callRust('open_external', [btn.getAttribute('data-path') || '']); break;
    case 'browser-go': {
      const inp = document.getElementById('local-browser-url');
      navigateLocalBrowser(inp ? inp.value : localBrowser.input);
      break;
    }
    case 'browser-google-search': {
      const inp = document.getElementById('local-browser-google-q');
      const q = (inp ? inp.value : '').trim();
      navigateLocalBrowser(q ? `https://www.google.com/search?q=${encodeURIComponent(q)}` : 'https://www.google.com');
      break;
    }
    case 'browser-open-url': {
      navigateLocalBrowser(btn.getAttribute('data-url') || '');
      break;
    }
    case 'browser-back': {
      callRust('browser_back');
      break;
    }
    case 'browser-forward': {
      callRust('browser_forward');
      break;
    }
    case 'browser-reload': {
      callRust('browser_reload');
      break;
    }
    case 'browser-home': {
      navigateLocalBrowser('');
      break;
    }
    case 'browser-devtools': {
      callRust('browser_open_devtools');
      break;
    }
    case 'browser-toggle-mobile': {
      localBrowser.mobile = !localBrowser.mobile;
      if (currentState) syncLocalBrowserDom(currentState);
      break;
    }
    case 'browser-open-external': {
      if (localBrowser.url) callRust('open_external', [localBrowser.url]);
      break;
    }
    case 'configure-ai-browser-mcp': {
      callRust('configure_ai_browser_mcp', [btn.getAttribute('data-kind') || 'playwright']);
      break;
    }
    case 'run-shell':
    case 'pty-send': {
      const inp = document.getElementById('terminal-cmd-input');
      if (inp) {
        const line = inp.value;
        if (line.trim()) {
          if (shellCmdHistory[shellCmdHistory.length - 1] !== line) shellCmdHistory.push(line);
          shellCmdIdx = shellCmdHistory.length;
        }
        callRust('pty_input', [line]);
        inp.value = '';
        localDrafts['terminal-cmd-input'] = '';
      }
      break;
    }
    case 'pty-ctrl-c': callRust('pty_ctrl_c'); break;
    case 'pty-restart': callRust('pty_restart'); break;
    case 'pty-quote': callRust('pty_quote'); break;
    case 'pty-clear':
    case 'clear-terminal': callRust('pty_clear'); callRust('clear_terminal'); break;
    case 'stop-shell': callRust('stop_shell'); break;
    case 'refresh-changes': callRust('refresh_changes'); break;
    case 'toggle-changed-file': {
      const p = btn.getAttribute('data-path') || '';
      recentToggleKey = `chg:${p}`;
      recentToggleAt = Date.now();
      callRust('toggle_changed_file', [p]);
      break;
    }
    case 'toggle-diff-split-view': callRust('toggle_diff_split_view'); break;
    case 'stage-file': callRust('stage_file', [btn.getAttribute('data-path') || '', btn.getAttribute('data-stage') === '1']); break;
    case 'discard-file': callRust('discard_file', [btn.getAttribute('data-path') || '']); break;
    case 'commit-staged': {
      const inp = document.getElementById('git-commit-input');
      const msg = inp ? inp.value : (localDrafts['git-commit-input'] || '');
      if (msg.trim()) {
        localDrafts['git-commit-input'] = '';
        if (inp) inp.value = '';
        callRust('commit_staged', [msg]);
      }
      break;
    }
    case 'start-diff-comment':
      setProp('diffCommentTarget', btn.getAttribute('data-target') || '');
      break;
    case 'cancel-diff-comment':
      setProp('diffCommentTarget', '');
      setProp('diffCommentDraft', '');
      break;
    case 'save-diff-comment': {
      const draft = document.getElementById('diff-comment-draft-input')?.value || '';
      callRust('add_diff_comment', [currentState.diffCommentTarget || '', draft]);
      break;
    }
    case 'remove-diff-comment': callRust('remove_diff_comment', [btn.getAttribute('data-target') || '']); break;
    case 'toggle-session-pause': callRust('toggle_session_pause'); break;
    case 'insert-skill': callRust('insert_skill', [btn.getAttribute('data-name') || '']); break;
    case 'insert-skill-close':
      setProp('settingsOpen', false);
      callRust('insert_skill', [btn.getAttribute('data-name') || '']);
      break;
    case 'select-palette': callRust('select_palette', [btn.getAttribute('data-val') || 'wiggle']); break;
    case 'toggle-auto-compact': callRust('set_auto_compact', [!currentState.autoCompact]); break;
    case 'set-auto-compact-threshold': callRust('set_auto_compact_threshold', [Number(btn.getAttribute('data-val')) || 80]); break;
    case 'toggle-turn-completion-badge': callRust('set_turn_completion_badge', [!currentState.turnCompletionBadge]); break;
    case 'toggle-desktop-notifications': callRust('set_desktop_notifications', [!currentState.desktopNotifications]); break;
    case 'mark-notifications-read': callRust('mark_notifications_read'); break;
    case 'clear-notifications': callRust('clear_notifications'); break;
    case 'settings-checkout-new-branch': {
      const inp = document.getElementById('settings-new-branch-input');
      const b = inp ? inp.value : (localDrafts['settings-new-branch-input'] || '');
      if (b.trim()) {
        localDrafts['settings-new-branch-input'] = '';
        if (inp) inp.value = '';
        callRust('checkout_new_branch', [b]);
      }
      break;
    }
    case 'settings-create-worktree': {
      const inp = document.getElementById('settings-new-worktree-input');
      const w = inp ? inp.value : (localDrafts['settings-new-worktree-input'] || '');
      localDrafts['settings-new-worktree-input'] = '';
      if (inp) inp.value = '';
      callRust('create_worktree', [w]);
      break;
    }
    case 'save-repo-instructions': {
      const f = document.getElementById('repo-instructions-file')?.value || 'WIGGLE.md';
      const body = document.getElementById('repo-instructions-editor')?.value || '';
      callRust('save_repo_instructions', [f, body]);
      break;
    }
    case 'open-app-folder': callRust('open_app_folder', [btn.getAttribute('data-kind') || 'config']); break;
    case 'toggle-compact-density': callRust('set_density_compact', [!currentState.isCompact]); break;
    case 'toggle-high-contrast': callRust('set_high_contrast', [!currentState.isHighContrast]); break;
    case 'launch-auth-login': callRust('launch_auth_login'); break;
    case 'refresh-providers': callRust('refresh_providers'); break;
    case 'save-api-key': {
      const p = document.getElementById('api-provider-input')?.value || '';
      const k = document.getElementById('api-key-input')?.value || '';
      callRust('save_api_key', [p, k]);
      break;
    }
    case 'add-mcp-server': {
      const n = document.getElementById('mcp-name-input')?.value || '';
      const t = document.getElementById('mcp-transport-select')?.value || 'remote';
      const u = document.getElementById('mcp-url-input')?.value || '';
      callRust('add_mcp_server_typed', [n, t, u]);
      break;
    }
    case 'toggle-mcp':
      callRust('toggle_mcp_server', [btn.getAttribute('data-name') || '', btn.getAttribute('data-enabled') === '1']);
      break;
    case 'remove-mcp': callRust('remove_mcp_server', [btn.getAttribute('data-name') || '']); break;
    case 'refresh-mcp': callRust('refresh_mcp'); break;
    case 'create-skill': {
      const n = document.getElementById('skill-name-input')?.value || '';
      const d = document.getElementById('skill-desc-input')?.value || '';
      const b = document.getElementById('skill-body-input')?.value || '';
      callRust('create_skill', [n, d, b]);
      break;
    }
    default: break;
  }
});

document.addEventListener('change', (e) => {
  const el = e.target;
  if (el.getAttribute('data-action') === 'checkout-branch') {
    closeMenus();
    callRust('checkout_branch', [el.value]);
  } else if (el.id === 'mcp-transport-select') {
    callRust('set_new_mcp_transport', [el.value]);
  } else if (el.id === 'repo-instructions-file') {
    setProp('repoInstructionsFile', el.value, true);
  }
});

document.addEventListener('input', (e) => {
  const el = e.target;
  switch (el.id) {
    case 'composer-input':
      composerHistoryMode = false;
      callRust('composer_edited', [el.value]);
      break;
    case 'sidebar-query-input':
      callRust('query_changed', [el.value]);
      break;
    case 'model-query-input':
      callRust('model_query_changed', [el.value]);
      break;
    case 'file-filter-input':
      callRust('file_filter_changed', [el.value]);
      break;
    case 'changes-filter-input':
      callRust('changes_filter_changed', [el.value]);
      break;
    case 'settings-search-input':
      settingsSearchQuery = el.value;
      callRust('search_settings', [el.value]);
      if (currentState) render(currentState);
      break;
    case 'cmdk-search-input':
      cmdkQuery = el.value;
      cmdkIdx = 0;
      if (currentState) render(currentState);
      break;
    case 'repo-instructions-editor':
      setProp('repoInstructionsPreview', el.value, true);
      break;
    case 'git-commit-input':
    case 'local-new-worktree-input':
    case 'local-new-branch-input':
    case 'settings-new-branch-input':
    case 'settings-new-worktree-input':
    case 'perm-text-input':
      localDrafts[el.id] = el.value;
      break;
    case 'new-file-input':
      setProp('newFileName', el.value, true);
      break;
    case 'diff-comment-draft-input':
      setProp('diffCommentDraft', el.value, true);
      break;
    case 'api-provider-input':
      setProp('apiProviderId', el.value, true);
      break;
    case 'api-key-input':
      setProp('apiKeyValue', el.value, true);
      break;
    case 'mcp-name-input':
      setProp('newMcpName', el.value, true);
      break;
    case 'mcp-url-input':
      setProp('newMcpUrl', el.value, true);
      break;
    case 'skill-name-input':
      setProp('newSkillName', el.value, true);
      break;
    case 'skill-desc-input':
      setProp('newSkillDesc', el.value, true);
      break;
    case 'skill-body-input':
      setProp('newSkillBody', el.value, true);
      break;
    case 'terminal-cmd-input':
      localDrafts[el.id] = el.value;
      setProp('shellInput', el.value, true);
      break;
    case 'local-browser-url':
      localBrowser.input = el.value;
      localDrafts[el.id] = el.value;
      break;
    default:
      break;
  }
});

document.addEventListener('focusout', (e) => {
  if (isPatchingDom) return;
  const el = e.target;
  if (el.id === 'sidebar-rename-input') {
    if (skipBlurCommit) {
      skipBlurCommit = false;
      return;
    }
    const id = Number(el.getAttribute('data-id'));
    if (currentState?.renamingId === id) {
      callRust('commit_rename', [id, el.value]);
    }
  }
});

document.addEventListener('paste', (e) => {
  const el = e.target;
  if (!el || el.id !== 'composer-input') return;
  const items = Array.from(e.clipboardData?.items || []);
  for (const it of items) {
    if (it.type && it.type.startsWith('image/')) {
      const file = it.getAsFile();
      if (!file) continue;
      e.preventDefault();
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result === 'string') {
          callRust('attach_pasted_image', [file.name || 'clipboard.png', reader.result]);
        }
      };
      reader.readAsDataURL(file);
      return;
    }
  }
});

document.addEventListener('dragstart', (e) => {
  const row = e.target.closest('.file-row');
  if (!row) return;
  const path = row.getAttribute('data-path') || '';
  if (path && e.dataTransfer) {
    e.dataTransfer.setData('text/plain', path);
  }
});

document.addEventListener('dragover', (e) => {
  if (e.target.closest('.composer, .chat-pane')) {
    e.preventDefault();
  }
});

document.addEventListener('drop', (e) => {
  if (!e.target.closest('.composer, .chat-pane')) return;
  const files = Array.from(e.dataTransfer?.files || []);
  if (files.length) {
    e.preventDefault();
    for (const file of files) {
      if (file.type && file.type.startsWith('image/')) {
        const reader = new FileReader();
        reader.onload = () => {
          if (typeof reader.result === 'string') {
            callRust('attach_pasted_image', [file.name || 'dropped.png', reader.result]);
          }
        };
        reader.readAsDataURL(file);
      }
    }
    return;
  }
  const rel = e.dataTransfer?.getData('text/plain') || '';
  if (rel && !rel.includes('\n')) {
    e.preventDefault();
    callRust('pick_mention_file', [rel]);
  }
});

document.addEventListener('keydown', (e) => {
  const el = e.target;
  if (el.classList?.contains('sidebar-thread') && (e.key === 'Enter' || e.key === ' ')) {
    e.preventDefault();
    callRust('select_session', [Number(el.getAttribute('data-id'))]);
    return;
  }
  if (el.id === 'composer-input') {
    const slashItems = currentState?.slashMenuOpen ? (currentState.slashCommands || []) : [];
    const mentionItems = currentState?.mentionMenuOpen ? (currentState.mentionFiles || []) : [];
    if (slashItems.length) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        slashSelIdx = (slashSelIdx + 1) % slashItems.length;
        render(currentState);
        return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        slashSelIdx = (slashSelIdx - 1 + slashItems.length) % slashItems.length;
        render(currentState);
        return;
      }
      if ((e.key === 'Tab' || e.key === 'Enter') && !e.shiftKey) {
        e.preventDefault();
        const picked = slashItems[slashSelIdx] || slashItems[0];
        if (picked) callRust('pick_slash_command', [picked.value]);
        return;
      }
      if (e.key === 'Escape') {
        e.preventDefault();
        setProp('slashMenuOpen', false);
        return;
      }
    }
    if (mentionItems.length) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        mentionSelIdx = (mentionSelIdx + 1) % mentionItems.length;
        render(currentState);
        return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        mentionSelIdx = (mentionSelIdx - 1 + mentionItems.length) % mentionItems.length;
        render(currentState);
        return;
      }
      if ((e.key === 'Tab' || e.key === 'Enter') && !e.shiftKey) {
        e.preventDefault();
        const picked = mentionItems[mentionSelIdx] || mentionItems[0];
        if (picked) callRust('pick_mention_file', [picked.value]);
        return;
      }
      if (e.key === 'Escape') {
        e.preventDefault();
        setProp('mentionMenuOpen', false);
        return;
      }
    }
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      composerHistoryMode = false;
      callRust('send_composer', [el.value]);
      return;
    }
    const atTop = el.selectionStart === 0 && el.selectionEnd === 0;
    const atEnd = el.selectionStart === el.value.length && el.selectionEnd === el.value.length;
    if (e.key === 'ArrowUp' && (composerHistoryMode || atTop || !el.value)) {
      e.preventDefault();
      composerHistoryMode = true;
      callRust('prompt_history', [-1]);
      return;
    }
    if (e.key === 'ArrowDown' && (composerHistoryMode || atEnd || !el.value)) {
      e.preventDefault();
      composerHistoryMode = true;
      callRust('prompt_history', [1]);
      return;
    }
  } else if (el.id === 'terminal-cmd-input') {
    if (e.key === 'Enter') {
      e.preventDefault();
      const line = el.value;
      if (line.trim()) {
        if (shellCmdHistory[shellCmdHistory.length - 1] !== line) shellCmdHistory.push(line);
        shellCmdIdx = shellCmdHistory.length;
      }
      callRust('pty_input', [line]);
      el.value = '';
      localDrafts['terminal-cmd-input'] = '';
      return;
    }
    if (e.key === 'ArrowUp' && shellCmdHistory.length) {
      e.preventDefault();
      if (shellCmdIdx > 0) shellCmdIdx -= 1;
      el.value = shellCmdHistory[shellCmdIdx] || '';
      localDrafts['terminal-cmd-input'] = el.value;
      return;
    }
    if (e.key === 'ArrowDown' && shellCmdHistory.length) {
      e.preventDefault();
      if (shellCmdIdx < shellCmdHistory.length) shellCmdIdx += 1;
      el.value = shellCmdHistory[shellCmdIdx] || '';
      localDrafts['terminal-cmd-input'] = el.value;
      return;
    }
  } else if (el.id === 'new-file-input') {
    if (e.key === 'Enter') {
      e.preventDefault();
      callRust('create_file', [el.value]);
      return;
    }
    if (e.key === 'Escape') {
      e.preventDefault();
      setProp('newFileOpen', false);
      return;
    }
  } else if (el.id === 'cmdk-search-input') {
    const items = buildCmdkItems(currentState, cmdkQuery);
    if (e.key === 'ArrowDown' && items.length) {
      e.preventDefault();
      cmdkIdx = (cmdkIdx + 1) % items.length;
      if (currentState) render(currentState);
      return;
    }
    if (e.key === 'ArrowUp' && items.length) {
      e.preventDefault();
      cmdkIdx = (cmdkIdx - 1 + items.length) % items.length;
      if (currentState) render(currentState);
      return;
    }
    if (e.key === 'Enter' && items.length) {
      e.preventDefault();
      const item = items[cmdkIdx];
      closeMenus();
      cmdkQuery = '';
      if (item && item.run) item.run();
      if (currentState) render(currentState);
      return;
    }
  } else if (el.id === 'local-browser-url' && e.key === 'Enter') {
    e.preventDefault();
    navigateLocalBrowser(el.value);
    return;
  } else if (el.id === 'local-browser-google-q' && e.key === 'Enter') {
    e.preventDefault();
    const q = el.value.trim();
    navigateLocalBrowser(q ? `https://www.google.com/search?q=${encodeURIComponent(q)}` : 'https://www.google.com');
    return;
  } else if (el.id === 'git-commit-input' && e.key === 'Enter') {
    e.preventDefault();
    const msg = el.value;
    if (msg.trim()) {
      localDrafts['git-commit-input'] = '';
      el.value = '';
      callRust('commit_staged', [msg]);
    }
    return;
  } else if (el.id === 'perm-text-input' && e.key === 'Enter') {
    e.preventDefault();
    const ans = el.value;
    if (ans.trim()) {
      localDrafts['perm-text-input'] = '';
      el.value = '';
      callRust('answer_permission_text', [ans]);
    }
    return;
  } else if (el.id === 'sidebar-rename-input') {
    if (e.key === 'Enter') {
      e.preventDefault();
      skipBlurCommit = true;
      callRust('commit_rename', [Number(el.getAttribute('data-id')), el.value]);
      return;
    }
    if (e.key === 'Escape') {
      skipBlurCommit = true;
      callRust('begin_rename', [-1]);
      return;
    }
  }

  if (e.ctrlKey || e.metaKey) {
    const k = e.key.toLowerCase();
    if (k === 't') { e.preventDefault(); callRust('new_tab'); }
    else if (k === 'w') { e.preventDefault(); callRust('close_active_tab'); }
    else if (k === 'n') { e.preventDefault(); callRust('new_session'); }
    else if (k === 'o') { e.preventDefault(); setProp('projectPickerOpen', true); }
    else if (k === 'b') { e.preventDefault(); if (currentState) setProp('sidebarOpen', !currentState.sidebarOpen); }
    else if (k === 'k') {
      e.preventDefault();
      localPop = { ...localPop, cmdk: !localPop.cmdk, threadMenu: false, manageMenu: false, localMenu: false, bellMenu: false, accountMenu: false, contextMenu: false };
      cmdkQuery = '';
      cmdkIdx = 0;
      if (currentState) render(currentState);
    }
    else if (k === '\\' || k === 'j') { e.preventDefault(); callRust('toggle_aux_panel'); }
    else if (k === '/') { e.preventDefault(); document.getElementById('composer-input')?.focus(); }
  } else if (e.key === 'Escape') {
    const hadPop = Object.values(localPop).some(Boolean);
    closeMenus();
    if (sidebarSearchOpen) {
      sidebarSearchOpen = false;
      callRust('query_changed', ['']);
    }
    if ((hadPop || sidebarSearchOpen) && currentState) {
      render(currentState);
    }
    setProp('settingsOpen', false);
    setProp('projectPickerOpen', false);
    setProp('helpModalOpen', false);
    setProp('modelPickerOpen', false);
    setProp('slashMenuOpen', false);
    setProp('mentionMenuOpen', false);
  }
});

document.addEventListener('scroll', (e) => {
  if (e.target && e.target.id === 'transcript-messages') {
    if (Date.now() < programmaticScrollUntil) return;
    const el = e.target;
    const dist = el.scrollHeight - el.scrollTop - el.clientHeight;
    const nextPinned = dist < 44;
    if (nextPinned !== transcriptPinnedBottom) {
      transcriptPinnedBottom = nextPinned;
      const scrollBottomHtml = !transcriptPinnedBottom
        ? `<div class="scroll-bottom-anchor"><button type="button" class="scroll-bottom-btn" data-action="scroll-bottom" title="Jump to latest">${icon('chevronDown')}</button></div>`
        : '';
      patchRegion('scroll-bottom-slot', scrollBottomHtml);
    }
  }
}, true);

// Keep native Chromium child WebView synced cleanly with splash visibility & reveal choreography
window.addEventListener('wiggle-splash-start', () => {
  if (currentState) syncNativeBrowserBounds(currentState);
});
window.addEventListener('wiggle-splash-open-start', () => {
  if (currentState && (!currentState.items || !currentState.items.length) && !currentState.settingsOpen) {
    const home = document.querySelector('.studio-home-inner');
    if (home) {
      staggerReveal(home, '.studio-hub-clock-row, .studio-hub-greeting, .studio-composer-dock, .studio-intent-pill, .studio-recent-row', 32, 8);
    }
  }
});
window.addEventListener('wiggle-splash-done', () => {
  if (currentState) {
    syncNativeBrowserBounds(currentState);
  }
  const comp = document.getElementById('composer-input');
  if (comp && currentState && (!currentState.items || !currentState.items.length) && !currentState.settingsOpen) {
    comp.focus();
  }
});

// Live hub clock update without triggering a full DOM pass
setInterval(() => {
  const hmEl = document.getElementById('studio-clock-hm');
  const ampmEl = document.getElementById('studio-clock-ampm');
  if (!hmEl && !ampmEl) return;
  const { hm, meridiem } = getHubClockInfo();
  if (hmEl && hmEl.textContent !== hm) hmEl.textContent = hm;
  if (ampmEl && ampmEl.textContent !== meridiem) ampmEl.textContent = meridiem;
}, 15000);

// Signal Rust WebView host that ESM UI is ready to receive initial UiSnapshot.
ipc('ready');
