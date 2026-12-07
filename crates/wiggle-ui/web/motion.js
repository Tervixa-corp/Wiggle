// GPU-composited Morph + Blur motion engine for Tervixa Wiggle Studio.
// Provides FLIP layout transitions, shared-pill morphing, exit ghost snapshots,
// origin-aware blur popovers, staggered choreography, and reduced-motion safety.

const EASING_MORPH = 'cubic-bezier(0.22, 1, 0.36, 1)';
const EASING_EXIT = 'cubic-bezier(0.32, 0.72, 0, 1)';

const activeExitTimers = new WeakMap();
const pillRectCache = new Map();
const flipRectCache = new Map();
let lastTriggerRect = null;
let exitLayerEl = null;

export function prefersReducedMotion() {
  return (
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

function ensureExitLayer() {
  if (exitLayerEl && document.body.contains(exitLayerEl)) return exitLayerEl;
  exitLayerEl = document.createElement('div');
  exitLayerEl.className = 'motion-exit-layer';
  exitLayerEl.setAttribute('aria-hidden', 'true');
  document.body.appendChild(exitLayerEl);
  return exitLayerEl;
}

function scrubCloneIds(node) {
  if (node.removeAttribute) {
    node.removeAttribute('id');
    node.removeAttribute('autofocus');
    node.setAttribute('aria-hidden', 'true');
    if ('tabIndex' in node) node.tabIndex = -1;
  }
  const withIds = node.querySelectorAll ? node.querySelectorAll('[id]') : [];
  for (const el of withIds) {
    el.removeAttribute('id');
    el.removeAttribute('autofocus');
  }
}

function syncScrollOffsets(srcRoot, cloneRoot) {
  const srcScrolls = srcRoot.querySelectorAll('*');
  const cloneScrolls = cloneRoot.querySelectorAll('*');
  if (srcScrolls.length !== cloneScrolls.length) return;
  for (let i = 0; i < srcScrolls.length; i++) {
    const s = srcScrolls[i];
    if (s.scrollTop > 0) cloneScrolls[i].scrollTop = s.scrollTop;
    if (s.scrollLeft > 0) cloneScrolls[i].scrollLeft = s.scrollLeft;
  }
}

/**
 * Snapshot a soon-to-be-replaced/removed element into a fixed pointer-events:none
 * ghost layer and animate it out with optical blur + spatial transform.
 */
export function spawnExitGhost(sourceEl, variant = 'screen-fade', customDurationMs = 0) {
  if (!sourceEl || prefersReducedMotion()) return null;
  const rect = sourceEl.getBoundingClientRect();
  if (rect.width < 2 || rect.height < 2) return null;

  const layer = ensureExitLayer();
  const ghost = sourceEl.cloneNode(true);
  scrubCloneIds(ghost);
  syncScrollOffsets(sourceEl, ghost);

  ghost.classList.add('motion-exit-ghost', `motion-exit-${variant}`);
  ghost.style.position = 'fixed';
  ghost.style.left = `${rect.left}px`;
  ghost.style.top = `${rect.top}px`;
  ghost.style.width = `${rect.width}px`;
  ghost.style.height = `${rect.height}px`;
  ghost.style.margin = '0';
  ghost.style.pointerEvents = 'none';

  // Preserve trigger origin for popover exits if present
  const ox = sourceEl.style.getPropertyValue('--origin-x');
  const oy = sourceEl.style.getPropertyValue('--origin-y');
  if (ox) ghost.style.setProperty('--origin-x', ox);
  if (oy) ghost.style.setProperty('--origin-y', oy);

  layer.appendChild(ghost);

  const dur = customDurationMs || (variant === 'popover' ? 145 : variant === 'modal-backdrop' ? 170 : 210);
  const cleanup = () => {
    const prevTimer = activeExitTimers.get(ghost);
    if (prevTimer) clearTimeout(prevTimer);
    ghost.remove();
  };

  if (typeof ghost.animate === 'function') {
    const keyframesByVariant = {
      'screen-fade': [
        { opacity: 1, transform: 'scale(1) translate3d(0, 0, 0)', filter: 'blur(0px)' },
        { opacity: 0, transform: 'scale(0.986) translate3d(0, -6px, 0)', filter: 'blur(6px)' },
      ],
      'panel-fwd': [
        { opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0px)' },
        { opacity: 0, transform: 'translate3d(-16px, 0, 0) scale(0.992)', filter: 'blur(5px)' },
      ],
      'panel-back': [
        { opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0px)' },
        { opacity: 0, transform: 'translate3d(16px, 0, 0) scale(0.992)', filter: 'blur(5px)' },
      ],
      'popover': [
        { opacity: 1, transform: 'scale(1) translate3d(0, 0, 0)', filter: 'blur(0px)' },
        { opacity: 0, transform: 'scale(0.92) translate3d(0, -4px, 0)', filter: 'blur(5px)' },
      ],
      'tab-chip': [
        { opacity: 1, transform: 'scale(1)', filter: 'blur(0px)' },
        { opacity: 0, transform: 'scale(0.84)', filter: 'blur(4px)' },
      ],
      'modal-backdrop': [
        { opacity: 1 },
        { opacity: 0 },
      ],
    };
    const frames = keyframesByVariant[variant] || keyframesByVariant['screen-fade'];
    const anim = ghost.animate(frames, { duration: dur, easing: EASING_EXIT, fill: 'forwards' });
    if (variant === 'modal-backdrop') {
      const panel = ghost.querySelector('.modal-panel');
      if (panel && typeof panel.animate === 'function') {
        panel.animate(
          [
            { opacity: 1, transform: 'scale(1) translate3d(0, 0, 0)', filter: 'blur(0px)' },
            { opacity: 0, transform: 'scale(0.955) translate3d(0, 6px, 0)', filter: 'blur(6px)' },
          ],
          { duration: dur, easing: EASING_EXIT, fill: 'forwards' }
        );
      }
    }
    anim.onfinish = cleanup;
    anim.oncancel = cleanup;
  }

  const timer = setTimeout(cleanup, dur + 40);
  activeExitTimers.set(ghost, timer);
  return ghost;
}

/**
 * Play a GPU morph + blur entrance directly via Web Animations API so keyframes
 * never stick filter/transform artifacts after completion.
 */
export function playEnterMorph(el, variant = 'screen', customDurationMs = 0) {
  if (!el || prefersReducedMotion() || typeof el.animate !== 'function') return;
  const presets = {
    'screen': {
      dur: 270,
      frames: [
        { opacity: 0, transform: 'scale(0.986) translate3d(0, 8px, 0)', filter: 'blur(6px)' },
        { opacity: 1, transform: 'scale(1) translate3d(0, 0, 0)', filter: 'blur(0px)' },
      ],
    },
    'panel-fwd': {
      dur: 240,
      frames: [
        { opacity: 0, transform: 'translate3d(16px, 0, 0) scale(0.992)', filter: 'blur(5px)' },
        { opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0px)' },
      ],
    },
    'panel-back': {
      dur: 240,
      frames: [
        { opacity: 0, transform: 'translate3d(-16px, 0, 0) scale(0.992)', filter: 'blur(5px)' },
        { opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0px)' },
      ],
    },
    'popover': {
      dur: 195,
      frames: [
        { opacity: 0, transform: 'scale(0.92) translate3d(0, -4px, 0)', filter: 'blur(6px)' },
        { opacity: 1, transform: 'scale(1) translate3d(0, 0, 0)', filter: 'blur(0px)' },
      ],
    },
    'modal': {
      dur: 220,
      frames: [
        { opacity: 0, transform: 'scale(0.94) translate3d(0, 10px, 0)', filter: 'blur(7px)' },
        { opacity: 1, transform: 'scale(1) translate3d(0, 0, 0)', filter: 'blur(0px)' },
      ],
    },
    'msg': {
      dur: 210,
      frames: [
        { opacity: 0, transform: 'translate3d(0, 8px, 0) scale(0.99)', filter: 'blur(4px)' },
        { opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0px)' },
      ],
    },
    'tab': {
      dur: 210,
      frames: [
        { opacity: 0, transform: 'scale(0.88)', filter: 'blur(4px)' },
        { opacity: 1, transform: 'scale(1)', filter: 'blur(0px)' },
      ],
    },
  };
  const cfg = presets[variant] || presets.screen;
  const dur = customDurationMs || cfg.dur;
  el.animate(cfg.frames, { duration: dur, easing: EASING_MORPH, fill: 'none' });
}

export function playBackdropEnter(backdropEl) {
  if (!backdropEl || prefersReducedMotion() || typeof backdropEl.animate !== 'function') return;
  backdropEl.animate(
    [
      { opacity: 0, backdropFilter: 'blur(0px)' },
      { opacity: 1, backdropFilter: 'blur(8px)' },
    ],
    { duration: 200, easing: EASING_MORPH, fill: 'none' }
  );
  const panel = backdropEl.querySelector('.modal-panel');
  if (panel) playEnterMorph(panel, 'modal');
}

/**
 * Record the bounding rect of the UI element the user just activated so opened
 * popovers scale and unblur directly from their trigger coordinates.
 */
export function recordTriggerOrigin(triggerEl) {
  if (!triggerEl || typeof triggerEl.getBoundingClientRect !== 'function') return;
  const r = triggerEl.getBoundingClientRect();
  if (r.width <= 0 && r.height <= 0) return;
  lastTriggerRect = {
    cx: r.left + r.width / 2,
    cy: r.top + r.height / 2,
    t: performance.now(),
  };
}

export function applyOriginToMenu(menuEl) {
  if (!menuEl) return;
  if (lastTriggerRect && performance.now() - lastTriggerRect.t < 450) {
    const mr = menuEl.getBoundingClientRect();
    if (mr.width > 0 && mr.height > 0) {
      const ox = Math.max(0, Math.min(mr.width, lastTriggerRect.cx - mr.left));
      const oy = Math.max(0, Math.min(mr.height, lastTriggerRect.cy - mr.top));
      menuEl.style.setProperty('--origin-x', `${Math.round(ox)}px`);
      menuEl.style.setProperty('--origin-y', `${Math.round(oy)}px`);
      menuEl.style.transformOrigin = `${Math.round(ox)}px ${Math.round(oy)}px`;
    }
  }
}

/**
 * Shared-element pill/indicator morph across active items in a container.
 * Measures previous active rect under `groupKey`, creates or locates `.morph-pill`,
 * and animates from the old pill geometry to the new active target via WAAPI.
 */
export function morphPillGroup(groupKey, containerEl, activeEl) {
  if (!containerEl) return;
  const existingPill = containerEl.querySelector(':scope > .morph-pill');

  if (!activeEl) {
    if (existingPill) existingPill.remove();
    pillRectCache.delete(groupKey);
    return;
  }

  const cRect = containerEl.getBoundingClientRect();
  const aRect = activeEl.getBoundingClientRect();
  if (cRect.width <= 0 || aRect.width <= 0) return;

  const target = {
    x: aRect.left - cRect.left + containerEl.scrollLeft,
    y: aRect.top - cRect.top + containerEl.scrollTop,
    w: aRect.width,
    h: aRect.height,
  };

  let pill = existingPill;
  if (!pill) {
    pill = document.createElement('span');
    pill.className = 'morph-pill';
    pill.setAttribute('aria-hidden', 'true');
    containerEl.insertBefore(pill, containerEl.firstChild);
  }

  pill.style.width = `${target.w}px`;
  pill.style.height = `${target.h}px`;
  pill.style.transform = `translate3d(${target.x}px, ${target.y}px, 0)`;

  const prev = pillRectCache.get(groupKey);
  pillRectCache.set(groupKey, target);

  if (
    prev &&
    !prefersReducedMotion() &&
    typeof pill.animate === 'function' &&
    (Math.abs(prev.x - target.x) > 0.5 ||
      Math.abs(prev.y - target.y) > 0.5 ||
      Math.abs(prev.w - target.w) > 0.5 ||
      Math.abs(prev.h - target.h) > 0.5)
  ) {
    const sx = prev.w > 0 ? prev.w / target.w : 1;
    const sy = prev.h > 0 ? prev.h / target.h : 1;
    const dx = prev.x - target.x;
    const dy = prev.y - target.y;
    pill.animate(
      [
        {
          transformOrigin: 'top left',
          transform: `translate3d(${target.x + dx}px, ${target.y + dy}px, 0) scale(${sx}, ${sy})`,
        },
        {
          transformOrigin: 'top left',
          transform: `translate3d(${target.x}px, ${target.y}px, 0) scale(1, 1)`,
        },
      ],
      { duration: 240, easing: EASING_MORPH, fill: 'none' }
    );
  }
}

/**
 * Snapshot positions of keyed items in a container before a DOM patch.
 */
export function captureFlipGroup(groupKey, containerEl, selector, getKey) {
  if (!containerEl || prefersReducedMotion()) return;
  const map = new Map();
  const els = containerEl.querySelectorAll(selector);
  for (const el of els) {
    const k = getKey(el);
    if (!k) continue;
    map.set(k, { rect: el.getBoundingClientRect(), el });
  }
  flipRectCache.set(groupKey, map);
}

/**
 * After DOM patch, invert position delta and smoothly animate surviving items
 * while running subtle morph entrance for brand-new items.
 */
export function playFlipGroup(groupKey, containerEl, selector, getKey) {
  const prevMap = flipRectCache.get(groupKey);
  flipRectCache.delete(groupKey);
  if (!containerEl || !prevMap || prefersReducedMotion()) return;

  const els = containerEl.querySelectorAll(selector);
  for (const el of els) {
    const k = getKey(el);
    if (!k) continue;
    const prev = prevMap.get(k);
    if (!prev) {
      playEnterMorph(el, 'tab');
      continue;
    }
    const nextRect = el.getBoundingClientRect();
    const dx = prev.rect.left - nextRect.left;
    const dy = prev.rect.top - nextRect.top;
    if ((Math.abs(dx) > 0.5 || Math.abs(dy) > 0.5) && typeof el.animate === 'function') {
      el.animate(
        [
          { transform: `translate3d(${dx}px, ${dy}px, 0)` },
          { transform: 'translate3d(0, 0, 0)' },
        ],
        { duration: 220, easing: EASING_MORPH, fill: 'none' }
      );
    }
  }
}

/**
 * Stagger GPU entrance choreography across a list of newly mounted cards or pills.
 */
export function staggerReveal(containerEl, selector, stepMs = 24, maxItems = 8) {
  if (!containerEl || prefersReducedMotion() || typeof Element.prototype.animate !== 'function') return;
  const items = Array.from(containerEl.querySelectorAll(selector)).slice(0, maxItems);
  items.forEach((el, idx) => {
    el.animate(
      [
        { opacity: 0, transform: 'translate3d(0, 8px, 0) scale(0.98)', filter: 'blur(4px)' },
        { opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0px)' },
      ],
      {
        duration: 240,
        delay: idx * stepMs,
        easing: EASING_MORPH,
        fill: 'backwards',
      }
    );
  });
}

/**
 * Trigger an optical lighting veil transition when switching themes.
 */
export function playThemeMorph(shellEl) {
  if (!shellEl || prefersReducedMotion() || typeof shellEl.animate !== 'function') return;
  shellEl.animate(
    [
      { filter: 'blur(3px) brightness(0.92)' },
      { filter: 'blur(0px) brightness(1)' },
    ],
    { duration: 260, easing: EASING_MORPH, fill: 'none' }
  );
}
