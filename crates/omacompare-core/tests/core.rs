use omacompare_core::*;
use std::fs;
use std::path::{Path, PathBuf};

fn tmpdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("omacompare-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn status_of(result: &CompareResult, rel: &str) -> Status {
    result
        .entries
        .iter()
        .find(|e| e.rel == rel)
        .unwrap_or_else(|| panic!("missing entry {rel}"))
        .status
}

#[test]
fn folder_compare_statuses_and_excludes() {
    let base = tmpdir("compare");
    let left = base.join("left");
    let right = base.join("right");
    write(&left.join("same.txt"), "hello");
    write(&right.join("same.txt"), "hello");
    write(&left.join("diff.txt"), "left version");
    write(&right.join("diff.txt"), "right version, longer");
    write(&left.join("only-left.txt"), "x");
    write(&right.join("sub/only-right.txt"), "y");
    write(&left.join("node_modules/pkg/index.js"), "ignored");
    write(&left.join("debug.log"), "ignored by wildcard");

    let excludes = vec!["node_modules".to_string(), "*.log".to_string()];
    let result = compare_folders(&left, &right, Criterion::Size, &excludes).unwrap();

    assert_eq!(status_of(&result, "same.txt"), Status::Same);
    assert_eq!(status_of(&result, "diff.txt"), Status::Different);
    assert_eq!(status_of(&result, "only-left.txt"), Status::LeftOnly);
    assert_eq!(status_of(&result, "sub/only-right.txt"), Status::RightOnly);
    assert!(result
        .entries
        .iter()
        .all(|e| !e.rel.contains("node_modules")));
    assert!(result.entries.iter().all(|e| e.rel != "debug.log"));
    assert_eq!(result.summary.different, 1);
    assert_eq!(result.summary.left_only, 1);
    assert_eq!(result.summary.right_only, 2); // sub/ dir + sub/only-right.txt
}

#[test]
fn hash_criterion_catches_same_size_change() {
    let base = tmpdir("hash");
    let left = base.join("left");
    let right = base.join("right");
    write(&left.join("a.txt"), "AAAA");
    write(&right.join("a.txt"), "BBBB");

    let by_size = compare_folders(&left, &right, Criterion::Size, &[]).unwrap();
    assert_eq!(status_of(&by_size, "a.txt"), Status::Same);

    let by_hash = compare_folders(&left, &right, Criterion::Hash, &[]).unwrap();
    assert_eq!(status_of(&by_hash, "a.txt"), Status::Different);
}

#[test]
fn text_diff_pairs_changed_lines() {
    let left: Vec<String> = ["one", "two", "three", "four"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let right: Vec<String> = ["one", "TWO", "three", "five", "six"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let diff = diff_lines(&left, &right);
    assert_eq!(diff.same, 2); // one, three
    assert_eq!(diff.changed, 2); // two->TWO, four->five
    assert_eq!(diff.right_only, 1); // six
    assert_eq!(diff.left_only, 0);
    let changed: Vec<&DiffLine> = diff
        .lines
        .iter()
        .filter(|l| l.kind == DiffKind::Changed)
        .collect();
    assert_eq!(changed[0].left_text, "two");
    assert_eq!(changed[0].right_text, "TWO");
    assert_eq!(changed[0].left_no, Some(2));
    assert_eq!(changed[0].right_no, Some(2));
}

#[test]
fn sync_copies_missing_and_different_only() {
    let base = tmpdir("sync");
    let left = base.join("left");
    let right = base.join("right");
    write(&left.join("same.txt"), "same");
    write(&right.join("same.txt"), "same");
    write(&left.join("new.txt"), "brand new");
    write(&left.join("changed.txt"), "new content here");
    write(&right.join("changed.txt"), "old");
    write(&right.join("keep.txt"), "only on right, must stay");

    let plan = sync_plan(&left, &right, Direction::LeftToRight, Criterion::Size, &[]).unwrap();
    assert_eq!(
        plan.copy,
        vec!["changed.txt".to_string(), "new.txt".to_string()]
    );

    let mut progress_calls = 0;
    let report = sync_run(
        &left,
        &right,
        Direction::LeftToRight,
        Criterion::Size,
        &[],
        |done, total, _| {
            progress_calls += 1;
            assert!(done <= total);
        },
    )
    .unwrap();
    assert_eq!(report.copied, 2);
    assert!(report.errors.is_empty());
    assert!(progress_calls >= 3); // per file + final
    assert_eq!(
        fs::read_to_string(right.join("new.txt")).unwrap(),
        "brand new"
    );
    assert_eq!(
        fs::read_to_string(right.join("changed.txt")).unwrap(),
        "new content here"
    );
    // Sync never deletes destination-only files.
    assert_eq!(
        fs::read_to_string(right.join("keep.txt")).unwrap(),
        "only on right, must stay"
    );

    // After sync, left->right plan is empty.
    let plan2 = sync_plan(&left, &right, Direction::LeftToRight, Criterion::Hash, &[]).unwrap();
    assert!(plan2.copy.is_empty());
}
