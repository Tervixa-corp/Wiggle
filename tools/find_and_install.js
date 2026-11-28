const fs = require('fs');
const { execSync } = require('child_process');
const errs = require('../skill_import_result.json').errors || [];
const results = { installed: [], not_found: [], errors: [] };

function run(cmd, opts = {}) {
  return execSync(cmd, { encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'], ...opts });
}

for (const e of errs) {
  const slug = e.slug;
  try {
    console.log('FIND', slug);
    const out = run(`npx --yes skills find ${slug}`, { timeout: 120000 });
    // Try to extract first owner/repo@skill match
    const lines = out.split(/\r?\n/);
    let candidate = null;
    for (const line of lines) {
      // match patterns like owner/repo@skillName or owner/repo@skill
      const m = line.match(/([a-zA-Z0-9_.-]+\/[a-zA-Z0-9_.-]+)@([^\s]+)/);
      if (m) { candidate = `${m[1]}@${m[2]}`; break; }
    }
    if (!candidate) {
      results.not_found.push({ slug, path: e.path, note: 'no candidate match in find output' });
      fs.appendFileSync('find-skills-install.log', `---\n${slug}: NO CANDIDATE\n${out}\n`);
      continue;
    }
    // Install the candidate
    console.log('INSTALL', candidate);
    try {
      const instOut = run(`npx --yes skills add ${candidate} -g -y`, { timeout: 180000 });
      results.installed.push({ slug, path: e.path, candidate, output: instOut.trim().slice(0,2000) });
      fs.appendFileSync('find-skills-install.log', `---\n${slug}: INSTALLED ${candidate}\n${instOut}\n`);
    } catch (instErr) {
      const msg = instErr.stderr || instErr.message || String(instErr);
      results.errors.push({ slug, path: e.path, candidate, error: msg });
      fs.appendFileSync('find-skills-install.log', `---\n${slug}: INSTALL ERROR ${candidate}\n${msg}\n`);
    }
  } catch (err) {
    const msg = err.stderr || err.message || String(err);
    results.errors.push({ slug, path: e.path, error: msg });
    fs.appendFileSync('find-skills-install.log', `---\n${slug}: FIND ERROR\n${msg}\n`);
  }
}
fs.writeFileSync('find-install-results.json', JSON.stringify(results, null, 2));
console.log('done');
