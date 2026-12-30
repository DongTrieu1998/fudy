// Keeps the docs consistent: links resolve, and every feature in the index has one Trello card,
// a name, a phase and the same place in the roadmap.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(import.meta.dirname, '..');
const SKIP = new Set(['node_modules', '.git', 'dist', 'target']);
const INDEX = 'docs/03-chuc-nang.md';
const ROADMAP = 'docs/02-lo-trinh.md';
const ID = /F-[A-Z]+-\d{2}/g;
const LINKED_ID = /^\[(F-[A-Z]+-\d{2})\]\((.*)\)$/;
const BARE_ID = /^F-[A-Z]+-\d{2}$/;
const CARD = /^https:\/\/trello\.com\/c\/[A-Za-z0-9]{8}$/;
// A retired feature keeps its row so that its code is never reused.
const RETIRED = 'đã bỏ';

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

// Only tables headed "Mã" define features; other tables may mention codes freely.
function indexRows(text) {
  const tables = text.match(/(?:^\|.*(?:\r?\n|$))+/gm) ?? [];
  return tables.flatMap((table) => {
    const [header, , ...rows] = table
      .trim()
      .split('\n')
      .map((line) =>
        line
          .trim()
          .replace(/^\||\|$/g, '')
          .split('|')
          .map((cell) => cell.trim()),
      );
    return header[0] === 'Mã' ? rows : [];
  });
}

export function checkFeatures(index, roadmap) {
  const errors = [];
  const features = new Map();
  const cards = new Map();
  for (const [first = '', name, phase = ''] of indexRows(index)) {
    const linked = first.match(LINKED_ID);
    const id = linked?.[1] ?? first.match(BARE_ID)?.[0];
    if (!id) {
      errors.push(`${INDEX}: "${first}" is not a feature code`);
      continue;
    }
    const link = linked?.[2];
    if (features.has(id)) errors.push(`${id}: defined twice`);
    if (!link) errors.push(`${id}: no card link`);
    else if (!CARD.test(link)) errors.push(`${id}: not a Trello card link ${link}`);
    else if (cards.has(link)) errors.push(`${id}: same card as ${cards.get(link)}`);
    else cards.set(link, id);
    if (!name) errors.push(`${id}: no name`);
    const valid = phase === RETIRED || /^P\d$/.test(phase);
    if (!valid) errors.push(`${id}: no valid phase`);
    features.set(id, valid ? phase : undefined);
  }
  if (!features.size) errors.push(`${INDEX}: no features`);

  const planned = new Map();
  for (const section of roadmap.split(/^## (?=P\d)/m).slice(1)) {
    const phase = section.slice(0, 2);
    const list = section.match(/\*\*Chức năng\*\*([\s\S]*?)(?=\n\*\*|\n## |$)/)?.[1] ?? '';
    for (const id of new Set(list.match(ID))) {
      if (planned.has(id)) errors.push(`${id}: listed in both ${planned.get(id)} and ${phase}`);
      planned.set(id, phase);
    }
  }
  for (const [id, phase] of features) {
    if (phase === RETIRED) {
      if (planned.has(id)) errors.push(`${id}: retired, but still in the roadmap`);
    } else if (phase && planned.get(id) !== phase) {
      errors.push(`${id}: index says ${phase}, roadmap says ${planned.get(id) ?? 'nothing'}`);
    }
  }
  for (const id of planned.keys()) {
    if (!features.has(id)) errors.push(`${ROADMAP}: unknown feature ${id}`);
  }

  return { errors, features };
}

function run() {
  const files = markdownFiles(ROOT);
  const { errors, features } = checkFeatures(read(join(ROOT, INDEX)), read(join(ROOT, ROADMAP)));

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

  for (const file of files) {
    for (const id of new Set(read(file).match(ID))) {
      if (!features.has(id))
        errors.push(`${relative(ROOT, file).replaceAll('\\', '/')}: unknown feature ${id}`);
    }
  }

  if (errors.length) {
    // The roadmap scan and the file scan can report the same code.
    console.error([...new Set(errors)].join('\n'));
    process.exit(1);
  }
  console.log(`Docs OK: ${files.length} files, ${features.size} features.`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) run();
