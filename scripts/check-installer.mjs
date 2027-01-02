// Installs, runs and uninstalls Fudy for real, to check F-REL-01, F-SYS-01/A1, F-DATA-01/A1 and
// F-DATA-01/A4, and that a damaged database is left as it is. It deletes Fudy's data, so it only
// runs in CI, and refuses to start if anything of Fudy is already there.
// Usage: node scripts/check-installer.mjs <path to the setup.exe>
import { spawn } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { join, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { setTimeout as sleep } from 'node:timers/promises';

const SIZE_LIMIT = 20_000_000; // NFR-08
const TIMEOUT = 300_000; // The first install may download WebView2.
const APP = 'fudy-desktop.exe';
const UNINSTALL_KEY = String.raw`Software\Microsoft\Windows\CurrentVersion\Uninstall\Fudy`;
const WEBVIEW_CLIENT = String.raw`Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`;
const MARKER = 'written by check-installer';
const SETTING = 'check-installer';
// The SID of Everyone, whose name depends on the language of Windows.
const EVERYONE = '*S-1-1-0';
// A lone surrogate, which is not valid Unicode. Node cannot pass one, PowerShell can.
const BAD_ARGUMENT = '([string][char]0xD800)';

function expect(condition, message) {
  if (!condition) throw new Error(typeof message === 'function' ? message() : message);
}

// Runs a program to its end. `verbatim` is for NSIS's `_?=`, which must not be quoted.
function run(file, args, { verbatim = false, timeout = TIMEOUT } = {}) {
  return new Promise((done, fail) => {
    const child = spawn(file, args, {
      // PowerShell waits for the end of an open standard input.
      stdio: ['ignore', 'pipe', 'pipe'],
      windowsVerbatimArguments: verbatim,
      argv0: verbatim ? `"${file}"` : undefined,
    });
    let stdout = '';
    child.stdout.on('data', (chunk) => (stdout += chunk));
    child.stderr.resume();
    const timer = setTimeout(() => {
      child.kill();
      fail(new Error(`${file} did not finish within ${timeout / 1000} s`));
    }, timeout);
    child.on('error', (error) => {
      clearTimeout(timer);
      fail(error);
    });
    child.on('close', (code) => {
      clearTimeout(timer);
      done({ pid: child.pid, code, stdout });
    });
  });
}

async function waitFor(what, isDone, timeout = 60_000) {
  const end = Date.now() + timeout;
  while (!(await isDone())) {
    expect(Date.now() < end, `timed out waiting for ${what}`);
    await sleep(500);
  }
}

// The output of `reg query`, or null when the key or value does not exist.
async function query(...args) {
  const { code, stdout } = await run('reg.exe', ['query', ...args]);
  expect(code === 0 || code === 1, `reg query ${args.join(' ')} exited with ${code}`);
  return code === 0 ? stdout : null;
}

async function appPids() {
  const args = ['/FI', `IMAGENAME eq ${APP}`, '/FO', 'CSV', '/NH'];
  const { code, stdout } = await run('tasklist.exe', args);
  expect(code === 0, `tasklist exited with ${code}`);
  return [...stdout.matchAll(/^"[^"]*","(\d+)"/gm)].map((match) => Number(match[1]));
}

const isAppRunning = async () => (await appPids()).length > 0;

async function powershell(command) {
  // Without this, a failed command still exits with 0.
  const strict = `$ErrorActionPreference = 'Stop'; ${command}`;
  const { code, stdout } = await run('powershell.exe', ['-NoProfile', '-Command', strict]);
  expect(code === 0, `PowerShell exited with ${code}: ${command}`);
  return stdout.trim();
}

// Only while the app is closed: it is the one writer of its database (ADR 0002).
function withDatabase(file, use) {
  const database = new DatabaseSync(file);
  try {
    return use(database);
  } finally {
    database.close();
  }
}

async function icacls(...args) {
  const { code, stdout } = await run('icacls.exe', args);
  expect(code === 0, `icacls ${args.join(' ')} exited with ${code}: ${stdout}`);
}

async function hasChildProcess(pid) {
  const children = `Get-CimInstance Win32_Process -Filter 'ParentProcessId=${pid}'`;
  return (await powershell(`@(${children}).Count`)) !== '0';
}

// PowerShell also ends a single-quoted string at a typographic quote.
const quoted = (text) => `'${text.replace(/['\u2018-\u201b]/g, '$&$&')}'`;

// Makes `$user32` in a PowerShell command.
const ADD_USER32 = (() => {
  const imports = [
    'public static extern IntPtr FindWindowW(string className, string title);',
    'public static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string className, string title);',
    'public static extern bool IsWindowVisible(IntPtr window);',
    'public static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);',
    'public static extern IntPtr SendMessageTimeoutW(IntPtr window, uint message, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out IntPtr result);',
  ].map((method) => `[DllImport("user32.dll", CharSet = CharSet.Unicode)] ${method}`);
  return `$user32 = Add-Type -Name User32 -Namespace Check -PassThru -MemberDefinition '${imports.join(' ')}'`;
})();

// Sets `$owner` to the process id that owns the visible window of that title, or to 0 when there
// is none. Not MainWindowTitle: the single-instance plugin keeps a technical window that counts
// as visible.
const findOwner = (title) =>
  [
    // A plain $null would reach the function as an empty class name, which matches nothing.
    `$window = $user32::FindWindowW([NullString]::Value, ${quoted(title)})`,
    '$owner = [uint32]0',
    'if ($user32::IsWindowVisible($window)) { $null = $user32::GetWindowThreadProcessId($window, [ref]$owner) }',
  ].join('; ');

async function visibleWindowOwner(title) {
  return Number(await powershell([ADD_USER32, findOwner(title), '$owner'].join('; ')));
}

// Asks Windows, as the installer does: the environment variables may point elsewhere.
async function knownFolder(name) {
  const path = await powershell(`[Environment]::GetFolderPath('${name}')`);
  expect(path, `Windows does not know the folder ${name}`);
  return path;
}

function expectNoElevation(path) {
  expect(
    /requestedExecutionLevel\s+level\s*=\s*["']asInvoker["']/.test(readFileSync(path, 'latin1')),
    `${path} does not run asInvoker, so it may ask for administrator rights`,
  );
}

async function main(argument) {
  expect(process.platform === 'win32', 'this check only runs on Windows');
  expect(process.env.CI === 'true', 'this check deletes data, so it only runs in CI');
  expect(argument, 'usage: node scripts/check-installer.mjs <path to the setup.exe>');
  const installer = resolve(argument);
  expect(existsSync(installer), `no installer at ${installer}`);

  const roaming = await knownFolder('ApplicationData');
  const local = await knownFolder('LocalApplicationData');
  const dataDir = join(roaming, 'Fudy');
  const installDir = join(local, 'Fudy');
  const databaseFile = join(dataDir, 'fudy.db');
  const marker = join(dataDir, 'assets', 'image');
  const app = join(installDir, APP);
  const uninstaller = join(installDir, 'uninstall.exe');

  // Safety: this script deletes data, so it must never meet anyone's real Fudy. The folders
  // named after the identifier are deleted by /DELETEAPPDATA too, and a silent install or
  // uninstall closes a running app.
  const mustBeAbsent = [
    dataDir,
    installDir,
    join(roaming, 'app.fudy.desktop'),
    join(local, 'app.fudy.desktop'),
  ];
  for (const path of mustBeAbsent) {
    expect(!existsSync(path), `refusing to run: ${path} already exists`);
  }
  expect(
    (await query(`HKCU\\${UNINSTALL_KEY}`)) === null,
    `refusing to run: HKCU\\${UNINSTALL_KEY} already exists`,
  );
  expect(!(await isAppRunning()), `refusing to run: ${APP} is running`);

  const isUninstalled = async () =>
    !existsSync(app) && (await query(`HKCU\\${UNINSTALL_KEY}`)) === null;

  async function install() {
    const { code } = await run(installer, ['/S']);
    expect(code === 0, `the installer exited with ${code}`);
    expect(existsSync(app), `${app} is missing after installing`);
    expect(existsSync(uninstaller), `${uninstaller} is missing after installing`);
    expect(await query(`HKCU\\${UNINSTALL_KEY}`), 'no uninstall entry in HKCU');
  }

  // The usual way: uninstall.exe copies itself to a temporary folder, starts the copy and
  // returns at once. The copy is its child process, and it has only finished (hooks
  // included) once that child is gone.
  async function uninstallAsUser(...flags) {
    const { pid, code } = await run(uninstaller, ['/S', ...flags]);
    expect(code === 0, `the uninstaller exited with ${code}`);
    await waitFor('the uninstaller to finish', async () => !(await hasChildProcess(pid)));
    await waitFor('the app and its uninstall entry to go', isUninstalled);
    await waitFor(`${installDir} to go`, () => !existsSync(installDir));
  }

  // `_?=` makes the uninstaller run where it is, so that its end can be awaited. It then
  // cannot delete itself.
  async function uninstallInPlace(...flags) {
    const args = ['/S', ...flags, `_?=${installDir}`];
    const { code } = await run(uninstaller, args, { verbatim: true });
    expect(code === 0, `the uninstaller exited with ${code}`);
    expect(await isUninstalled(), 'the app or its uninstall entry is still there');
    rmSync(installDir, { recursive: true, force: true });
  }

  // The app must be closed.
  function expectData(when) {
    for (const file of [marker, databaseFile]) {
      expect(existsSync(file), `${file} is gone ${when}`);
    }
    expect(readFileSync(marker, 'utf8') === MARKER, `${marker} changed ${when}`);
    withDatabase(databaseFile, (database) => {
      const row = database.prepare('SELECT value FROM settings WHERE key = ?').get(SETTING);
      expect(row?.value === MARKER, `the row in ${databaseFile} is gone ${when}`);
      const { integrity_check: integrity } = database.prepare('PRAGMA integrity_check').get();
      expect(integrity === 'ok', `${databaseFile} is damaged ${when}: ${integrity}`);
    });
  }

  const log = join(dataDir, 'logs', 'fudy.log');
  const expectNoLog = () =>
    expect(!existsSync(log), () => `the app logged an error:\n${readFileSync(log, 'utf8')}`);

  const startWithBadArgument = () =>
    `$app = Start-Process -FilePath ${quoted(app)} -ArgumentList ${BAD_ARGUMENT} -PassThru`;

  async function firstStartWithBadArgument() {
    // Without reading it back, this would also pass if the argument got lost on the way.
    const arrived = `(Get-CimInstance Win32_Process -Filter "ProcessId=$($app.Id)").CommandLine.Contains(${BAD_ARGUMENT})`;
    const pid = Number(
      await powershell(
        `${startWithBadArgument()}; if (-not ${arrived}) { $app.Kill(); throw 'the argument got lost' }; $app.Id`,
      ),
    );
    try {
      await sleep(5000);
      expect((await appPids()).includes(pid), 'the app exited early');
      expectNoLog();
    } finally {
      // Gone already when it exited by itself.
      if ((await appPids()).includes(pid)) process.kill(pid);
    }
    await waitFor('the app to close', async () => !(await isAppRunning()));
  }

  let running;

  // A second start must hand over to the running app and leave it as the only process.
  async function expectHandOver(startSecond) {
    const code = await startSecond();
    expect(code === 0, `the second start exited with ${code}`);
    const pids = await appPids();
    expect(
      pids.length === 1 && pids[0] === running.pid,
      `expected only process ${running.pid}, found ${pids.join(', ') || 'none'}`,
    );
  }

  const startPlain = async () => (await run(app, [], { timeout: 30_000 })).code;

  // Reading the handle at once is what makes PowerShell know the exit code later.
  const startBad = async () =>
    Number(
      await powershell(
        `${startWithBadArgument()}; $null = $app.Handle; ` +
          `if (-not $app.WaitForExit(30000)) { $app.Kill(); throw 'the second start did not exit' }; ` +
          '$app.ExitCode',
      ),
    );

  async function startApp() {
    running = spawn(app, [], { stdio: 'ignore' });
    let failure;
    running.on('error', (error) => (failure = error));
    await sleep(5000);
    expect(!failure, `the app did not start: ${failure?.message}`);
    expect(running.exitCode === null, `the app exited early with ${running.exitCode}`);
    // A failed start waits behind a message, so only the log tells it from a good one.
    expectNoLog();
  }

  const appToClose = () =>
    waitFor('the app to close', () => running.exitCode !== null || running.signalCode !== null);

  const texts = JSON.parse(
    readFileSync(new URL('../apps/desktop/locales/vi.json', import.meta.url), 'utf8'),
  );

  async function openAbout() {
    await expectHandOver(startPlain);
    await waitFor('the About window of the running app', async () => {
      expectNoLog();
      return (await visibleWindowOwner(texts['about.title'])) === running.pid;
    });
  }

  // Opens About in the running app and, while it loads, asks that app to end the way Windows and
  // the installer do. One command, because PowerShell takes too long to start.
  async function endSessionWhileAboutLoads(delay) {
    const command = [
      ADD_USER32,
      `Start-Process -FilePath ${quoted(app)}`,
      '$end = (Get-Date).AddSeconds(60)',
      `while ($true) { ${findOwner(texts['about.title'])}; ` +
        `if ($owner -eq ${running.pid}) { break }; ` +
        `if ((Get-Date) -gt $end) { throw 'About did not show' }; ` +
        'Start-Sleep -Milliseconds 10 }',
      `Start-Sleep -Milliseconds ${delay}`,
      // The window of tao that hears of the end of the session.
      '$target = [IntPtr]::Zero',
      'do { $target = $user32::FindWindowExW([IntPtr]::Zero, $target, ' +
        `'Tao Thread Event Target', [NullString]::Value); ` +
        `if ($target -eq [IntPtr]::Zero) { throw 'the app has no event loop window' }; ` +
        '$owner = [uint32]0; $null = $user32::GetWindowThreadProcessId($target, [ref]$owner) ' +
        `} until ($owner -eq ${running.pid})`,
      '$result = [IntPtr]::Zero',
      // WM_QUERYENDSESSION, then WM_ENDSESSION, both with ENDSESSION_CLOSEAPP. The app exits
      // while it handles the second, so that one has no result.
      '$null = $user32::SendMessageTimeoutW($target, 0x11, [IntPtr]0, [IntPtr]1, 0, 10000, [ref]$result)',
      '$null = $user32::SendMessageTimeoutW($target, 0x16, [IntPtr]1, [IntPtr]1, 0, 10000, [ref]$result)',
    ];
    await powershell(command.join('; '));
  }

  // F-DATA-01/A1
  async function startWhereNothingMayBeWritten() {
    const probe = join(installDir, 'probe');
    // Specific rights only: the simple `W` would also deny reading the program.
    await icacls(installDir, '/deny', `${EVERYONE}:(OI)(CI)(WD,AD,WEA,WA)`);
    try {
      let refused = false;
      try {
        writeFileSync(probe, MARKER);
      } catch {
        refused = true;
      }
      expect(refused, `${installDir} can still be written`);
      await startApp();
      await openAbout();
      running.kill();
      await appToClose();
    } finally {
      await icacls(installDir, '/remove:d', EVERYONE);
    }
  }

  // Starts Fudy on a database that it must refuse, and leave as it is. The real one is moved
  // aside meanwhile.
  async function expectRefusal(writeDatabase, failure, code) {
    expect(!(await isAppRunning()), `${APP} is still running`);
    const files = [databaseFile, `${databaseFile}-wal`, `${databaseFile}-shm`];
    const real = files.filter((file) => existsSync(file));
    for (const file of real) renameSync(file, `${file}.aside`);
    try {
      writeDatabase();
      const before = readFileSync(databaseFile);
      running = spawn(app, [], { stdio: 'ignore' });
      let startFailure;
      running.on('error', (error) => (startFailure = error));
      await waitFor(`the message of ${failure}`, async () => {
        expect(!startFailure, () => `the app did not start: ${startFailure.message}`);
        expect(running.exitCode === null, `the app exited with ${running.exitCode}`);
        return (await visibleWindowOwner(texts['startup.title'])) === running.pid;
      });
      const logged = readFileSync(log, 'utf8');
      for (const expected of [failure, code]) {
        expect(logged.includes(expected), `the log lacks ${expected}:\n${logged}`);
      }
      running.kill();
      await appToClose();
      expect(readFileSync(databaseFile).equals(before), `${databaseFile} was changed`);
    } finally {
      // The files cannot move while the app holds them.
      if (await isAppRunning()) {
        running.kill();
        await appToClose();
      }
      rmSync(log, { force: true });
      for (const file of files) rmSync(file, { force: true });
      for (const file of real) renameSync(`${file}.aside`, file);
    }
  }

  const step = (text) => console.log(`- ${text}`);
  try {
    step('size and execution level');
    const { size } = statSync(installer);
    expect(size < SIZE_LIMIT, `the installer is ${size} bytes, the limit is ${SIZE_LIMIT}`);
    expectNoElevation(installer);

    step('silent install for the current user, with WebView2');
    await install();
    expectNoElevation(uninstaller);
    for (const view of ['/reg:64', '/reg:32']) {
      expect(
        (await query(`HKLM\\${UNINSTALL_KEY}`, view)) === null,
        `found an uninstall entry in HKLM (${view})`,
      );
    }
    const webview = [
      `HKLM\\SOFTWARE\\WOW6432Node\\${WEBVIEW_CLIENT}`,
      `HKCU\\SOFTWARE\\${WEBVIEW_CLIENT}`,
    ];
    const versions = await Promise.all(webview.map((key) => query(key, '/v', 'pv')));
    expect(
      versions.some((output) => {
        const version = output?.match(/\bpv\s+REG_SZ\s+(\S+)/)?.[1];
        return version && version !== '0.0.0.0';
      }),
      'WebView2 is missing after installing',
    );

    step('a first start takes an argument that is not valid Unicode (F-SYS-01/A1)');
    await firstStartWithBadArgument();
    expect(existsSync(databaseFile), `the app did not create ${databaseFile}`);
    withDatabase(databaseFile, (database) => {
      database.prepare('INSERT INTO settings (key, value) VALUES (?, ?)').run(SETTING, MARKER);
    });

    step('the app starts and keeps running');
    await startApp();

    step('opening Fudy again shows About in the running app (F-SYS-01/A1)');
    expect(
      (await visibleWindowOwner(texts['about.title'])) === 0,
      'About is open before the second start',
    );
    await openAbout();

    step('a second start takes an argument that is not valid Unicode (F-SYS-01/A1)');
    await expectHandOver(startBad);
    expectNoLog();

    step('asked to close while About is loading, the app closes its data first (FUDY-68)');
    // About is open already, so start over each time.
    running.kill();
    await appToClose();
    const sqliteLog = `${databaseFile}-wal`;
    for (const delay of [0, 100, 300]) {
      await startApp();
      expect(existsSync(sqliteLog), `${sqliteLog} is missing while the app runs`);
      await endSessionWhileAboutLoads(delay);
      await appToClose();
      // The second Fudy too, or the next start would hand over to it.
      await waitFor('every Fudy to close', async () => !(await isAppRunning()));
      expect(running.exitCode === 0, `the app exited with ${running.exitCode}`);
      expectNoLog();
      expect(!existsSync(sqliteLog), `the app left ${sqliteLog} behind`);
    }

    step('the app runs where it may not write to its own folder (F-DATA-01/A1)');
    await startWhereNothingMayBeWritten();

    step('data of a newer version is explained and left as it is (F-DATA-01/A4)');
    await expectRefusal(
      () => withDatabase(databaseFile, (database) => database.exec('PRAGMA user_version = 99')),
      'startup.dataTooNew',
      'store.too_new',
    );

    step('a damaged database is explained and left as it is');
    await expectRefusal(
      () => writeFileSync(databaseFile, 'not a database '.repeat(1000)),
      'startup.dataDamaged',
      'store.corrupt',
    );

    await startApp();

    step('uninstalling while the app runs keeps the data');
    mkdirSync(join(dataDir, 'assets'), { recursive: true });
    writeFileSync(marker, MARKER);
    // So that the uninstaller meets an open window, which may still be loading.
    await openAbout();
    await uninstallAsUser();
    await appToClose();
    expectNoLog();
    expectData('after uninstalling');

    step('reinstalling keeps the data (F-REL-01/A2)');
    await install();
    expectData('after reinstalling');

    step('installing over the running app keeps the data');
    await startApp();
    await install();
    await appToClose();
    expectNoLog();
    expectData('after installing over the running app');

    step('an update never deletes the data');
    await uninstallInPlace('/UPDATE', '/DELETEAPPDATA');
    expectData('after an update');

    step('the data is deleted on request');
    await install();
    await uninstallAsUser('/DELETEAPPDATA');
    expect(!existsSync(dataDir), `${dataDir} is still there after asking to delete it`);
  } finally {
    running?.kill();
  }
}

try {
  await main(process.argv[2]);
  console.log('The installer passed.');
} catch (error) {
  console.error(`check-installer: ${error.message}`);
  process.exitCode = 1;
}
