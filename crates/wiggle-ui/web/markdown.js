import { icon, extBadgeHtml, logoMarkSvg } from './icons.js';

export function esc(s) {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function renderInlineFallback(text) {
  const s = String(text ?? '');
  let out = '';
  let i = 0;
  while (i < s.length) {
    if (s[i] === '`') {
      const end = s.indexOf('`', i + 1);
      if (end > i + 1) {
        out += `<code class="md-inline">${esc(s.slice(i + 1, end))}</code>`;
        i = end + 1;
        continue;
      }
    }
    if (s[i] === '*' && s[i + 1] === '*') {
      const end = s.indexOf('**', i + 2);
      if (end > i + 2) {
        out += `<strong>${esc(s.slice(i + 2, end))}</strong>`;
        i = end + 2;
        continue;
      }
    }
    if (s[i] === '[') {
      const close = s.indexOf(']', i + 1);
      if (close > i + 1 && s[close + 1] === '(') {
        const parenEnd = s.indexOf(')', close + 2);
        if (parenEnd > close + 2) {
          const label = s.slice(i + 1, close);
          const url = s.slice(close + 2, parenEnd);
          out += `<a href="#" data-ext-url="${esc(url)}">${esc(label)}</a>`;
          i = parenEnd + 1;
          continue;
        }
      }
    }
    out += esc(s[i]);
    i += 1;
  }
  return out;
}

function renderInlineSpans(item) {
  if (Array.isArray(item.inlineSpans) && item.inlineSpans.length > 0) {
    return item.inlineSpans
      .map((sp) => {
        if (sp.kind === 1) return `<strong>${esc(sp.text)}</strong>`;
        if (sp.kind === 2) return `<code class="md-inline">${esc(sp.text)}</code>`;
        if (sp.kind === 3) {
          return `<a href="#" data-ext-url="${esc(sp.url || sp.text)}">${esc(sp.text)}</a>`;
        }
        return esc(sp.text);
      })
      .join('');
  }
  return renderInlineFallback(item.body);
}

export function renderDiffRows(diffLines, filePath = '', diffComments = [], activeCommentTarget = '', activeCommentDraft = '', splitView = false) {
  if (!Array.isArray(diffLines) || !diffLines.length) return '';
  const commentMap = new Map();
  for (const dc of diffComments || []) {
    commentMap.set(dc.value, dc.description);
  }

  const renderInlineForTarget = (target) => {
    const saved = target ? commentMap.get(target) : null;
    let out = '';
    if (saved) {
      out += `<div class="diff-inline-comment">
        <div style="display:flex;justify-content:space-between;align-items:center;font-size:var(--font-size-caption);color:var(--muted)">
          <span>Review note</span>
          <button type="button" class="btn" style="min-height:18px;margin:0;padding:0 5px" data-action="remove-diff-comment" data-target="${esc(target)}">×</button>
        </div>
        <div style="color:var(--text);margin-top:2px">${esc(saved)}</div>
      </div>`;
    }
    if (target && activeCommentTarget && activeCommentTarget === target) {
      out += `<div class="diff-inline-comment">
        <div style="font-family:var(--font-mono);font-size:var(--font-size-caption);color:var(--faint);margin-bottom:4px">${esc(target)}</div>
        <textarea id="diff-comment-draft-input" class="control-input" placeholder="Write inline review comment..." style="width:100%;min-height:46px;border:1px solid var(--border);padding:6px 8px;font-size:var(--font-size-ui)">${esc(activeCommentDraft || '')}</textarea>
        <div style="display:flex;gap:6px;justify-content:flex-end;margin-top:6px">
          <button type="button" class="btn" style="min-height:24px;margin:0;padding:0 8px" data-action="cancel-diff-comment">Cancel</button>
          <button type="button" class="btn" style="min-height:24px;margin:0;padding:0 10px;background:var(--primary-action);color:var(--primary-action-text)" data-action="save-diff-comment">Save</button>
        </div>
      </div>`;
    }
    return out;
  };

  if (splitView) {
    const pairs = [];
    let i = 0;
    while (i < diffLines.length) {
      const ln = diffLines[i];
      if (ln.kind === 3) {
        pairs.push({ hunk: ln });
        i += 1;
      } else if (ln.kind === 2) {
        const dels = [];
        const adds = [];
        while (i < diffLines.length && diffLines[i].kind === 2) { dels.push(diffLines[i]); i += 1; }
        while (i < diffLines.length && diffLines[i].kind === 1) { adds.push(diffLines[i]); i += 1; }
        const count = Math.max(dels.length, adds.length);
        for (let k = 0; k < count; k++) {
          pairs.push({ left: dels[k] || null, right: adds[k] || null });
        }
      } else if (ln.kind === 1) {
        pairs.push({ left: null, right: ln });
        i += 1;
      } else {
        pairs.push({ left: ln, right: ln });
        i += 1;
      }
    }
    return `<div class="md-pre diff"><div class="diff-split-grid">${pairs.map((p) => {
      if (p.hunk) {
        return `<div class="diff-split-cell hunk"><span></span><span>${esc(p.hunk.text || '')}</span><span></span></div>`;
      }
      const mkCell = (cell, side) => {
        if (!cell) return `<div class="diff-split-cell ${side}"><span></span><span></span><span></span></div>`;
        const cls = cell.kind === 1 ? 'add' : cell.kind === 2 ? 'del' : '';
        const num = cell.lineNum > 0 ? cell.lineNum : '';
        const prefix = cell.kind === 1 ? '+' : cell.kind === 2 ? '-' : '';
        const target = filePath && cell.lineNum > 0 ? `${filePath}:${cell.lineNum} | ${prefix}${cell.text}` : '';
        return `<div class="diff-split-cell ${side} ${cls}">
          <span class="diff-line-num">${num}</span>
          <span>${esc((prefix ? prefix + ' ' : '') + (cell.text || ''))}</span>
          ${target ? `<button class="diff-line-comment-btn" data-action="start-diff-comment" data-target="${esc(target)}" title="Add inline diff comment">+</button>` : '<span></span>'}
        </div>${renderInlineForTarget(target)}`;
      };
      return mkCell(p.left, 'left') + mkCell(p.right, 'right');
    }).join('')}</div></div>`;
  }

  return `<div class="md-pre diff">${diffLines
    .map((line) => {
      const cls = line.kind === 1 ? 'add' : line.kind === 2 ? 'del' : line.kind === 3 ? 'hunk' : '';
      const num = line.lineNum > 0 ? line.lineNum : '';
      const prefix = line.kind === 1 ? '+' : line.kind === 2 ? '-' : '';
      const target = filePath && line.lineNum > 0 ? `${filePath}:${line.lineNum} | ${prefix}${line.text}` : '';
      return `<div class="diff-line-row ${cls}">
        <span class="diff-line-num">${num}</span>
        <span>${esc((prefix ? prefix + ' ' : '') + (line.text || ''))}</span>
        ${target ? `<button class="diff-line-comment-btn" data-action="start-diff-comment" data-target="${esc(target)}" title="Add inline diff comment">+</button>` : '<span></span>'}
      </div>${renderInlineForTarget(target)}`;
    })
    .join('')}</div>`;
}

function toolGlyphFor(item) {
  if (item.kind === 2) return icon('sparkles');
  if (item.kind === 4) return icon('terminal');
  if (item.kind === 5) return icon('fileDiff');
  const title = (item.title || '').toLowerCase();
  if (title.includes('search') || title.includes('grep') || title.includes('find')) return icon('search');
  if (title.includes('list') || title.includes('dir')) return icon('folder');
  if (title.includes('compact')) return icon('sparkles');
  if (title.includes('edit') || title.includes('write') || title.includes('create')) {
    const ext = (item.filePath || item.subtitle || '').split('.').pop();
    return extBadgeHtml(ext, false);
  }
  return icon('fileText');
}

function renderActivityRow(item, diffState = {}) {
  if (item.kind === 2) {
    const justOpened = diffState.recentToggleKey === `block:${item.id}` ? ' just-opened' : '';
    return `<div class="reasoning${item.running ? ' live' : ''}">
      <button type="button" class="reasoning-head" data-action="toggle-block" data-id="${esc(item.id)}">
        ${icon('sparkles')}
        <span class="reasoning-label">${esc(item.title || 'Thought')}</span>
        <span class="reasoning-preview">${esc((item.body || '').replace(/\s+/g, ' ').slice(0, 120))}</span>
        <span class="reasoning-caret${item.expanded ? ' open' : ''}">${icon('chevronDown')}</span>
      </button>
      ${item.expanded && item.body ? `<div class="reasoning-expanded${justOpened}"><div class="reasoning-text">${esc(item.body)}</div></div>` : ''}
    </div>`;
  }

  const diffs =
    item.diffAdded > 0 || item.diffRemoved > 0
      ? `<span class="adds">+${item.diffAdded}</span> <span class="dels">-${item.diffRemoved}</span>`
      : '';
  const statusText = item.running ? 'running' : item.failed ? 'failed' : item.subtitle || '';
  const hasDetails = Boolean(item.body || (item.diffLines && item.diffLines.length));
  const diffPath = item.filePath || item.subtitle || '';
  const justOpened = diffState.recentToggleKey === `block:${item.id}` ? ' just-opened' : '';

  return `<div class="tool-row${item.expanded ? ' is-open' : ''}${item.failed ? ' is-error' : ''}">
    <button type="button" class="tool-row-toggle" data-action="toggle-block" data-id="${esc(item.id)}">
      <div class="tool-row-head">
        <span class="tool-row-ico">${item.running ? '<span class="agent-spinner"></span>' : item.failed ? icon('xCircle') : toolGlyphFor(item)}</span>
        <span class="act-name">${esc(item.title)}</span>
        ${item.subtitle && item.subtitle !== statusText ? `<span class="tool-row-sub">${esc(item.subtitle)}</span>` : ''}
        ${diffs}
        ${statusText ? `<span class="tool-row-status${item.running ? ' is-live' : item.failed ? ' failure' : ' is-done'}">${esc(statusText)}</span>` : ''}
        ${hasDetails ? `<span class="tool-row-caret${item.expanded ? ' open' : ''}">${icon('chevronDown')}</span>` : ''}
      </div>
    </button>
    ${
      item.expanded && hasDetails
        ? item.diffLines && item.diffLines.length
          ? `<div class="tool-row-details${justOpened}">${renderDiffRows(item.diffLines, diffPath, diffState.diffComments || [], diffState.diffCommentTarget || '', diffState.diffCommentDraft || '', Boolean(diffState.diffSplitView))}</div>`
          : `<div class="tool-row-details${justOpened}">${esc(item.body)}</div>`
        : ''
    }
  </div>`;
}

function renderProseSegment(item) {
  if (item.isHeading) {
    const lvl = Math.min(4, Math.max(1, item.headingLevel || 2));
    return `<h${lvl}>${renderInlineSpans(item)}</h${lvl}>`;
  }
  if (item.codeBody) {
    return `<div class="md-code">
      <div class="md-code-head">
        <span class="md-code-lang">${esc(item.codeLang || 'text')}</span>
        <button type="button" class="md-copy" data-action="copy-text" data-text="${esc(item.codeBody)}">Copy</button>
      </div>
      <pre class="md-pre"><code>${esc(item.codeBody)}</code></pre>
    </div>`;
  }
  if (Array.isArray(item.tableRows) && item.tableRows.length > 0) {
    const headRows = item.tableRows.filter((r) => r.header);
    const bodyRows = item.tableRows.filter((r) => !r.header);
    return `<div class="md-table-wrap"><table>
      ${headRows.length ? `<thead>${headRows.map((r) => `<tr>${(r.cells || []).map((c) => `<th>${esc(c)}</th>`).join('')}</tr>`).join('')}</thead>` : ''}
      <tbody>${bodyRows.map((r) => `<tr>${(r.cells || []).map((c) => `<td>${esc(c)}</td>`).join('')}</tr>`).join('')}</tbody>
    </table></div>`;
  }
  if (item.leadCode || (!item.isHeading && item.headingLevel > 0)) {
    const pad = Math.max(0, (item.headingLevel || 0) - 1) * 18;
    return `<ul style="margin-bottom:4px;margin-left:${pad}px"><li>${item.leadCode ? `<code class="md-inline">${esc(item.leadCode)}</code> ` : ''}${renderInlineSpans(item)}</li></ul>`;
  }
  return `<p>${renderInlineSpans(item)}</p>`;
}

export function renderTranscriptBlocks(items, diffState = {}) {
  const visibleItems = Array.isArray(items) ? items.filter((it) => !it.hiddenByTurn) : [];
  if (!visibleItems.length) return [];

  const html = [];
  let i = 0;
  while (i < visibleItems.length) {
    const it = visibleItems[i];
    if (it.kind === 0) {
      html.push(`<article class="msg user" role="article" tabindex="0">
        ${it.subtitle ? `<div class="msg-time" style="margin-bottom:4px">${esc(it.subtitle)}</div>` : ''}
        <div class="bubble">${esc(it.body)}</div>
        <div class="msg-footer">
          <div class="msg-actions">
            <button type="button" class="msg-copy" title="Copy prompt" data-action="copy-text" data-text="${esc(it.body)}">${icon('copy')}</button>
            <button type="button" class="msg-copy" title="Edit in composer" data-action="edit-user" data-text="${esc(it.body)}">${icon('pencil')}</button>
            ${it.turnId > 0 ? `<button type="button" class="msg-copy msg-revert" title="Revert files to before this turn" data-action="revert-turn" data-turn="${it.turnId}">${icon('rotateCcw')}</button>` : ''}
          </div>
        </div>
      </article>`);
      i += 1;
      continue;
    }

    if (it.kind === 1) {
      const turnId = it.turnId;
      const acts = [];
      let j = i + 1;
      while (j < visibleItems.length && visibleItems[j].turnId === turnId && [2, 4, 5, 6].includes(visibleItems[j].kind)) {
        acts.push(visibleItems[j]);
        j += 1;
      }
      const open = Boolean(it.expanded || it.running || acts.some((a) => a.running));
      const badgeDiff =
        it.diffAdded > 0 || it.diffRemoved > 0
          ? `<span class="tab-badge"><span class="adds">+${it.diffAdded}</span> <span class="dels">-${it.diffRemoved}</span></span>`
          : '';
      const readyPill = !it.running
        ? `<span class="tab-badge acts-badge-done">${icon('checkCircle')} Done</span>`
        : `<span class="tab-badge acts-badge-live"><span class="agent-spinner"></span> Thinking</span>`;
      const justOpened = diffState.recentToggleKey === `turn:${turnId}` ? ' just-opened' : '';
      html.push(`<div class="acts${open ? ' is-open' : ''}">
        <div class="acts-head-row">
          <button type="button" class="acts-toggle" data-action="toggle-turn-group" data-turn="${turnId}">
            <span class="acts-label${it.running ? ' wiggle-shimmer-text' : ''}">${esc(it.title)}</span>
            <span class="acts-caret${open ? ' open' : ''}">${icon('chevronDown')}</span>
          </button>
          ${badgeDiff}
          ${readyPill}
        </div>
        ${open && acts.length ? `<div class="acts-list${justOpened}">${acts.map((a) => renderActivityRow(a, diffState)).join('')}</div>` : ''}
      </div>`);
      i = j;
      continue;
    }

    if (it.kind === 3) {
      const segs = [it];
      let j = i + 1;
      while (j < visibleItems.length && visibleItems[j].kind === 3 && visibleItems[j].turnId === it.turnId) {
        segs.push(visibleItems[j]);
        j += 1;
      }
      const nonEmptySegs = segs.filter(
        (seg) =>
          seg.isHeading ||
          seg.codeBody ||
          (Array.isArray(seg.tableRows) && seg.tableRows.length > 0) ||
          seg.leadCode ||
          Boolean((seg.body || '').trim()) ||
          (Array.isArray(seg.spans) && seg.spans.some((sp) => Boolean((sp.text || '').trim())))
      );
      if (!nonEmptySegs.length) {
        i = j;
        continue;
      }
      const fullText = nonEmptySegs.map((s) => s.codeBody || s.body).filter(Boolean).join('\n\n');
      const lastSeg = nonEmptySegs[nonEmptySegs.length - 1];
      const fb = lastSeg.feedback || 0;
      html.push(`<article class="msg assistant" role="article" tabindex="0">
        <div class="msg-assistant-head">
          <span class="msg-assistant-badge">${logoMarkSvg(12)}</span>
          <span class="msg-assistant-author">Wiggle</span>
        </div>
        <div class="prose">${nonEmptySegs.map(renderProseSegment).join('')}</div>
        <div class="msg-footer">
          <div class="msg-actions msg-feedback-pill">
            <button type="button" class="msg-copy" title="Copy response" data-action="copy-text" data-text="${esc(fullText)}">${icon('copy')}</button>
            <button type="button" class="msg-feedback${fb === 1 ? ' active' : ''}" title="Helpful" data-action="thumbs" data-id="${esc(lastSeg.id)}" data-vote="1">${icon('thumbsUp')}</button>
            <button type="button" class="msg-feedback${fb === -1 ? ' active' : ''}" title="Needs work" data-action="thumbs" data-id="${esc(lastSeg.id)}" data-vote="-1">${icon('thumbsDown')}</button>
            ${it.turnId > 0 ? `<button type="button" class="msg-copy msg-fork" title="Fork session from here" data-action="fork-turn" data-turn="${it.turnId}">${icon('gitFork')}</button>` : ''}
          </div>
        </div>
      </article>`);
      i = j;
      continue;
    }

    if (it.kind === 7) {
      html.push(`<div class="notice-card" style="padding:8px 12px;border-radius:var(--radius-md);background:var(--raised);border:1px solid var(--border);color:${it.failed ? 'var(--danger-text)' : 'var(--muted)'}">${esc(it.body)}</div>`);
      i += 1;
      continue;
    }

    html.push(`<div class="acts-list">${renderActivityRow(it, diffState)}</div>`);
    i += 1;
  }

  return html;
}

export function renderTranscript(items, diffState = {}) {
  return renderTranscriptBlocks(items, diffState).join('');
}
