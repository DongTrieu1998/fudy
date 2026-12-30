import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('check-commit.mjs', import.meta.url));
const dir = mkdtempSync(join(tmpdir(), 'check-commit-'));
after(() => rmSync(dir, { recursive: true }));

function check(branch, ...args) {
  const env = { ...process.env, GITHUB_HEAD_REF: branch };
  const { status, stderr } = spawnSync(process.execPath, [script, ...args], {
    env,
    encoding: 'utf8',
  });
  return { ok: status === 0, stderr };
}

function commit(message, branch = 'task-16-note-scenes') {
  const file = join(dir, 'message');
  writeFileSync(file, message);
  return check(branch, '--file', file);
}

test('accepts Done and Ref on the last line, with or without a description', () => {
  assert.ok(commit('feat(note): add scenes\n\nDone FUDY-16\n').ok);
  assert.ok(commit('feat(note): add scenes\n\nWhy it is needed.\n\nRef FUDY-16\n').ok);
});

test('ignores the comment lines git adds to the editor', () => {
  assert.ok(commit('feat: add x\n\nRef FUDY-16\n# Please enter the commit message\n').ok);
});

test('rejects a missing, misplaced or malformed card code', () => {
  for (const body of [
    '',
    '\n\nDone FUDY-16\n\nMore text',
    '\n\nRefs: FUDY-16',
    '\n\ndone FUDY-16',
    '\n\nDone FUDY-0',
    '\n\nDone FUDY-16.',
  ]) {
    assert.match(commit(`feat: add x${body}`).stderr, /last line must be/, JSON.stringify(body));
  }
});

test('rejects a card that is not the one of the branch', () => {
  assert.match(commit('feat: add x\n\nDone FUDY-17').stderr, /branch is for FUDY-16/);
});

test('accepts every branch kind and rejects other names', () => {
  const message = 'feat: add x\n\nRef FUDY-16';
  for (const name of ['task-16-note-scenes', 'feat-16-snap', 'fix-16-a-b-2', 'docs-16-readme']) {
    assert.ok(commit(message, name).ok, name);
  }
  for (const name of [
    'feat/p0-note-scenes',
    'task-16',
    'task-note',
    'chore-16-x',
    'task-16-Note',
  ]) {
    assert.match(commit(message, name).stderr, /must look like/, name);
  }
});

test('on main only the message is checked', () => {
  assert.ok(commit('feat: add x\n\nRef FUDY-3', 'main').ok);
  assert.ok(!commit('feat: add x', 'main').ok);
});

test('still rejects attribution and a bad first line', () => {
  assert.match(commit('added x\n\nDone FUDY-16').stderr, /first line must look like/);
  assert.match(
    commit('feat: add x\n\nCo-Authored-By: A <a@b.c>\n\nDone FUDY-16').stderr,
    /remove co-author/,
  );
});

test('a pull request title needs no card code but no attribution either', () => {
  const title = (text) => check('task-16-note-scenes', '--title', text);
  assert.ok(title('feat(note): add scenes').ok);
  assert.match(title('docs: generated with Claude').stderr, /remove co-author/);
});

test('ignores the diff that commit -v adds, and Windows line endings', () => {
  const scissors = '# ------------------------ >8 ------------------------';
  assert.ok(commit(`feat: add x\n\nDone FUDY-16\n${scissors}\n# Below\ndiff --git a b\n+x`).ok);
  assert.ok(commit('feat: add x\r\n\r\nDone FUDY-16\r\n').ok);
});

test('checks real commits against the branch git reports', () => {
  const repo = mkdtempSync(join(dir, 'repo-'));
  // Hooks export GIT_DIR and friends; without this the test would touch the real repository.
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => !/^GIT(HUB)?_/.test(key)),
  );
  const run = (command, ...args) =>
    spawnSync(command, args, { cwd: repo, env, encoding: 'utf8', timeout: 20_000 });
  const git = (...args) => {
    const { status, stderr } = run('git', ...args);
    assert.equal(status, 0, stderr);
  };
  const add = (message) =>
    git(
      ...['-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false'],
      ...['commit', '-q', '--allow-empty', '--cleanup=verbatim', '-m', message],
    );
  const range = () => run(process.execPath, script, '--range', 'base..HEAD');

  git('init', '-q', '-b', 'task-16-note-scenes');
  add('chore: start');
  git('tag', 'base');
  add('feat: one\n\nRef FUDY-16');
  add('feat: two\n\nWhy.\n\nDone FUDY-16');
  assert.equal(range().status, 0, range().stderr);

  git('checkout', '-q', '--detach');
  assert.equal(range().status, 0, range().stderr);

  git('checkout', '-q', '-b', 'fix-17-other');
  assert.equal(range().stderr.match(/branch is for FUDY-17/g)?.length, 2);

  git('checkout', '-q', 'task-16-note-scenes');
  add('feat: three\n\nDone FUDY-16\n\n#12 more');
  assert.match(range().stderr, /last line must be/);
});
