// Installs, runs and uninstalls Fudy for real, to check F-REL-01 and F-SYS-01/A1. It deletes
// Fudy's data, so it only runs in CI, and refuses to start if anything of Fudy is already there.
// Usage: node scripts/check-installer.mjs <path to the setup.exe>
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

const SIZE_LIMIT = 20_000_000; // NFR-08
const TIMEOUT = 300_000; // The first install may download WebView2.
const APP = 'fudy-desktop.exe';
const UNINSTALL_KEY = String.raw`Software\Microsoft\Windows\CurrentVersion\Uninstall\Fudy`;
const WEBVIEW_CLIENT = String.raw`Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`;
const MARKER = 'written by check-installer';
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

async function hasChildProcess(pid) {
  const children = `Get-CimInstance Win32_Process -Filter 'ParentProcessId=${pid}'`;
  return (await powershell(`@(${children}).Count`)) !== '0';
}

// PowerShell also ends a single-quoted string at a typographic quote.
const quoted = (text) => `'${text.replace(/['\u2018-\u201b]/g, '$&$&')}'`;

// The process id that owns the visible window of that title, or 0 when there is none. Not
// MainWindowTitle: the single-instance plugin keeps a technical window that counts as visible.
async function visibleWindowOwner(title) {
  const imports = [
    'public static extern IntPtr FindWindowW(string className, string title);',
    'public static extern bool IsWindowVisible(IntPtr window);',
    'public static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);',
  ].map((method) => `[DllImport("user32.dll", CharSet = CharSet.Unicode)] ${method}`);
  const command = [
    `$user32 = Add-Type -Name User32 -Namespace Check -PassThru -MemberDefinition '${imports.join(' ')}'`,
    // A plain $null would reach the function as an empty class name, which matches nothing.
    `$window = $user32::FindWindowW([NullString]::Value, ${quoted(title)})`,
    '$owner = [uint32]0',
    'if ($user32::IsWindowVisible($window)) { $null = $user32::GetWindowThreadProcessId($window, [ref]$owner) }',
    '$owner',
  ];
  return Number(await powershell(command.join('; ')));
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
  const dataFiles = [join(dataDir, 'fudy.db'), join(dataDir, 'assets', 'image')];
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

  function expectData(when) {
    for (const file of dataFiles) {
      expect(existsSync(file), `${file} is gone ${when}`);
      expect(readFileSync(file, 'utf8') === MARKER, `${file} changed ${when}`);
    }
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

    step('the app starts and keeps running');
    await startApp();

    step('opening Fudy again shows About in the running app (F-SYS-01/A1)');
    const { 'about.title': aboutTitle } = JSON.parse(
      readFileSync(new URL('../apps/desktop/locales/vi.json', import.meta.url), 'utf8'),
    );
    expect((await visibleWindowOwner(aboutTitle)) === 0, 'About is open before the second start');
    await expectHandOver(startPlain);
    await waitFor('the About window of the running app', async () => {
      expectNoLog();
      return (await visibleWindowOwner(aboutTitle)) === running.pid;
    });

    step('a second start takes an argument that is not valid Unicode (F-SYS-01/A1)');
    await expectHandOver(startBad);
    expectNoLog();

    // Asked to close while About is still loading, tao 0.38.1 logs a panic before it exits (FUDY-68).
    running.kill();
    await appToClose();
    await startApp();

    step('uninstalling while the app runs keeps the data');
    mkdirSync(join(dataDir, 'assets'), { recursive: true });
    for (const file of dataFiles) writeFileSync(file, MARKER);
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
