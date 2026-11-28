import fs from 'fs/promises';
import path from 'path';
import { parseFrontmatter } from '../server/skills.mjs';
import { slugifySkill, installSkill } from '../server/capabilities.mjs';
import { SettingsStore } from '../server/settings.mjs';

async function readList(listPath) {
  try {
    const raw = await fs.readFile(listPath, 'utf8');
    return raw.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  } catch (e) {
    throw new Error(`Could not read ${listPath}: ${e.message}`);
  }
}

function isUnderAgents(p) {
  const lower = p.replace(/\\/g, '/').toLowerCase();
  return lower.includes('/.agents/') || lower.includes('/.agents');
}

function isOpenPets(p) {
  return p.toLowerCase().includes('openpets');
}

function extractGroupMembers(meta, body) {
  const members = new Set();
  if (meta.skills) {
    for (const part of meta.skills.split(/[;,\n]+/)) {
      const name = part.trim();
      if (name) members.add(name);
    }
  }
  // scan body for list items that look like skill names
  const lines = String(body || '').split(/\r?\n/);
  for (const line of lines) {
    const m = /^[-*]\s+([A-Za-z0-9._-]{2,120})\s*$/.exec(line.trim());
    if (m) members.add(m[1]);
  }
  return Array.from(members);
}

async function main() {
  const listPath = path.resolve('c_drive_skill_paths.txt');
  const allPaths = await readList(listPath);
  const filteredPaths = allPaths.filter((p) => isUnderAgents(p) && !isOpenPets(p));

  const parsed = [];
  for (const p0 of filteredPaths) {
    const p = p0;
    let content;
    try {
      content = await fs.readFile(p, 'utf8');
    } catch (e) {
      // skip unreadable
      continue;
    }
    const dir = path.dirname(p);
    const entryName = path.basename(dir);
    const { meta, body } = parseFrontmatter(content, entryName);
    const name = (meta.name || entryName || '').toString().trim();
    const slug = slugifySkill(name || entryName);
    const isGroup = (name && name.toLowerCase().startsWith('skill-group')) || Boolean(meta.group) || Boolean(meta.skills) || (entryName && entryName.toLowerCase().startsWith('skill-group'));
    const groupMembers = isGroup ? extractGroupMembers(meta, body) : [];
    parsed.push({ path: p, name, slug, isGroup, groupMembers, meta, body, entryName });
  }

  // map slug -> first-found entry
  const slugToEntry = new Map();
  for (const entry of parsed) {
    if (!entry.slug) continue;
    if (!slugToEntry.has(entry.slug)) slugToEntry.set(entry.slug, entry);
  }

  // collect group-referenced slugs and ensure they are included
  const referencedSlugs = new Set();
  for (const entry of parsed.filter((e) => e.isGroup)) {
    for (const memberName of entry.groupMembers) {
      const memberSlug = slugifySkill(memberName);
      if (memberSlug) referencedSlugs.add(memberSlug);
      // if we have a parsed file that matches that name exactly, ensure mapping
      const found = parsed.find((p) => (p.name && p.name.toLowerCase() === memberName.toLowerCase()) || p.slug === memberSlug);
      if (found && !slugToEntry.has(memberSlug)) slugToEntry.set(memberSlug, found);
    }
  }

  // final unique slugs set
  const uniqueSlugs = Array.from(slugToEntry.keys()).sort();

  const settings = new SettingsStore();
  await settings.load();

  const result = { scanned: allPaths.length, filtered: filteredPaths.length, parsed: parsed.length, unique: uniqueSlugs.length, installed: [], skipped: [], errors: [] };

  for (const slug of uniqueSlugs) {
    const entry = slugToEntry.get(slug);
    if (!entry) continue;
    let markdown;
    try {
      markdown = await fs.readFile(entry.path, 'utf8');
    } catch (e) {
      result.errors.push({ slug, path: entry.path, error: `read error: ${e.message}` });
      continue;
    }
    try {
      // try install without overwrite to avoid replacing existing
      const res = await installSkill({ settings, name: entry.name || entry.entryName || slug, markdown, overwrite: false });
      result.installed.push({ slug: res.id, path: res.path, replaced: res.replaced });
    } catch (e) {
      // if already installed, record skipped; else record error
      const msg = String(e?.message ?? e);
      if (msg.includes('already installed') || msg.includes('already installed.')) {
        result.skipped.push({ slug, path: entry.path, reason: msg });
      } else {
        result.errors.push({ slug, path: entry.path, error: msg });
      }
    }
  }

  await fs.writeFile('skill_import_result.json', JSON.stringify(result, null, 2), 'utf8');
  console.log(JSON.stringify(result, null, 2));
}

main().catch((err) => {
  console.error(JSON.stringify({ ok: false, error: String(err) }));
  process.exit(1);
});
