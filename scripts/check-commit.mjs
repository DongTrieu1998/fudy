// Checks commit messages: Conventional Commits, one author, no attribution trailers.
// Usage: --file <path> | --range <a..b> | --title <text>
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const TYPES = 'feat|fix|docs|refactor|perf|test|build|ci|chore|style|revert';
const HEADER = new RegExp(`^(${TYPES})(\\([a-z0-9-]+\\))?!?: \\S.*$`);
const ATTRIBUTION = [
  /^\s*co-authored-by:/im,
  /^\s*claude-session:/im,
  /generated (with|by) .*(claude|copilot|chatgpt|gemini|cursor|codex)/i,
];

export function problems(message) {
  const text = message
    .split('\n')
    .filter((line) => !line.startsWith('#'))
    .join('\n')
    .trim();
  const [header = '', second] = text.split('\n');
  const found = [];
  if (!HEADER.test(header)) {
    found.push(`first line must look like "feat(note): add edge snapping", got "${header}"`);
  }
  if (header.length > 72) found.push(`first line is ${header.length} characters, the limit is 72`);
  if (header.endsWith('.')) found.push('first line must not end with a period');
  if (second) found.push('leave a blank line after the first line');
  if (ATTRIBUTION.some((rule) => rule.test(text))) {
    found.push('remove co-author and AI attribution lines');
  }
  return found;
}

const git = (...args) => execFileSync('git', args, { encoding: 'utf8' });

function messages([mode, value]) {
  if (mode === '--file') return [['this commit', readFileSync(value, 'utf8')]];
  if (mode === '--title') return [['pull request title', value]];
  if (mode === '--range') {
    return git('log', '--no-merges', '--format=%h%x00%B%x01', value)
      .split('\x01')
      .map((entry) => entry.trim())
      .filter(Boolean)
      .map((entry) => entry.split('\0'));
  }
  throw new Error('expected --file, --range or --title');
}

let failed = false;
for (const [label, message] of messages(process.argv.slice(2))) {
  for (const problem of problems(message)) {
    failed = true;
    console.error(`${label}: ${problem}`);
  }
}
process.exit(failed ? 1 : 0);
