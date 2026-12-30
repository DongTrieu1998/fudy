import assert from 'node:assert/strict';
import { test } from 'node:test';
import { checkFeatures } from './check-docs.mjs';

const card = (n) => `https://trello.com/c/AbCd123${n}`;
const row = (id, link = card(1), name = 'Note', phase = 'P1') =>
  `| [${id}](${link}) | ${name} | ${phase} |`;
const table = (...rows) => ['| Mã | Tên | Phase |', '| --- | --- | --- |', ...rows, ''].join('\n');
const roadmap = (phases) =>
  Object.entries(phases)
    .map(([phase, ids]) => `## ${phase}. X\n\n**Chức năng**\n\n- ${ids}\n\n**Kết quả:** x\n`)
    .join('\n');

const one = row('F-NOTE-01');
const plan = roadmap({ P1: 'F-NOTE-01' });
const errorsFor = (rows, phases = plan) => checkFeatures(table(...rows), phases).errors;

test('accepts a valid index, with padded cells and several tables', () => {
  const index = `${table(one)}\n## Ghi nhanh\n\n${table(`|  [F-CAP-01](${card(2)})   | Ghi   |  P2   |`)}`;
  const result = checkFeatures(index, roadmap({ P1: 'F-NOTE-01', P2: 'F-CAP-01' }));
  assert.deepEqual(result.errors, []);
  assert.deepEqual(
    [...result.features],
    [
      ['F-NOTE-01', 'P1'],
      ['F-CAP-01', 'P2'],
    ],
  );
});

test('rejects a code defined twice', () => {
  assert.deepEqual(errorsFor([one, row('F-NOTE-01', card(2))]), ['F-NOTE-01: defined twice']);
});

test('rejects two codes sharing a card', () => {
  const errors = errorsFor([one, row('F-NOTE-02')], roadmap({ P1: 'F-NOTE-01, F-NOTE-02' }));
  assert.deepEqual(errors, ['F-NOTE-02: same card as F-NOTE-01']);
});

test('reports a row without a link instead of skipping it', () => {
  assert.deepEqual(errorsFor(['| F-NOTE-01 | Note | P1 |']), ['F-NOTE-01: no card link']);
  assert.deepEqual(errorsFor([row('F-NOTE-01', '')]), ['F-NOTE-01: no card link']);
  assert.match(errorsFor([one, '| F-NOTE-2 | Note | P1 |'])[0], /is not a feature code/);
});

test('rejects a link that is not a card short link', () => {
  for (const link of [
    'https://trello.com/c/AbCd123',
    'https://trello.com/c/AbCd12345',
    'https://trello.com/c/AbCd1231/12-note',
    'https://trello.com/b/AbCd1231',
    'http://trello.com/c/AbCd1231',
    'note.md',
  ]) {
    assert.deepEqual(
      errorsFor([row('F-NOTE-01', link)]),
      [`F-NOTE-01: not a Trello card link ${link}`],
      link,
    );
  }
});

test('rejects a missing name', () => {
  assert.deepEqual(errorsFor([row('F-NOTE-01', card(1), '')]), ['F-NOTE-01: no name']);
});

test('rejects a missing or malformed phase', () => {
  for (const phase of ['', '1', 'P10', 'p1']) {
    const errors = errorsFor([row('F-NOTE-01', card(1), 'Note', phase)]);
    assert.deepEqual(errors, ['F-NOTE-01: no valid phase'], phase);
  }
});

test('rejects an empty index', () => {
  assert.deepEqual(checkFeatures('# 03\n', '').errors, ['docs/03-chuc-nang.md: no features']);
});

test('rejects a phase that differs from the roadmap', () => {
  assert.deepEqual(errorsFor([one], roadmap({ P2: 'F-NOTE-01' })), [
    'F-NOTE-01: index says P1, roadmap says P2',
  ]);
});

test('rejects a feature missing from the roadmap', () => {
  assert.deepEqual(errorsFor([one], ''), ['F-NOTE-01: index says P1, roadmap says nothing']);
});

test('rejects a roadmap code that is not in the index', () => {
  assert.deepEqual(errorsFor([one], roadmap({ P1: 'F-NOTE-01, F-NOTE-09' })), [
    'docs/02-lo-trinh.md: unknown feature F-NOTE-09',
  ]);
});

test('rejects a code listed in two phases', () => {
  const errors = errorsFor([one], roadmap({ P1: 'F-NOTE-01', P2: 'F-NOTE-01' }));
  assert.ok(errors.includes('F-NOTE-01: listed in both P1 and P2'));
});

test('codes mentioned by other tables are not definitions', () => {
  const other = '| Bản mẫu | Bản thật |\n| --- | --- |\n| F-NOTE-01 | F-CAP-01 |\n';
  const result = checkFeatures(`${table(one)}\n${other}`, plan);
  assert.deepEqual(result.errors, []);
  assert.deepEqual([...result.features.keys()], ['F-NOTE-01']);
});

test('accepts a retired feature that left the roadmap', () => {
  const retired = row('F-NOTE-02', card(2), 'Old', 'đã bỏ');
  const result = checkFeatures(table(one, retired), plan);
  assert.deepEqual(result.errors, []);
  assert.ok(result.features.has('F-NOTE-02'));
});

test('rejects a retired feature that is still in the roadmap', () => {
  const retired = row('F-NOTE-02', card(2), 'Old', 'đã bỏ');
  assert.deepEqual(errorsFor([one, retired], roadmap({ P1: 'F-NOTE-01, F-NOTE-02' })), [
    'F-NOTE-02: retired, but still in the roadmap',
  ]);
});

test('reads files with Windows line endings', () => {
  const crlf = (text) => text.replaceAll('\n', '\r\n');
  const result = checkFeatures(crlf(table(one)), crlf(plan));
  assert.deepEqual(result.errors, []);
  assert.deepEqual([...result.features], [['F-NOTE-01', 'P1']]);
});
