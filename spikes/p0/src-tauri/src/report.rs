//! What a measurement found: the numbers, their statistics and the two reports.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::procs::Member;

pub const SCHEMA_VERSION: u32 = 2;
const MIB: f64 = 1024.0 * 1024.0;

/// A figure, or why there is none. Never zero in place of unknown.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Metric {
    Value(f64),
    Missing { unmeasured: String },
}

impl Metric {
    pub fn missing(reason: impl Into<String>) -> Self {
        Self::Missing {
            unmeasured: reason.into(),
        }
    }

    pub fn value(&self) -> Option<f64> {
        match self {
            Self::Value(value) => Some(*value),
            Self::Missing { .. } => None,
        }
    }
}

/// Why the memory and CPU of `members` cannot be summed, if they cannot: a sum
/// that leaves part of the app out would look better than the truth.
fn incomplete(members: &[Member], os: &str) -> Option<String> {
    let helper = match os {
        "windows" => "msedgewebview2",
        "linux" => "WebKitWeb",
        // WKWebView's processes are started by the system, not by the app.
        _ => return Some(format!("chưa đo được trên {os}")),
    };
    if !members.iter().any(|m| m.name.starts_with(helper)) {
        return Some(format!(
            "không thấy tiến trình {helper} trong cây tiến trình"
        ));
    }
    let unreadable = members.iter().find(|m| m.own_bytes.is_none())?;
    Some(format!(
        "không đọc được bộ nhớ của tiến trình {}",
        unreadable.name
    ))
}

/// Own memory of the whole app and the sum of its resident sizes, in MB.
pub fn memory(members: &[Member], os: &str) -> (Metric, Metric) {
    if let Some(reason) = incomplete(members, os) {
        return (Metric::missing(&reason), Metric::missing(reason));
    }
    let sum = |pick: fn(&Member) -> Option<u64>| {
        members.iter().map(pick).sum::<Option<u64>>().map_or_else(
            || Metric::missing("không đọc được"),
            |bytes| Metric::Value(bytes as f64 / MIB),
        )
    };
    (sum(|m| m.own_bytes), sum(|m| m.rss_bytes))
}

/// Sum of the private working sets of `members`, in MB.
pub fn private_working_set(members: &[Member], os: &str, sizes: &BTreeMap<u32, u64>) -> Metric {
    if let Some(reason) = incomplete(members, os) {
        return Metric::missing(reason);
    }
    let mut bytes = 0;
    for member in members {
        let Some(size) = sizes.get(&member.pid) else {
            return Metric::missing(format!(
                "Windows không trả private working set của tiến trình {}",
                member.name
            ));
        };
        bytes += size;
    }
    Metric::Value(bytes as f64 / MIB)
}

/// The step in which the system counts CPU time, in milliseconds.
pub fn cpu_tick_ms(os: &str) -> f64 {
    if os == "windows" { 15.6 } else { 10.0 }
}

/// CPU used between two samples, in percent of ONE core, and how many processes
/// exited in between (their last bit of CPU time is lost).
pub fn cpu_percent(before: &[Member], after: &[Member], wall_ms: f64, os: &str) -> (Metric, usize) {
    let same = |a: &Member, b: &Member| a.pid == b.pid && a.start == b.start;
    let exited = before
        .iter()
        .filter(|b| !after.iter().any(|a| same(a, b)))
        .count();
    if let Some(reason) = incomplete(before, os).or_else(|| incomplete(after, os)) {
        return (Metric::missing(reason), exited);
    }
    if wall_ms <= 0.0 {
        return (Metric::missing("khoảng đo bằng không"), exited);
    }
    let used: u64 = after
        .iter()
        .map(|a| {
            let earlier = before.iter().find(|b| same(a, b)).map_or(0, |b| b.cpu_ms);
            a.cpu_ms.saturating_sub(earlier)
        })
        .sum();
    (Metric::Value(used as f64 / wall_ms * 100.0), exited)
}

/// One start of the app.
#[derive(Clone, Debug, Serialize)]
pub struct Run {
    pub approach: &'static str,
    pub notes: u32,
    pub round: u32,
    /// Why the run did not complete.
    pub failure: Option<String>,
    /// From just before the process is created until the last window has painted.
    pub open_ms: Metric,
    /// From the app asking for the note windows until the last one has painted.
    pub request_to_painted_ms: Metric,
    /// Windows: private bytes. Linux: PSS.
    pub memory_mb: Metric,
    /// Windows only.
    pub private_working_set_mb: Option<Metric>,
    pub rss_sum_mb: Metric,
    pub cpu_percent_of_one_core: Metric,
    /// Processes of the app at the end of the idle period, by name.
    pub processes: BTreeMap<String, u32>,
    pub exited_during_idle: usize,
}

impl Run {
    pub fn new(approach: &'static str, notes: u32, round: u32) -> Self {
        let none = Metric::missing("lần chạy không tới được bước đo này");
        Self {
            approach,
            notes,
            round,
            failure: None,
            open_ms: none.clone(),
            request_to_painted_ms: none.clone(),
            memory_mb: none.clone(),
            private_working_set_mb: None,
            rss_sum_mb: none.clone(),
            cpu_percent_of_one_core: none,
            processes: BTreeMap::new(),
            exited_during_idle: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stats {
    pub median: f64,
    pub min: f64,
    pub max: f64,
    pub samples: usize,
}

pub fn stats(values: impl IntoIterator<Item = f64>) -> Option<Stats> {
    let mut sorted: Vec<f64> = values.into_iter().collect();
    sorted.sort_by(f64::total_cmp);
    let (min, max) = (*sorted.first()?, *sorted.last()?);
    let middle = sorted.len() / 2;
    let median = if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    };
    Some(Stats {
        median,
        min,
        max,
        samples: sorted.len(),
    })
}

/// The runs of one approach with one number of notes.
#[derive(Debug, Serialize)]
pub struct Case {
    pub approach: &'static str,
    pub notes: u32,
    pub attempted: usize,
    pub completed: usize,
    /// `None` when no run gave the figure.
    pub open_ms: Option<Stats>,
    pub request_to_painted_ms: Option<Stats>,
    pub memory_mb: Option<Stats>,
    pub private_working_set_mb: Option<Stats>,
    pub rss_sum_mb: Option<Stats>,
    pub cpu_percent_of_one_core: Option<Stats>,
}

pub fn summarize(cases: &[(&'static str, u32)], runs: &[Run]) -> Vec<Case> {
    cases
        .iter()
        .map(|&(approach, notes)| {
            let mine: Vec<&Run> = runs
                .iter()
                .filter(|r| r.approach == approach && r.notes == notes)
                .collect();
            let of = |pick: fn(&Run) -> &Metric| stats(mine.iter().filter_map(|r| pick(r).value()));
            Case {
                approach,
                notes,
                attempted: mine.len(),
                completed: mine.iter().filter(|r| r.failure.is_none()).count(),
                open_ms: of(|r| &r.open_ms),
                request_to_painted_ms: of(|r| &r.request_to_painted_ms),
                memory_mb: of(|r| &r.memory_mb),
                private_working_set_mb: stats(
                    mine.iter()
                        .filter_map(|r| r.private_working_set_mb.as_ref()?.value()),
                ),
                rss_sum_mb: of(|r| &r.rss_sum_mb),
                cpu_percent_of_one_core: of(|r| &r.cpu_percent_of_one_core),
            }
        })
        .collect()
}

/// True if every case has at least one measurement of each figure. macOS can
/// give neither memory nor CPU; the private working set is known on Windows only.
pub fn all_measured(cases: &[Case], os: &str) -> bool {
    cases.iter().all(|c| {
        c.open_ms.is_some()
            && (os == "macos" || (c.memory_mb.is_some() && c.cpu_percent_of_one_core.is_some()))
            && (os != "windows" || c.private_working_set_mb.is_some())
    })
}

#[derive(Debug, Serialize)]
pub struct Machine {
    pub os: &'static str,
    pub os_version: String,
    pub arch: &'static str,
    pub logical_cpus: Metric,
    pub ram_mb: Metric,
    pub webview_version: String,
    /// Scale factor of each monitor; empty if no run got far enough to ask.
    pub monitor_scales: Vec<f64>,
    /// Changes how WebKitGTK draws, and with it the numbers on Linux.
    pub webkit_dmabuf_disabled: bool,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema_version: u32,
    /// A shortened run for CI: fewer notes, one round, short waits.
    pub quick: bool,
    pub rounds: u32,
    pub settle_seconds: u64,
    pub idle_seconds: u64,
    pub timeout_seconds: u64,
    pub cpu_tick_ms: f64,
    pub started_at_utc: String,
    pub planned_runs: usize,
    /// False while measuring, and for good if the measurement was stopped.
    pub complete: bool,
    pub machine: Machine,
    pub runs: Vec<Run>,
    pub summary: Vec<Case>,
}

/// `2026-01-31 23:59 UTC`. A date crate would be a lot for this one line.
pub fn utc_time(time: SystemTime) -> String {
    let seconds = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, seconds) = (seconds / 86_400, seconds % 86_400);
    // Howard Hinnant's civil_from_days, with years that start in March.
    let day_of_era = (days + 719_468) % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = (month_from_march + 2) % 12 + 1;
    let year = year_of_era + (days + 719_468) / 146_097 * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        seconds / 3600,
        seconds / 60 % 60
    )
}

fn approach_name(approach: &str) -> &str {
    match approach {
        "windows" => "A (mỗi note một cửa sổ)",
        "overlay" => "B một lớp",
        "layers" => "B hai lớp",
        other => other,
    }
}

/// A number the way Vietnamese writes it.
fn number(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}").replace('.', ",")
}

fn cell(stats: &Option<Stats>, decimals: usize) -> String {
    match stats {
        None => "không đo được".to_string(),
        Some(s) if s.samples == 1 => number(s.median, decimals),
        Some(s) => format!(
            "{} ({}–{})",
            number(s.median, decimals),
            number(s.min, decimals),
            number(s.max, decimals)
        ),
    }
}

/// The name of what `memory_mb` holds.
fn memory_name(os: &str) -> &'static str {
    match os {
        "windows" => "private bytes",
        "linux" => "PSS",
        _ => "bộ nhớ riêng",
    }
}

/// A provisional target of docs/05.
struct Target {
    id: &'static str,
    what: String,
    notes: u32,
    limit: f64,
    unit: &'static str,
    decimals: usize,
    pick: fn(&Case) -> &Option<Stats>,
    /// How many of the picked figure's units make one `unit`.
    per_unit: f64,
    /// CPU only: a median closer to the limit than this settles nothing. Other
    /// figures are undecided when their rounds fall on both sides of the limit.
    margin: Option<f64>,
}

/// How many CPU ticks a figure must be away from the limit to count.
const CPU_MARGIN_TICKS: f64 = 3.0;

/// One CPU tick in percent of one core over the idle period.
fn cpu_resolution(report: &Report) -> f64 {
    report.cpu_tick_ms / (report.idle_seconds as f64 * 1000.0) * 100.0
}

/// Windows has two memory figures; the owner of the project has yet to pick the
/// one the target means, so each gets its own row.
fn targets(report: &Report) -> Vec<Target> {
    let os = report.machine.os;
    let ram = |id, notes, limit| {
        let mut rows = vec![Target {
            id,
            what: format!("RAM, tính cả tiến trình con ({})", memory_name(os)),
            notes,
            limit,
            unit: "MB",
            decimals: 0,
            pick: |c| &c.memory_mb,
            per_unit: 1.0,
            margin: None,
        }];
        if os == "windows" {
            rows.push(Target {
                id,
                what: "RAM, tính cả tiến trình con (private working set)".to_string(),
                notes,
                limit,
                unit: "MB",
                decimals: 0,
                pick: |c| &c.private_working_set_mb,
                per_unit: 1.0,
                margin: None,
            });
        }
        rows
    };
    let mut all = vec![Target {
        id: "NFR-01",
        what: "Mở app đến khi note hiện đủ".to_string(),
        notes: 10,
        limit: 1.5,
        unit: "giây",
        decimals: 2,
        pick: |c| &c.open_ms,
        per_unit: 1000.0,
        margin: None,
    }];
    all.extend(ram("NFR-03", 10, 300.0));
    all.extend(ram("NFR-04", 30, 500.0));
    all.push(Target {
        id: "NFR-05",
        what: "CPU khi nghỉ (% của một nhân)".to_string(),
        notes: 10,
        limit: 0.5,
        unit: "%",
        decimals: 2,
        pick: |c| &c.cpu_percent_of_one_core,
        per_unit: 1.0,
        margin: Some(CPU_MARGIN_TICKS * cpu_resolution(report)),
    });
    all
}

fn verdict(target: &Target, report: &Report, approach: &str) -> String {
    let case = report
        .summary
        .iter()
        .find(|c| c.approach == approach && c.notes == target.notes);
    let Some(case) = case else {
        return "không đo trong bản này".to_string();
    };
    if case.attempted == 0 {
        return "chưa chạy".to_string();
    }
    let Some(stats) = (target.pick)(case) else {
        return "không đo được".to_string();
    };
    let value = stats.median / target.per_unit;
    let undecided = match target.margin {
        // The small allowance keeps a gap of exactly the margin from falling inside.
        Some(margin) => (value - target.limit).abs() < margin - 1e-9,
        None => {
            stats.min / target.per_unit < target.limit
                && stats.max / target.per_unit >= target.limit
        }
    };
    let judged = if !report.complete {
        "chưa đo xong, không kết luận"
    } else if report.quick {
        "bản rút gọn, không kết luận"
    } else if stats.samples < report.rounds as usize {
        "thiếu lượt đo, chưa kết luận"
    } else if undecided {
        "sát ngưỡng, chưa kết luận"
    } else if value < target.limit {
        "đạt"
    } else {
        "KHÔNG đạt"
    };
    format!(
        "{} {}: {judged}",
        number(value, target.decimals),
        target.unit
    )
}

/// What the names in the table mean, on this system only.
fn legend(os: &str) -> &'static [&'static str] {
    match os {
        "windows" => &[
            "**Private bytes:** bộ nhớ riêng app đã xin được cấp, gồm cả phần đang nằm trong pagefile.",
            "**Private working set:** phần riêng đang nằm trong RAM, là số Task Manager hiện. Chủ dự án chưa chốt chỉ tiêu dùng số nào.",
            "**Tổng working set:** đếm trùng phần dùng chung giữa các tiến trình, chỉ để tham khảo.",
        ],
        "linux" => &[
            "**PSS:** bộ nhớ của app, phần dùng chung được chia đều cho các tiến trình dùng nó.",
            "**Tổng RSS:** đếm trùng phần dùng chung, chỉ để tham khảo.",
        ],
        _ => &[],
    }
}

/// The report for people, in Vietnamese.
pub fn markdown(report: &Report) -> String {
    let mut out = String::new();
    // Writing into a String cannot fail.
    let _ = write_markdown(&mut out, report);
    out
}

fn write_markdown(out: &mut String, report: &Report) -> std::fmt::Result {
    let machine = &report.machine;
    let shown = |m: &Metric| match m {
        Metric::Value(v) => number(*v, 0),
        Metric::Missing { unmeasured } => format!("không đo được ({unmeasured})"),
    };
    writeln!(out, "# Số đo P0: lớp phủ một lớp và hai lớp\n")?;
    if !report.complete {
        writeln!(
            out,
            "**CHƯA ĐO XONG: {}/{} lần. Phép đo đang chạy hoặc đã bị dừng; không kết luận chỉ tiêu nào.**\n",
            report.runs.len(),
            report.planned_runs
        )?;
    }
    writeln!(out, "Bắt đầu đo: {}.\n", report.started_at_utc)?;
    if report.quick {
        writeln!(
            out,
            "> **Đây là bản RÚT GỌN** (ít note, một lượt, chờ ngắn) để kiểm tra phép đo còn chạy. Không dùng để kết luận.\n"
        )?;
    }
    writeln!(
        out,
        "> Máy ảo không có card đồ họa (gồm cả máy của CI) **không đại diện cho máy thật**: thời gian mở, RAM và CPU đều có thể khác xa.\n"
    )?;

    writeln!(out, "## Đọc trước khi dùng số\n")?;
    let shrinks = if machine.os == "linux" {
        ", PSS còn nhỏ đi giả tạo"
    } else {
        ""
    };
    writeln!(
        out,
        "- **Đừng đụng chuột, bàn phím trong lúc đo** (kéo note làm CPU tăng vọt) và đừng mở app khác: số sẽ sai{shrinks}."
    )?;
    writeln!(
        out,
        "- Đây là **mở nóng**: app vừa chạy trước đó (lần chạy nháp và các lần trước), không phải lần mở đầu tiên sau khi bật máy. Lúc vừa bật máy sẽ chậm hơn."
    )?;
    writeln!(
        out,
        "- **Bộ nhớ của card đồ họa không được tính.** Lớp phủ cả màn hình, nhất là hai lớp, có thể tốn thêm ở đó mà số đo không thấy."
    )?;
    writeln!(
        out,
        "- Lúc đo không có ô ghi nhanh. App thật giữ sẵn ô này ở dạng ẩn nên sẽ tốn thêm RAM."
    )?;
    writeln!(
        out,
        "- Trong lúc đo phải **tắt chế độ ngủ và khóa màn hình, cắm sạc**; nếu không thì số sai.\n"
    )?;

    writeln!(out, "## Máy đo\n")?;
    writeln!(out, "| Mục | Giá trị |\n| --- | --- |")?;
    writeln!(
        out,
        "| Hệ điều hành | {} ({}) |",
        machine.os_version, machine.arch
    )?;
    writeln!(out, "| Số nhân | {} |", shown(&machine.logical_cpus))?;
    writeln!(out, "| RAM máy (MB) | {} |", shown(&machine.ram_mb))?;
    writeln!(out, "| Bản webview | {} |", machine.webview_version)?;
    let scales: Vec<String> = machine
        .monitor_scales
        .iter()
        .map(|s| format!("{}%", number(s * 100.0, 0)))
        .collect();
    let monitors = if report.runs.is_empty() {
        "chưa chạy".to_string()
    } else if scales.is_empty() {
        "không đo được".to_string()
    } else {
        format!("{} màn hình, tỉ lệ {}", scales.len(), scales.join(", "))
    };
    writeln!(out, "| Màn hình | {monitors} |")?;
    if machine.webkit_dmabuf_disabled {
        writeln!(out, "| WEBKIT_DISABLE_DMABUF_RENDERER | đang đặt |")?;
    }

    writeln!(out, "\n## Một lớp so với hai lớp\n")?;
    writeln!(
        out,
        "Mỗi ô là trung vị, trong ngoặc là nhỏ nhất–lớn nhất. Nhỏ hơn là tốt hơn.\n"
    )?;
    let windows = machine.os == "windows";
    let (second_head, second_rule) = if windows {
        (" RAM, private working set (MB) |", " --- |")
    } else {
        ("", "")
    };
    let resident = if windows { "working set" } else { "RSS" };
    writeln!(
        out,
        "| Số note | Cách | Lần đo xong | Mở app (ms) | Vẽ note (ms) | RAM, {} (MB) |{second_head} Tổng {resident} (MB) | CPU nghỉ (% một nhân) |",
        memory_name(machine.os)
    )?;
    writeln!(
        out,
        "| --- | --- | --- | --- | --- | --- |{second_rule} --- | --- |"
    )?;
    let mut cases: Vec<&Case> = report.summary.iter().collect();
    cases.sort_by_key(|c| (c.notes, c.approach != "overlay"));
    for c in cases {
        if c.attempted == 0 {
            let empty = " chưa chạy |".repeat(if windows { 7 } else { 6 });
            writeln!(
                out,
                "| {} | {} |{empty}",
                c.notes,
                approach_name(c.approach)
            )?;
            continue;
        }
        let second = if windows {
            format!(" {} |", cell(&c.private_working_set_mb, 0))
        } else {
            String::new()
        };
        writeln!(
            out,
            "| {} | {} | {}/{} | {} | {} | {} |{second} {} | {} |",
            c.notes,
            approach_name(c.approach),
            c.completed,
            c.attempted,
            cell(&c.open_ms, 0),
            cell(&c.request_to_painted_ms, 0),
            cell(&c.memory_mb, 0),
            cell(&c.rss_sum_mb, 0),
            cell(&c.cpu_percent_of_one_core, 2),
        )?;
    }

    writeln!(out)?;
    for line in legend(machine.os) {
        writeln!(out, "- {line}")?;
    }

    writeln!(out, "\n## Đối chiếu chỉ tiêu tạm ở tài liệu 05\n")?;
    writeln!(
        out,
        "| Mã | Chỉ tiêu | Số note | Dưới mức | B một lớp | B hai lớp |"
    )?;
    writeln!(out, "| --- | --- | --- | --- | --- | --- |")?;
    for t in &targets(report) {
        writeln!(
            out,
            "| {} | {} | {} | {} {} | {} | {} |",
            t.id,
            t.what,
            t.notes,
            number(t.limit, if t.limit < 10.0 { 1 } else { 0 }),
            t.unit,
            verdict(t, report, "overlay"),
            verdict(t, report, "layers"),
        )?;
    }
    writeln!(
        out,
        "\nTài liệu 05 không nói 0,5% CPU là của một nhân hay của cả máy. Bảng trên tính theo **một nhân** (chặt hơn); chia cho số nhân thì ra phần của cả máy. NFR-02 và NFR-06 không đo ở đây."
    )?;

    let failed: Vec<&Run> = report.runs.iter().filter(|r| r.failure.is_some()).collect();
    writeln!(out, "\n## Lần chạy hỏng\n")?;
    if failed.is_empty() {
        let so_far = if report.complete {
            ""
        } else {
            " trong các lần đã chạy"
        };
        writeln!(out, "Không có{so_far}.")?;
    }
    for run in failed {
        writeln!(
            out,
            "- {}, {} note, lượt {}: {}",
            approach_name(run.approach),
            run.notes,
            run.round,
            run.failure.as_deref().unwrap_or_default()
        )?;
    }
    // Figures missing from runs that did complete.
    let mut reasons: Vec<&str> = report
        .runs
        .iter()
        .filter(|r| r.failure.is_none())
        .flat_map(|r| {
            [&r.memory_mb, &r.cpu_percent_of_one_core]
                .into_iter()
                .chain(&r.private_working_set_mb)
        })
        .filter_map(|m| match m {
            Metric::Missing { unmeasured } => Some(unmeasured.as_str()),
            Metric::Value(_) => None,
        })
        .collect();
    reasons.sort_unstable();
    reasons.dedup();
    if !reasons.is_empty() {
        writeln!(out, "\n## Số không đo được\n")?;
        for reason in reasons {
            writeln!(out, "- {reason}")?;
        }
    }

    writeln!(out, "\n## Cách đo\n")?;
    writeln!(
        out,
        "- Mỗi lần đo là một tiến trình app mới; {} lượt, thứ tự đổi giữa các lượt, chạy lần lượt. Hai lần chạy nháp trước đó (mỗi cách một lần) không được tính.",
        report.rounds
    )?;
    writeln!(
        out,
        "- **Mở app:** từ ngay trước khi tạo tiến trình đến khi cửa sổ cuối cùng báo đã vẽ xong. **Vẽ note:** từ lúc app bắt đầu tạo cửa sổ note đến cùng mốc đó."
    )?;
    writeln!(
        out,
        "- **RAM:** cộng mọi tiến trình của app, kể cả tiến trình của webview. 1 MB = 1024 × 1024 byte."
    )?;
    if machine.os == "linux" {
        writeln!(
            out,
            "- PSS chia phần dùng chung cho mọi chương trình đang dùng nó, kể cả chương trình ngoài app."
        )?;
    }
    writeln!(
        out,
        "- **Sát ngưỡng (RAM, thời gian mở):** có lượt dưới ngưỡng, có lượt từ ngưỡng trở lên. Đóng app khác rồi đo lại; vẫn vậy thì số đo chưa đủ chắc để kết luận."
    )?;
    writeln!(
        out,
        "- **CPU nghỉ:** chờ {} giây sau khi vẽ xong rồi đo trong {} giây. 100% là dùng hết **một nhân**. Hệ điều hành đếm CPU theo nhịp {} ms, tức độ phân giải {}%; chênh với ngưỡng dưới {} nhịp thì ghi là chưa kết luận.",
        report.settle_seconds,
        report.idle_seconds,
        number(
            report.cpu_tick_ms,
            if report.cpu_tick_ms.fract() == 0.0 {
                0
            } else {
                1
            }
        ),
        number(cpu_resolution(report), 2),
        number(CPU_MARGIN_TICKS, 0)
    )?;
    writeln!(
        out,
        "- Một lần chạy quá {} giây mà chưa vẽ xong thì tính là hỏng. Số liệu từng lần nằm trong `report.json`.",
        report.timeout_seconds
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(pid: u32, name: &str, mib: u64, cpu_ms: u64) -> Member {
        Member {
            pid,
            start: 1,
            name: name.to_string(),
            own_bytes: Some(mib * 1024 * 1024),
            rss_bytes: Some(2 * mib * 1024 * 1024),
            cpu_ms,
        }
    }

    #[test]
    fn stats_of_odd_even_and_no_samples() {
        let s = stats([3.0, 1.0, 2.0]);
        assert_eq!(
            s.as_ref().map(|s| (s.median, s.min, s.max)),
            Some((2.0, 1.0, 3.0))
        );
        assert_eq!(stats([4.0, 1.0, 2.0, 3.0]).map(|s| s.median), Some(2.5));
        assert_eq!(stats([]), None);
    }

    #[test]
    fn memory_is_summed_over_the_app() {
        let members = [
            member(1, "app", 100, 0),
            member(2, "WebKitWebProces", 50, 0),
        ];
        assert_eq!(
            memory(&members, "linux"),
            (Metric::Value(150.0), Metric::Value(300.0))
        );
    }

    #[test]
    fn a_partial_tree_is_unmeasured_rather_than_too_small() {
        let alone = [member(1, "app", 100, 0)];
        assert_eq!(memory(&alone, "windows").0.value(), None);
        let mut unreadable = [
            member(1, "app", 1, 0),
            member(2, "msedgewebview2.exe", 1, 0),
        ];
        unreadable[1].own_bytes = None;
        assert_eq!(memory(&unreadable, "windows").0.value(), None);
        assert_eq!(
            cpu_percent(&unreadable, &unreadable, 1.0, "windows")
                .0
                .value(),
            None
        );
        assert_eq!(memory(&alone, "macos").0.value(), None);
    }

    #[test]
    fn cpu_counts_new_processes_whole_and_reports_exited_ones() {
        let before = [
            member(1, "app", 1, 100),
            member(2, "WebKitWebProces", 1, 500),
            member(3, "gone", 1, 9),
        ];
        let after = [
            member(1, "app", 1, 150),
            member(2, "WebKitWebProces", 1, 500),
            member(4, "new", 1, 50),
        ];
        assert_eq!(
            cpu_percent(&before, &after, 1000.0, "linux"),
            (Metric::Value(10.0), 1)
        );
    }

    fn run(approach: &'static str, notes: u32, memory_mb: Option<f64>) -> Run {
        let mut run = Run::new(approach, notes, 1);
        match memory_mb {
            Some(mb) => {
                run.open_ms = Metric::Value(2000.0);
                run.memory_mb = Metric::Value(mb);
                run.cpu_percent_of_one_core = Metric::Value(0.0);
            }
            None => run.failure = Some("quá giờ".to_string()),
        }
        run
    }

    #[test]
    fn a_failed_run_keeps_the_others_and_an_empty_case_fails_the_whole() {
        let runs = [
            run("overlay", 10, Some(100.0)),
            run("overlay", 10, None),
            run("layers", 10, None),
        ];
        let one = summarize(&[("overlay", 10)], &runs);
        assert_eq!((one[0].attempted, one[0].completed), (2, 1));
        assert!(all_measured(&one, "linux"));
        let both = summarize(&[("overlay", 10), ("layers", 10)], &runs);
        assert!(!all_measured(&both, "linux"));
        let mut no_cpu = run("overlay", 10, Some(100.0));
        no_cpu.cpu_percent_of_one_core = Metric::missing("x");
        let no_cpu = summarize(&[("overlay", 10)], &[no_cpu]);
        assert!(!all_measured(&no_cpu, "linux"));
        assert!(all_measured(&no_cpu, "macos"));
        // `one` has no private working set.
        assert!(!all_measured(&one, "windows"));
    }

    #[test]
    fn private_working_sets_are_summed_only_when_all_are_known() {
        let members = [
            member(1, "app", 1, 0),
            member(2, "msedgewebview2.exe", 1, 0),
        ];
        let mib = 1024 * 1024;
        let mut sizes = BTreeMap::from([(1, 10 * mib), (2, 20 * mib), (3, mib)]);
        assert_eq!(
            private_working_set(&members, "windows", &sizes),
            Metric::Value(30.0)
        );
        sizes.remove(&2);
        assert_eq!(
            private_working_set(&members, "windows", &sizes).value(),
            None
        );
    }

    fn report(os: &'static str, quick: bool, runs: Vec<Run>) -> Report {
        Report {
            schema_version: SCHEMA_VERSION,
            quick,
            rounds: 1,
            settle_seconds: 5,
            idle_seconds: 10,
            timeout_seconds: 90,
            cpu_tick_ms: cpu_tick_ms(os),
            started_at_utc: "2026-01-31 23:59 UTC".to_string(),
            planned_runs: runs.len(),
            complete: true,
            machine: Machine {
                os,
                os_version: os.to_string(),
                arch: "x86_64",
                logical_cpus: Metric::Value(4.0),
                ram_mb: Metric::missing("không đọc được"),
                webview_version: "2".to_string(),
                monitor_scales: vec![1.5],
                webkit_dmabuf_disabled: false,
            },
            summary: summarize(&[("overlay", 10), ("layers", 10)], &runs),
            runs,
        }
    }

    fn assert_contains(text: &str, expected: &[&str]) {
        for part in expected {
            assert!(text.contains(part), "{part}\n{text}");
        }
    }

    #[test]
    fn the_report_says_failed_and_unmeasured_and_never_zero() {
        let report = report(
            "linux",
            false,
            vec![run("overlay", 10, Some(100.0)), run("layers", 10, None)],
        );
        assert_contains(
            &markdown(&report),
            &[
                "mở nóng",
                "card đồ họa",
                "cắm sạc",
                "1 màn hình, tỉ lệ 150%",
                "| 10 | B hai lớp | 0/1 | không đo được |",
                "RAM, tính cả tiến trình con (PSS)",
                "100 MB: đạt",
                "Bắt đầu đo: 2026-01-31 23:59 UTC",
                "Đừng đụng chuột",
                "**PSS:**",
                "2,00 giây: KHÔNG đạt",
                "độ phân giải 0,10%",
                "quá giờ",
                "không đo trong bản này",
            ],
        );
        // Only the method section names it outside Windows.
        assert!(!markdown(&report).contains("(private working set)"));
        let json = serde_json::to_string(&report).unwrap_or_default();
        assert!(
            json.contains(r#""ram_mb":{"unmeasured":"không đọc được"}"#),
            "{json}"
        );
    }

    #[test]
    fn a_covered_layer_is_given_as_the_reason() {
        let mut covered = run("layers", 10, None);
        covered.failure = Some(crate::measure::HIDDEN_REASON.to_string());
        assert_contains(
            &markdown(&report("linux", false, vec![covered])),
            &[&format!(
                "- B hai lớp, 10 note, lượt 1: {}",
                crate::measure::HIDDEN_REASON
            )],
        );
    }

    #[test]
    fn a_quick_report_gives_no_verdict() {
        let text = markdown(&report(
            "linux",
            true,
            vec![run("overlay", 10, Some(100.0))],
        ));
        assert_contains(&text, &["RÚT GỌN", "100 MB: bản rút gọn, không kết luận"]);
        assert!(
            !text.contains(": đạt") && !text.contains("KHÔNG đạt"),
            "{text}"
        );
    }

    #[test]
    fn cpu_within_three_ticks_of_the_limit_is_undecided() {
        // One tick is 0.1 % on Linux and 0.156 % on Windows.
        for (os, cpu, expected) in [
            ("linux", 0.21, "sát ngưỡng"),
            ("linux", 0.2, ": đạt"),
            ("linux", 0.79, "sát ngưỡng"),
            ("linux", 0.8, "KHÔNG đạt"),
            ("windows", 0.04, "sát ngưỡng"),
            ("windows", 1.0, "KHÔNG đạt"),
        ] {
            let mut one = run("overlay", 10, Some(100.0));
            one.cpu_percent_of_one_core = Metric::Value(cpu);
            let report = report(os, false, vec![one]);
            let cpu_target = targets(&report).pop();
            let said = cpu_target.map(|t| verdict(&t, &report, "overlay"));
            assert!(
                said.as_ref().is_some_and(|s| s.contains(expected)),
                "{os} {cpu}: {said:?}"
            );
        }
    }

    #[test]
    fn windows_judges_both_memory_figures_by_name() {
        let mut one = run("overlay", 10, Some(400.0));
        one.private_working_set_mb = Some(Metric::Value(200.0));
        assert_contains(
            &markdown(&report("windows", false, vec![one])),
            &[
                "(private bytes) | 10 | 300 MB | 400 MB: KHÔNG đạt",
                "(private working set) | 10 | 300 MB | 200 MB: đạt",
            ],
        );
    }

    #[test]
    fn an_unfinished_report_says_so_and_judges_nothing() {
        let mut report = report("linux", false, vec![run("overlay", 10, Some(100.0))]);
        report.planned_runs = 6;
        report.complete = false;
        let text = markdown(&report);
        assert_contains(
            &text,
            &[
                "**CHƯA ĐO XONG: 1/6 lần",
                "100 MB: chưa đo xong, không kết luận",
                "| 10 | B hai lớp | chưa chạy | chưa chạy |",
                "| chưa chạy |\n",
            ],
        );
        assert!(
            !text.contains(": đạt") && !text.contains("KHÔNG đạt") && !text.contains("0/0"),
            "{text}"
        );
    }

    #[test]
    fn rounds_on_both_sides_of_a_limit_are_undecided() {
        let rounds = |values: [f64; 3]| values.map(|mb| run("overlay", 10, Some(mb))).to_vec();
        for (values, expected) in [
            ([280.0, 290.0, 310.0], "290 MB: sát ngưỡng, chưa kết luận"),
            ([290.0, 310.0, 320.0], "310 MB: sát ngưỡng, chưa kết luận"),
            ([280.0, 290.0, 299.0], "290 MB: đạt"),
            ([300.0, 310.0, 320.0], "310 MB: KHÔNG đạt"),
        ] {
            assert_contains(
                &markdown(&report("linux", false, rounds(values))),
                &[expected],
            );
        }
        let mut slow = rounds([100.0; 3]);
        slow[0].open_ms = Metric::Value(1000.0);
        slow[1].open_ms = Metric::Value(1400.0);
        assert_contains(
            &markdown(&report("linux", false, slow)),
            &["1,40 giây: sát ngưỡng, chưa kết luận"],
        );
    }

    #[test]
    fn times_are_written_as_utc_dates() {
        let at = |seconds| utc_time(UNIX_EPOCH + std::time::Duration::from_secs(seconds));
        assert_eq!(at(0), "1970-01-01 00:00 UTC");
        assert_eq!(at(951_827_696), "2000-02-29 12:34 UTC");
        assert_eq!(at(1_798_761_599), "2026-12-31 23:59 UTC");
    }
}
