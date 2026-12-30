//! Which processes belong to a measured app, and what they use.

#[cfg(any(windows, test))]
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::ffi::OsStr;

use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};

/// What is needed to decide whether a process belongs to the app.
#[derive(Clone, Copy)]
pub struct Node {
    pub pid: u32,
    pub parent: Option<u32>,
    /// Seconds since the epoch.
    pub start: u64,
    /// Its command line names the webview profile of this measurement.
    pub marked: bool,
}

/// `root`, the marked processes, and everything those started.
///
/// The marker finds WebView2 processes whose parent is not the app. A parent id
/// is only believed if that process is not younger than its child: Windows
/// reuses ids, and keeps the id of a parent that has exited.
pub fn select_tree(nodes: &[Node], root: u32) -> BTreeSet<u32> {
    let mut tree: BTreeSet<u32> = nodes
        .iter()
        .filter(|n| n.marked || n.pid == root)
        .map(|n| n.pid)
        .collect();
    loop {
        let children: Vec<u32> = nodes
            .iter()
            .filter(|n| !tree.contains(&n.pid))
            .filter(|n| {
                nodes
                    .iter()
                    .any(|p| Some(p.pid) == n.parent && tree.contains(&p.pid) && p.start <= n.start)
            })
            .map(|n| n.pid)
            .collect();
        if children.is_empty() {
            return tree;
        }
        tree.extend(children);
    }
}

/// One process of the app at one moment. `None` means it could not be read.
#[derive(Clone, Debug)]
pub struct Member {
    pub pid: u32,
    pub start: u64,
    pub name: String,
    /// Windows: private bytes. Linux: PSS.
    pub own_bytes: Option<u64>,
    pub rss_bytes: Option<u64>,
    /// CPU time since the process started.
    pub cpu_ms: u64,
}

pub fn new_system() -> Result<System, String> {
    System::new().map_err(|e| e.to_string())
}

fn refresh(system: &mut System) {
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_memory()
            .with_cpu()
            .with_cmd(UpdateKind::OnlyIfNotSet)
            .without_tasks(),
    );
}

/// The processes of the app started as `root`.
pub fn sample(system: &mut System, root: u32, marker: &str) -> Vec<Member> {
    refresh(system);
    let nodes: Vec<Node> = system
        .processes()
        .values()
        // Linux lists threads too, which would count the same memory again.
        .filter(|p| p.thread_kind().is_none())
        // A zombie holds no memory and cannot be killed.
        .filter(|p| p.status() != ProcessStatus::Zombie)
        .map(|p| Node {
            pid: p.pid().as_u32(),
            parent: p.parent().map(Pid::as_u32),
            start: p.start_time(),
            marked: p.cmd().iter().any(|arg| contains(arg, marker)),
        })
        .collect();
    select_tree(&nodes, root)
        .into_iter()
        .filter_map(|pid| {
            let process = system.process(Pid::from_u32(pid))?;
            let (own_bytes, rss_bytes) = memory_of(process)?;
            Some(Member {
                pid,
                start: process.start_time(),
                name: process.name().to_string_lossy().into_owned(),
                own_bytes,
                rss_bytes,
                cpu_ms: process.accumulated_cpu_time(),
            })
        })
        .collect()
}

fn contains(arg: &OsStr, marker: &str) -> bool {
    arg.to_string_lossy().contains(marker)
}

/// Own and resident memory, or `None` if the process has exited meanwhile.
#[cfg(target_os = "linux")]
fn memory_of(process: &sysinfo::Process) -> Option<(Option<u64>, Option<u64>)> {
    let path = format!("/proc/{}/smaps_rollup", process.pid().as_u32());
    match std::fs::read_to_string(path) {
        Ok(text) => Some(parse_smaps_rollup(&text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => Some((None, None)),
    }
}

/// Elsewhere sysinfo's figures are used; on Windows `virtual_memory` is the
/// private bytes (`PrivateUsage`). Zero means the process could not be opened.
#[cfg(not(target_os = "linux"))]
fn memory_of(process: &sysinfo::Process) -> Option<(Option<u64>, Option<u64>)> {
    let read = |bytes: u64| (bytes > 0).then_some(bytes);
    Some((read(process.virtual_memory()), read(process.memory())))
}

/// PSS and RSS in bytes, from the text of `/proc/<pid>/smaps_rollup`.
#[cfg(any(target_os = "linux", test))]
fn parse_smaps_rollup(text: &str) -> (Option<u64>, Option<u64>) {
    let field = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name))?;
        let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
        Some(kib * 1024)
    };
    (field("Pss:"), field("Rss:"))
}

/// The private working set of every process, in bytes by process id: the memory
/// Task Manager shows. sysinfo lacks it and `unsafe` is not allowed here, so
/// PowerShell reads it from the performance counters.
#[cfg(windows)]
pub fn private_working_sets() -> Result<BTreeMap<u32, u64>, String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const TIMEOUT: Duration = Duration::from_secs(60);
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const QUERY: &str = "$ErrorActionPreference = 'Stop'; \
        Get-CimInstance Win32_PerfRawData_PerfProc_Process | \
        ForEach-Object { '{0},{1}' -f $_.IDProcess, $_.WorkingSetPrivate }";

    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let shell = std::path::Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-Command", QUERY])
        // Started from PowerShell 7, this one would look for its modules there and fail.
        .env_remove("PSModulePath")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("không chạy được PowerShell: {}", e.kind()))?;
    let pipe = child.stdout.take();
    // Read while waiting, or a full pipe would stall PowerShell.
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.map(|mut pipe| pipe.read_to_end(&mut bytes));
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < TIMEOUT => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "PowerShell không trả lời sau {} giây",
                    TIMEOUT.as_secs()
                ));
            }
        }
    };
    if !status.success() {
        return Err(format!("PowerShell báo lỗi ({status})"));
    }
    let text = reader
        .join()
        .map_err(|_| "không đọc được kết quả của PowerShell".to_string())?;
    parse_working_sets(&text)
}

#[cfg(not(windows))]
pub fn private_working_sets() -> Result<std::collections::BTreeMap<u32, u64>, String> {
    Err("chỉ đo được trên Windows".to_string())
}

/// Reads lines of `<process id>,<bytes>`; anything else is skipped.
#[cfg(any(windows, test))]
fn parse_working_sets(text: &str) -> Result<BTreeMap<u32, u64>, String> {
    let sizes: BTreeMap<u32, u64> = text
        .lines()
        .filter_map(|line| {
            let (pid, bytes) = line.trim().split_once(',')?;
            Some((pid.parse().ok()?, bytes.parse().ok()?))
        })
        .collect();
    if sizes.is_empty() {
        return Err("PowerShell không trả về số nào".to_string());
    }
    Ok(sizes)
}

/// Kills those of `members` that are still running, and returns how many were.
/// A process is only killed if its start time still matches, never by id alone.
pub fn kill_survivors(system: &mut System, members: &[Member]) -> usize {
    refresh(system);
    let mut alive = 0;
    for member in members {
        if let Some(process) = system.process(Pid::from_u32(member.pid))
            && process.start_time() == member.start
            && process.status() != ProcessStatus::Zombie
        {
            alive += 1;
            process.kill();
        }
    }
    alive
}

/// Like [`kill_survivors`], but only counts.
pub fn count_running(system: &mut System, members: &[Member]) -> usize {
    refresh(system);
    members
        .iter()
        .filter(|m| {
            system
                .process(Pid::from_u32(m.pid))
                .is_some_and(|p| p.start_time() == m.start && p.status() != ProcessStatus::Zombie)
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(pid: u32, parent: u32, start: u64, marked: bool) -> Node {
        Node {
            pid,
            parent: Some(parent),
            start,
            marked,
        }
    }

    #[test]
    fn the_tree_holds_descendants_in_any_order() {
        let nodes = [
            node(30, 20, 12, false),
            node(20, 10, 11, false),
            node(10, 1, 10, false),
            node(40, 1, 10, false),
        ];
        assert_eq!(select_tree(&nodes, 10), BTreeSet::from([10, 20, 30]));
    }

    #[test]
    fn a_marked_process_belongs_even_without_a_known_parent() {
        // A WebView2 browser whose parent is gone, with its renderer; and the
        // browser of some other app.
        let nodes = [
            node(10, 1, 10, false),
            node(50, 999, 11, true),
            node(51, 50, 12, false),
            node(60, 2, 11, false),
        ];
        assert_eq!(select_tree(&nodes, 10), BTreeSet::from([10, 50, 51]));
    }

    #[test]
    fn a_reused_parent_id_does_not_adopt_an_older_process() {
        let nodes = [node(10, 1, 100, false), node(20, 10, 99, false)];
        assert_eq!(select_tree(&nodes, 10), BTreeSet::from([10]));
    }

    #[test]
    fn working_sets_are_read_from_the_query_output() {
        let text = "0,8192\r\nWARNING: something\r\n1234,1048576\r\n5,\r\n";
        assert_eq!(
            parse_working_sets(text),
            Ok(BTreeMap::from([(0, 8192), (1234, 1_048_576)]))
        );
        assert!(parse_working_sets("Access denied\r\n").is_err());
    }

    #[test]
    fn pss_and_rss_are_read_from_smaps_rollup() {
        let text = "00400000-ffff ---p 0 00:00 0 [rollup]\nRss:    2048 kB\nPss:     1024 kB\nPss_Anon:  1 kB\n";
        assert_eq!(
            parse_smaps_rollup(text),
            (Some(1024 * 1024), Some(2048 * 1024))
        );
        assert_eq!(parse_smaps_rollup(""), (None, None));
    }
}
