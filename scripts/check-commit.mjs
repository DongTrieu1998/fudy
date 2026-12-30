// Checks the branch name and commit messages: Conventional Commits, a Trello card code on the
// last line, one author, no attribution trailers.
// Usage: --file <path> | --range <a..b> | --title <text>
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const TYPES = 'feat|fix|docs|refactor|perf|test|build|ci|chore|style|revert';
const HEADER = new RegExp(`^(${TYPES})(\\([a-z0-9-]+\\))?!?: \\S.*$`);
const CARD = /^(Done|Ref) FUDY-([1-9]\d*)$/;
const BRANCH = /^(task|feat|fix|docs)-([1-9]\d*)(-[a-z0-9]+)+$/;
const ATTRIBUTION = [
  /^\s*co-authored-by:/im,
  /^\s*claude-session:/im,
  /generated (with|by) .*(claude|copilot|chatgpt|gemini|cursor|codex)/i,
];

const git = (...args) => execFileSync('git', args, { encoding: 'utf8' });

// What git keeps from the editor file: no comment lines, nothing below the scissors of `commit -v`.
function editorText(raw) {
  return raw
    .replaceAll('\r\n', '\n')
    .split(/^# -+ >8 -+$/m)[0]
    .split('\n')
    .filter((line) => !line.startsWith('#'))
    .join('\n');
}

function attributionProblems(text) {
  return ATTRIBUTION.some((rule) => rule.test(text))
    ? ['remove co-author and AI attribution lines']
    : [];
}

function headerProblems(header) {
  const found = [];
  if (!HEADER.test(header)) {
    found.push(`first line must look like "feat(note): add edge snapping", got "${header}"`);
  }
  if (header.length > 72) found.push(`first line is ${header.length} characters, the limit is 72`);
  if (header.endsWith('.')) found.push('first line must not end with a period');
  return found;
}

function messageProblems(message, branchCard) {
  const text = message.trim();
  const lines = text.split('\n');
  const found = [...headerProblems(lines[0]), ...attributionProblems(text)];
  if (lines[1]) found.push('leave a blank line after the first line');
  const card = lines.at(-1).match(CARD)?.[2];
  if (!card) {
    found.push('last line must be "Done FUDY-16" (card finished) or "Ref FUDY-16" (not yet)');
  } else if (branchCard && card !== branchCard) {
    found.push(`last line names FUDY-${card}, but the branch is for FUDY-${branchCard}`);
  }
  return found;
}

// CI checks out a detached commit and gives the branch name in GITHUB_HEAD_REF instead.
// A detached checkout elsewhere, such as during a rebase, has no name to check.
const branch = process.env.GITHUB_HEAD_REF || git('branch', '--show-current').trim();

function run([mode, value]) {
  if (mode === '--title') {
    return [...headerProblems(value), ...attributionProblems(value)].map(
      (p) => `pull request title: ${p}`,
    );
  }

  const branchMatch = branch.match(BRANCH);
  const found = [];
  if (branch && branch !== 'main' && !branchMatch) {
    found.push(`branch "${branch}" must look like task-16-note-scenes (task, feat, fix or docs)`);
  }
  const check = (label, message) =>
    found.push(...messageProblems(message, branchMatch?.[2]).map((p) => `${label}: ${p}`));

  if (mode === '--file') {
    check('this commit', editorText(readFileSync(value, 'utf8')));
  } else if (mode === '--range') {
    const log = git('log', '--no-merges', '--format=%h%x00%B%x01', value);
    for (const entry of log.split('\x01')) {
      if (entry.trim()) check(...entry.trim().split('\0'));
    }
  } else {
    throw new Error('expected --file, --range or --title');
  }
  return found;
}

const found = run(process.argv.slice(2));
for (const problem of found) console.error(problem);
process.exit(found.length ? 1 : 0);
