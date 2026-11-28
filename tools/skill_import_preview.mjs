import fs from 'fs/promises';
import path from 'path';
import { fileURLToPath } from 'url';
import { parseFrontmatter } from '../server/skills.mjs';

async function main() {
  const listPath = path.resolve('c_drive_skill_paths.txt');
  let raw;
  try {
    raw = await fs.readFile(listPath, 'utf8');
  } catch (e) {
    console.error(JSON.stringify({ ok: false, error: `Missing ${listPath}` }));
    process.exit(1);
  }
  const lines = raw.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  const roots = [path.resolve('C:/.agents/skills'), path.resolve('C:/Users/Remya/.agents/skills'), path.resolve('C:/Users/Remya/.agents')];
  const filtered = lines.filter((p) => {
    const norm = p.replace(/\\\\/g, '/').replace(/\\/g, '/');
    const lower = norm.toLowerCase();
    if (!lower.includes('/.agents/')) return false;
    if (lower.includes('openpets')) return false;
    // ensure path is under .agents
    return true;
  });

  const normalMap = new Map();
  const groupList = [];
  for (const rawPath of filtered) {
    const p = rawPath.replace(/\/g, '/').replace(/^C:\/+/i, 'C:/');
    let content = '';
    try {
      content = await fs.readFile(p, 'utf8');
    } catch (e) {
      // skip unreadable
      continue;
    }
    const dir = path.dirname(p);
    const entryName = path.basename(path.dirname(p));
    const { meta } = parseFrontmatter(content, entryName);
    const name = (meta.name || entryName || '').toString().trim();
    const key = name.toLowerCase();
    const isGroup = entryName.toLowerCase().startsWith('skill-group') || (name && name.toLowerCase().startsWith('skill-group'));
    if (isGroup) {
      groupList.push({ name: name || entryName, path: p });
    } else {
      if (!normalMap.has(key)) normalMap.set(key, { name: name || entryName, path: p });
    }
  }

  // compute final names after group overwrite (groups may replace)
  const normalNames = new Set([...normalMap.keys()].filter(Boolean));
  const groupNames = new Set(groupList.map((g) => (g.name || path.basename(path.dirname(g.path))).toLowerCase()));
  const finalNames = new Set(normalNames);
  for (const g of groupNames) finalNames.add(g);

  const summary = {
    ok: true,
    scanned: lines.length,
    filtered: filtered.length,
    normal_count: normalMap.size,
    group_count: groupList.length,
    deduped_total_after_groups: finalNames.size,
    sample_normal: Array.from(normalMap.values()).slice(0, 20),
    sample_groups: groupList.slice(0, 20),
  };
  await fs.writeFile('skill_import_preview.json', JSON.stringify(summary, null, 2), 'utf8');
  console.log(JSON.stringify(summary, null, 2));
}

main().catch((err) => {
  console.error(JSON.stringify({ ok: false, error: String(err) }));
  process.exit(1);
});
