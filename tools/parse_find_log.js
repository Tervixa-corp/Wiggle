const fs = require('fs');
const path = require('path');
const errors = require('../skill_import_result.json').errors || [];
const logPath = path.resolve(process.cwd(), 'find-skills-install.log');
let log = '';
try { log = fs.readFileSync(logPath, 'utf8'); } catch (e) { console.error('Log not found', e.message); process.exit(1); }
const results = {};
for (const e of errors) {
  const slug = e.slug;
  const marker = new RegExp('---\\n' + slug + ': ([^\\n]+)', 'i');
  const m = log.match(marker);
  if (!m) {
    // fallback: search for 'SEARCH <slug>' occurrence
    const searchRe = new RegExp('SEARCH ' + slug, 'i');
    if (searchRe.test(log)) {
      // we have some find output but maybe no candidate
      // look for "No skills found for \"slug\""
      const noFoundRe = new RegExp('No skills found for "' + slug + '"', 'i');
      if (noFoundRe.test(log)) {
        results[slug] = { status: 'NO_CANDIDATE', detail: 'No skills found in find output' };
      } else {
        results[slug] = { status: 'UNKNOWN', detail: 'SEARCHED but no explicit marker' };
      }
    } else {
      results[slug] = { status: 'NOT_SEARCHED', detail: 'No entry in log' };
    }
  } else {
    const txt = m[1];
    if (/NO CANDIDATE/i.test(txt) || /NO CANDIDATE/i.test(m[0])) {
      results[slug] = { status: 'NO_CANDIDATE', detail: txt.trim() };
    } else if (/INSTALLED/i.test(txt)) {
      results[slug] = { status: 'INSTALLED', detail: txt.trim() };
    } else if (/INSTALL ERROR/i.test(txt) || /INSTALL ERROR/i.test(m[0]) ) {
      results[slug] = { status: 'INSTALL_ERROR', detail: txt.trim() };
    } else if (/FIND ERROR/i.test(txt) || /No skills found for/gi.test(log)) {
      results[slug] = { status: 'NO_CANDIDATE', detail: txt.trim() };
    } else {
      // Inspect the surrounding log for this slug
      const idx = log.indexOf('---\n' + slug + ':');
      if (idx >= 0) {
        const snippet = log.slice(idx, idx + 800);
        results[slug] = { status: 'UNKNOWN', detail: snippet };
      } else {
        results[slug] = { status: 'UNKNOWN', detail: txt.trim() };
      }
    }
  }
}
fs.writeFileSync('tools/find_install_summary.json', JSON.stringify(results, null, 2));
console.log('wrote tools/find_install_summary.json');
