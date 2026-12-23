//! OMA-Compare core: folder compare, text diff, one-way sync.
//! No Tauri dependency so the logic can be unit-tested headlessly.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const DEFAULT_EXCLUDES: &[&str] = &["node_modules", "target", ".git"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Criterion {
    /// Same size and mtime within 2 seconds.
    SizeDate,
    /// Same size only.
    Size,
    /// Same content hash (reads both files).
    Hash,
}

impl Default for Criterion {
    fn default() -> Self {
        Criterion::SizeDate
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Same,
    Different,
    LeftOnly,
    RightOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// Path relative to the compared roots, `/`-separated.
    pub rel: String,
    pub is_dir: bool,
    pub status: Status,
    pub left_size: Option<u64>,
    pub right_size: Option<u64>,
    /// Unix seconds.
    pub left_mtime: Option<i64>,
    pub right_mtime: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Summary {
    pub same: usize,
    pub different: usize,
    pub left_only: usize,
    pub right_only: usize,
    pub files: usize,
    pub dirs: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareResult {
    pub entries: Vec<Entry>,
    pub summary: Summary,
}

#[derive(Debug, Clone)]
struct Node {
    is_dir: bool,
    size: u64,
    mtime: i64,
}

/// Simple wildcard match: `*` matches any run of characters.
fn wildcard_match(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    fn go(p: &[char], t: &[char]) -> bool {
        if p.is_empty() {
            return t.is_empty();
        }
        if p[0] == '*' {
            for i in 0..=t.len() {
                if go(&p[1..], &t[i..]) {
                    return true;
                }
            }
            return false;
        }
        if t.is_empty() || p[0] != t[0] {
            return false;
        }
        go(&p[1..], &t[1..])
    }
    go(&p, &t)
}

/// A path component is excluded when it equals a pattern or matches a
/// `*`-wildcard pattern (e.g. `*.log`). Patterns may also be a relative
/// path like `build/out`.
fn is_excluded(rel: &str, name: &str, excludes: &[String]) -> bool {
    excludes.iter().any(|pat| {
        let pat = pat.trim().trim_matches('/');
        if pat.is_empty() {
            return false;
        }
        if pat.contains('/') {
            rel == pat || rel.starts_with(&format!("{pat}/"))
        } else if pat.contains('*') {
            wildcard_match(pat, name)
        } else {
            name == pat
        }
    })
}

fn mtime_secs(md: &fs::Metadata) -> i64 {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn scan(root: &Path, excludes: &[String]) -> Result<BTreeMap<String, Node>, String> {
    if !root.is_dir() {
        return Err(format!("not a folder: {}", root.display()));
    }
    let mut out = BTreeMap::new();
    fn walk(
        root: &Path,
        dir: &Path,
        excludes: &[String],
        out: &mut BTreeMap<String, Node>,
    ) -> Result<(), String> {
        let mut items: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        items.sort();
        for path in items {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if is_excluded(&rel, &name, excludes) {
                continue;
            }
            let md = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            // Do not follow symlinked dirs (loop safety); list them as files.
            let is_dir = md.is_dir();
            out.insert(
                rel,
                Node {
                    is_dir,
                    size: if is_dir { 0 } else { md.len() },
                    mtime: mtime_secs(&md),
                },
            );
            if is_dir {
                walk(root, &path, excludes, out)?;
            }
        }
        Ok(())
    }
    walk(root, root, excludes, &mut out)?;
    Ok(out)
}

/// FNV-1a 64-bit content hash plus length. Fast and good enough to tell
/// whether two files hold the same bytes for a compare tool.
fn content_hash(path: &Path) -> Result<(u64, u64), String> {
    let mut f = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut total: u64 = 0;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        total += n as u64;
        for &b in &buf[..n] {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    Ok((hash, total))
}

fn files_same(
    left_root: &Path,
    right_root: &Path,
    rel: &str,
    l: &Node,
    r: &Node,
    criterion: Criterion,
) -> bool {
    match criterion {
        Criterion::Size => l.size == r.size,
        Criterion::SizeDate => l.size == r.size && (l.mtime - r.mtime).abs() <= 2,
        Criterion::Hash => {
            if l.size != r.size {
                return false;
            }
            match (
                content_hash(&left_root.join(rel)),
                content_hash(&right_root.join(rel)),
            ) {
                (Ok(a), Ok(b)) => a == b,
                _ => false,
            }
        }
    }
}

pub fn compare_folders(
    left: &Path,
    right: &Path,
    criterion: Criterion,
    excludes: &[String],
) -> Result<CompareResult, String> {
    let lmap = scan(left, excludes)?;
    let rmap = scan(right, excludes)?;
    let mut entries = Vec::new();
    let mut summary = Summary::default();

    let mut rels: Vec<&String> = lmap.keys().chain(rmap.keys()).collect();
    rels.sort();
    rels.dedup();

    for rel in rels {
        let l = lmap.get(rel);
        let r = rmap.get(rel);
        let is_dir = l
            .map(|n| n.is_dir)
            .unwrap_or_else(|| r.map(|n| n.is_dir).unwrap_or(false));
        let status = match (l, r) {
            (Some(_), None) => Status::LeftOnly,
            (None, Some(_)) => Status::RightOnly,
            (Some(ln), Some(rn)) => {
                if ln.is_dir && rn.is_dir {
                    Status::Same
                } else if ln.is_dir != rn.is_dir {
                    Status::Different
                } else if files_same(left, right, rel, ln, rn, criterion) {
                    Status::Same
                } else {
                    Status::Different
                }
            }
            (None, None) => unreachable!(),
        };
        match status {
            Status::Same => summary.same += 1,
            Status::Different => summary.different += 1,
            Status::LeftOnly => summary.left_only += 1,
            Status::RightOnly => summary.right_only += 1,
        }
        if is_dir {
            summary.dirs += 1;
        } else {
            summary.files += 1;
        }
        entries.push(Entry {
            rel: rel.clone(),
            is_dir,
            status,
            left_size: l.filter(|n| !n.is_dir).map(|n| n.size),
            right_size: r.filter(|n| !n.is_dir).map(|n| n.size),
            left_mtime: l.map(|n| n.mtime),
            right_mtime: r.map(|n| n.mtime),
        });
    }
    Ok(CompareResult { entries, summary })
}

// ---- text diff ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    Same,
    /// Line exists only on the left (removed).
    Left,
    /// Line exists only on the right (added).
    Right,
    /// Paired left/right lines that differ (changed).
    Changed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub left_no: Option<usize>,
    pub right_no: Option<usize>,
    pub left_text: String,
    pub right_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextDiff {
    pub lines: Vec<DiffLine>,
    pub same: usize,
    pub changed: usize,
    pub left_only: usize,
    pub right_only: usize,
}

const MAX_DIFF_LINES: usize = 5000;

fn read_text_lines(path: &Path) -> Result<Vec<String>, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.iter().take(8192).any(|&b| b == 0) {
        return Err(format!(
            "binary file, cannot diff as text: {}",
            path.display()
        ));
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text.lines().map(|s| s.to_string()).collect();
    if lines.len() > MAX_DIFF_LINES {
        lines.truncate(MAX_DIFF_LINES);
    }
    Ok(lines)
}

/// Line diff via LCS dynamic programming. Consecutive removed/added blocks
/// are paired up as `Changed` rows for side-by-side display.
pub fn diff_lines(left: &[String], right: &[String]) -> TextDiff {
    let n = left.len();
    let m = right.len();
    // dp[i][j] = LCS length of left[i..], right[j..]
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if left[i] == right[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    // Raw ops: (kind, left_idx, right_idx)
    let mut ops: Vec<(DiffKind, Option<usize>, Option<usize>)> = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if left[i] == right[j] {
            ops.push((DiffKind::Same, Some(i), Some(j)));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            ops.push((DiffKind::Left, Some(i), None));
            i += 1;
        } else {
            ops.push((DiffKind::Right, None, Some(j)));
            j += 1;
        }
    }
    while i < n {
        ops.push((DiffKind::Left, Some(i), None));
        i += 1;
    }
    while j < m {
        ops.push((DiffKind::Right, None, Some(j)));
        j += 1;
    }

    // Pair adjacent Left/Right blocks into Changed rows.
    let mut lines: Vec<DiffLine> = Vec::new();
    let mut idx = 0;
    while idx < ops.len() {
        if ops[idx].0 == DiffKind::Same {
            let (_, li, rj) = ops[idx];
            lines.push(DiffLine {
                kind: DiffKind::Same,
                left_no: li.map(|v| v + 1),
                right_no: rj.map(|v| v + 1),
                left_text: li.map(|v| left[v].clone()).unwrap_or_default(),
                right_text: rj.map(|v| right[v].clone()).unwrap_or_default(),
            });
            idx += 1;
            continue;
        }
        let mut lefts = Vec::new();
        let mut rights = Vec::new();
        while idx < ops.len() && ops[idx].0 != DiffKind::Same {
            match ops[idx].0 {
                DiffKind::Left => lefts.push(ops[idx].1.unwrap()),
                DiffKind::Right => rights.push(ops[idx].2.unwrap()),
                _ => {}
            }
            idx += 1;
        }
        let pairs = lefts.len().min(rights.len());
        for k in 0..pairs {
            lines.push(DiffLine {
                kind: DiffKind::Changed,
                left_no: Some(lefts[k] + 1),
                right_no: Some(rights[k] + 1),
                left_text: left[lefts[k]].clone(),
                right_text: right[rights[k]].clone(),
            });
        }
        for &li in &lefts[pairs..] {
            lines.push(DiffLine {
                kind: DiffKind::Left,
                left_no: Some(li + 1),
                right_no: None,
                left_text: left[li].clone(),
                right_text: String::new(),
            });
        }
        for &rj in &rights[pairs..] {
            lines.push(DiffLine {
                kind: DiffKind::Right,
                left_no: None,
                right_no: Some(rj + 1),
                left_text: String::new(),
                right_text: right[rj].clone(),
            });
        }
    }

    let mut diff = TextDiff {
        lines,
        same: 0,
        changed: 0,
        left_only: 0,
        right_only: 0,
    };
    for l in &diff.lines {
        match l.kind {
            DiffKind::Same => diff.same += 1,
            DiffKind::Changed => diff.changed += 1,
            DiffKind::Left => diff.left_only += 1,
            DiffKind::Right => diff.right_only += 1,
        }
    }
    diff
}

pub fn diff_text_files(left: &Path, right: &Path) -> Result<TextDiff, String> {
    let l = read_text_lines(left)?;
    let r = read_text_lines(right)?;
    Ok(diff_lines(&l, &r))
}

// ---- sync ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    LeftToRight,
    RightToLeft,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncPlan {
    /// Relative paths that would be copied.
    pub copy: Vec<String>,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncReport {
    pub copied: usize,
    pub bytes: u64,
    pub errors: Vec<String>,
}

/// Files that differ or exist only on the source side. Nothing is deleted
/// on the destination — sync only copies.
pub fn sync_plan(
    left: &Path,
    right: &Path,
    direction: Direction,
    criterion: Criterion,
    excludes: &[String],
) -> Result<SyncPlan, String> {
    let result = compare_folders(left, right, criterion, excludes)?;
    let mut plan = SyncPlan::default();
    for e in &result.entries {
        if e.is_dir {
            continue;
        }
        let needed = match direction {
            Direction::LeftToRight => matches!(e.status, Status::Different | Status::LeftOnly),
            Direction::RightToLeft => matches!(e.status, Status::Different | Status::RightOnly),
        };
        if needed {
            plan.bytes += match direction {
                Direction::LeftToRight => e.left_size.unwrap_or(0),
                Direction::RightToLeft => e.right_size.unwrap_or(0),
            };
            plan.copy.push(e.rel.clone());
        }
    }
    Ok(plan)
}

pub fn sync_run<F: FnMut(usize, usize, &str)>(
    left: &Path,
    right: &Path,
    direction: Direction,
    criterion: Criterion,
    excludes: &[String],
    mut progress: F,
) -> Result<SyncReport, String> {
    let plan = sync_plan(left, right, direction, criterion, excludes)?;
    let (src_root, dst_root) = match direction {
        Direction::LeftToRight => (left, right),
        Direction::RightToLeft => (right, left),
    };
    let total = plan.copy.len();
    let mut report = SyncReport::default();
    for (i, rel) in plan.copy.iter().enumerate() {
        progress(i, total, rel);
        let src = src_root.join(rel);
        let dst = dst_root.join(rel);
        let copied = (|| -> Result<u64, String> {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            // If a directory sits where the file should go, fail loudly
            // instead of deleting anything.
            if dst.is_dir() {
                return Err("destination is a folder".to_string());
            }
            let n = fs::copy(&src, &dst).map_err(|e| e.to_string())?;
            // Best effort: keep the source mtime so size+date compare
            // shows the file as same afterwards.
            let _ = std::process::Command::new("touch")
                .arg("-r")
                .arg(&src)
                .arg(&dst)
                .output();
            Ok(n)
        })();
        match copied {
            Ok(n) => {
                report.copied += 1;
                report.bytes += n;
            }
            Err(e) => report.errors.push(format!("{rel}: {e}")),
        }
    }
    progress(total, total, "");
    Ok(report)
}
