// Keeps the docs consistent: links resolve, and every feature has a phase, acceptance
// criteria and a place in the roadmap.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';

const ROOT = resolve(import.meta.dirname, '..');
const SKIP = new Set(['node_modules', '.git', 'dist', 'target']);
const errors = [];

function markdownFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    if (SKIP.has(entry.name)) return [];
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return markdownFiles(path);
    return entry.name.endsWith('.md') ? [path] : [];
  });
}

const read = (path) => readFileSync(path, 'utf8');
const withoutCode = (text) => text.replace(/```[\s\S]*?```/g, '').replace(/`[^`\n]*`/g, '');

// GitHub's heading slug: lower case, drop punctuation, spaces become hyphens.
function anchors(text) {
  const seen = new Map();
  return new Set(
    [...text.replace(/```[\s\S]*?```/g, '').matchAll(/^#{1,6} (.+)$/gm)].map(([, title]) => {
      const slug = title
        .toLowerCase()
        .replace(/[^\p{L}\p{M}\p{N}\s_-]/gu, '')
        .trim()
        .replace(/\s/g, '-');
      const count = seen.get(slug) ?? 0;
      seen.set(slug, count + 1);
      return count ? `${slug}-${count}` : slug;
    }),
  );
}

const files = markdownFiles(ROOT);

for (const file of files) {
  const name = relative(ROOT, file);
  for (const [, target] of withoutCode(read(file)).matchAll(/\]\(([^)\s]+)\)/g)) {
    if (/^[a-z]+:/i.test(target)) continue;
    const [path, hash] = target.split('#');
    const destination = path ? resolve(dirname(file), decodeURIComponent(path)) : file;
    if (!existsSync(destination)) errors.push(`${name}: broken link ${target}`);
    else if (hash && destination.endsWith('.md')) {
      if (!anchors(read(destination)).has(decodeURIComponent(hash))) {
        errors.push(`${name}: missing heading ${target}`);
      }
    }
  }
}

const ID = /F-[A-Z]+-\d{2}/g;
const features = new Map();
const spec = read(join(ROOT, 'docs/03-chuc-nang.md'));
for (const block of spec.split(/^### (?=F-)/m).slice(1)) {
  const body = block.split(/^## /m)[0];
  const id = body.match(ID)?.[0];
  if (features.has(id)) errors.push(`${id}: defined twice`);
  const phase = body.match(/\*\*Phase:\*\* (P\d)/)?.[1];
  if (!phase) errors.push(`${id}: no phase`);
  const criteria = [...body.matchAll(/^- A(\d+)\. \S/gm)].map(([, n]) => Number(n));
  if (!criteria.length) errors.push(`${id}: no acceptance criteria`);
  if (criteria.some((n, i) => n !== i + 1)) errors.push(`${id}: criteria are not numbered A1, A2…`);
  features.set(id, phase);
}

const planned = new Map();
for (const section of read(join(ROOT, 'docs/02-lo-trinh.md'))
  .split(/^## (?=P\d)/m)
  .slice(1)) {
  const phase = section.slice(0, 2);
  const list = section.match(/\*\*Chức năng\*\*([\s\S]*?)(?=\n\*\*|\n## |$)/)?.[1] ?? '';
  for (const id of new Set(list.match(ID))) {
    if (planned.has(id)) errors.push(`${id}: listed in both ${planned.get(id)} and ${phase}`);
    planned.set(id, phase);
  }
}
for (const [id, phase] of features) {
  if (planned.get(id) !== phase) {
    errors.push(`${id}: spec says ${phase}, roadmap says ${planned.get(id) ?? 'nothing'}`);
  }
}

for (const file of files) {
  for (const id of new Set(read(file).match(ID))) {
    if (!features.has(id)) errors.push(`${relative(ROOT, file)}: unknown feature ${id}`);
  }
}

if (errors.length) {
  console.error(errors.join('\n'));
  process.exit(1);
}
console.log(`Docs OK: ${files.length} files, ${features.size} features.`);
