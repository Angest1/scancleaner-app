//! Duplicate finder: what counts as a copy, the rule that one always stays, the hash cache and the
//! replacement by hard links. Everything happens in temporary folders.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

use scancleaner_lib::cleaner::executor::{execute_cleanup_plan, CleanupMode};
use scancleaner_lib::cleaner::guardrails::SandboxGuard;
use scancleaner_lib::duplicates::cache::HashCache;
use scancleaner_lib::duplicates::export::to_csv;
use scancleaner_lib::duplicates::files::{facts_at, open, FileKey, Share};
use scancleaner_lib::duplicates::hardlink;
use scancleaner_lib::duplicates::scan::{
    candidates, find, outermost, Cancelled, Candidate, Found, Group,
};
use scancleaner_lib::duplicates::select::{choose, plan, restrict, verify, Selection};
use scancleaner_lib::protection::{
    ProtectedEntry, ProtectionEngine, ProtectionOrigin, ProtectionType,
};
use scancleaner_lib::scanner::model::{FileSystemType, NodeFlags, NodeKind, ScanTree};
use tempfile::TempDir;

const SIZE: usize = 400 * 1024;

fn content(seed: u8) -> Vec<u8> {
    (0..SIZE)
        .map(|i| (i as u8).wrapping_mul(31) ^ seed)
        .collect()
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    path
}

fn cand(path: &Path) -> Candidate {
    Candidate {
        path: path.to_path_buf(),
        size: fs::metadata(path).unwrap().len(),
    }
}

/// Only the compiled rules, whatever the user of this machine protects.
fn engine() -> ProtectionEngine {
    ProtectionEngine::load_with_user_file(Path::new(r"Z:\no-such\protection.json"))
}

fn scan_with(paths: &[&PathBuf], cache: &mut HashCache) -> Found {
    find(
        paths.iter().map(|p| cand(p)).collect(),
        &engine(),
        cache,
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap()
}

fn scan(paths: &[&PathBuf]) -> Vec<Group> {
    scan_with(paths, &mut HashCache::default()).groups
}

fn paths_of(g: &Group) -> Vec<PathBuf> {
    g.members.iter().map(|m| m.path.clone()).collect()
}

fn pick(group: &Group, paths: &[&PathBuf]) -> Selection {
    Selection {
        group_id: group.id,
        paths: paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    }
}

fn planned(paths: &[&PathBuf]) -> HashSet<String> {
    paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn same_size_with_other_content_is_not_grouped() {
    let dir = TempDir::new().unwrap();
    // Same size and same three pieces of the partial hash: only the whole content tells them apart.
    let mut other = content(1);
    other[100 * 1024] ^= 0xff;
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &other);
    let c = write(dir.path(), "c.bin", &content(2));
    let d = write(dir.path(), r"x\d.bin", &content(1));
    let groups = scan(&[&a, &b, &c, &d]);
    assert_eq!(groups.len(), 1);
    assert_eq!(paths_of(&groups[0]), vec![a, d]);
    assert_eq!(groups[0].wasted(), SIZE as u64);
}

#[test]
fn groups_come_by_wasted_space() {
    let dir = TempDir::new().unwrap();
    let small: Vec<PathBuf> = (0..2)
        .map(|i| write(dir.path(), &format!("s{i}"), &content(1)))
        .collect();
    let big: Vec<PathBuf> = (0..3)
        .map(|i| write(dir.path(), &format!("b{i}"), &content(2)))
        .collect();
    let groups = scan(&[&small[0], &big[0], &small[1], &big[1], &big[2]]);
    assert_eq!(groups[0].wasted(), 2 * SIZE as u64);
    assert_eq!(groups[1].wasted(), SIZE as u64);
}

#[test]
fn hard_links_of_one_file_are_not_duplicates() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let link = dir.path().join("link.bin");
    fs::hard_link(&a, &link).unwrap();
    assert!(scan(&[&a, &link]).is_empty());
    let copy = write(dir.path(), "copy.bin", &content(1));
    let groups = scan(&[&a, &link, &copy]);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].members.len(), 2);
}

fn set_attributes(path: &Path, attributes: &str) {
    let ok = std::process::Command::new("attrib")
        .arg(attributes)
        .arg(path)
        .status()
        .unwrap();
    assert!(ok.success());
}

#[test]
fn offline_files_are_never_read() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    assert_eq!(scan(&[&a, &b]).len(), 1);
    set_attributes(&b, "+O");
    let found = scan_with(&[&a, &b], &mut HashCache::default());
    assert!(found.groups.is_empty());
    assert_eq!(found.unreadable, 1);
    assert!(open(&b, Share::All).is_err());
}

#[test]
fn the_index_stage_leaves_out_cloud_protected_small_and_linked_items() {
    let mut tree = ScanTree::new(PathBuf::from(r"D:\"), 1, FileSystemType::Ntfs);
    let mut add = |name: &str, kind: NodeKind, size: u64, flags: NodeFlags| {
        tree.add_child(0, name, kind, size, size, 0, flags)
    };
    add("ok.bin", NodeKind::File, 5000, NodeFlags::empty());
    add("small.bin", NodeKind::File, 10, NodeFlags::empty());
    add("cloud.bin", NodeKind::File, 5000, NodeFlags::CLOUD_ONLY);
    add(
        "recall.bin",
        NodeKind::File,
        5000,
        NodeFlags::RECALL_ON_OPEN,
    );
    add("offline.bin", NodeKind::File, 5000, NodeFlags::OFFLINE);
    add("prot.bin", NodeKind::File, 5000, NodeFlags::PROTECTED);
    add(
        "gone.bin",
        NodeKind::File,
        5000,
        NodeFlags::OPTIMISTIC_HIDDEN,
    );
    add(
        "ph.bin",
        NodeKind::CloudPlaceholder,
        5000,
        NodeFlags::empty(),
    );
    add("sym.bin", NodeKind::Symlink, 5000, NodeFlags::empty());
    let junction = add("junction", NodeKind::Junction, 0, NodeFlags::empty());
    tree.add_child(
        junction,
        "inside.bin",
        NodeKind::File,
        5000,
        5000,
        0,
        NodeFlags::empty(),
    );
    let mut out = Vec::new();
    candidates(&tree, 0, 1000, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].path, PathBuf::from(r"D:\ok.bin"));
}

#[test]
fn protected_and_system_paths_are_never_opened() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), r"keep\a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let mut engine = engine();
    engine.user_entries = vec![ProtectedEntry {
        id: "t".into(),
        patron: dir.path().join("keep").to_string_lossy().into_owned(),
        tipo: ProtectionType::CarpetaRecursiva,
        origen: ProtectionOrigin::Usuario,
        motivo: "test".into(),
        todas_las_unidades: false,
    }];
    let mut opened = Vec::new();
    let fake = |p: &str| Candidate {
        path: PathBuf::from(p),
        size: SIZE as u64,
    };
    let found = find(
        vec![
            cand(&a),
            cand(&b),
            fake(r"C:\Windows\x.bin"),
            fake(r"C:\Program Files\x.bin"),
        ],
        &engine,
        &mut HashCache::default(),
        &AtomicBool::new(false),
        &mut |p| opened.push(p.current),
    )
    .unwrap();
    assert!(found.groups.is_empty());
    assert!(opened.is_empty(), "{opened:?}");
}

#[test]
fn a_scan_stops_when_cancelled() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let got = find(
        vec![cand(&a), cand(&b)],
        &engine(),
        &mut HashCache::default(),
        &AtomicBool::new(true),
        &mut |_| {},
    );
    assert_eq!(got.err(), Some(Cancelled));
}

#[test]
fn a_changed_modification_time_invalidates_the_cached_hash() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let mut cache = HashCache::default();
    assert_eq!(scan_with(&[&a, &b], &mut cache).groups.len(), 1);

    // Same size, other content, same date as before: the cache is trusted.
    let before = fs::metadata(&b).unwrap().modified().unwrap();
    let set = |path: &Path, t: SystemTime| {
        fs::OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(t)
            .unwrap();
    };
    fs::write(&b, content(9)).unwrap();
    set(&b, before);
    assert_eq!(scan_with(&[&a, &b], &mut cache).groups.len(), 1);
    // With another date it is read again.
    set(&b, before + Duration::from_secs(5));
    assert!(scan_with(&[&a, &b], &mut cache).groups.is_empty());
}

#[test]
fn a_stale_hash_never_deletes_a_different_file() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let groups = scan(&[&a, &b]);
    let chosen = choose(&groups, &[pick(&groups[0], &[&b])]).unwrap();
    let before = fs::metadata(&b).unwrap().modified().unwrap();
    fs::write(&b, content(9)).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&b)
        .unwrap()
        .set_modified(before)
        .unwrap();
    let v = verify(&chosen, &planned(&[&b]), |_, _| {});
    assert!(v.approved.is_empty());
    assert_eq!(v.refused[0].reason, "[[errors.duplicates.changed]]");
}

#[test]
fn the_last_member_of_a_group_cannot_be_chosen() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let groups = scan(&[&a, &b]);
    let g = &groups[0];
    let err = |s: &[Selection]| choose(&groups, s).unwrap_err();
    assert_eq!(err(&[pick(g, &[&a, &b])]), "[[errors.duplicates.lastCopy]]");
    // Nor in two halves of the same request.
    assert_eq!(
        err(&[pick(g, &[&a]), pick(g, &[&b])]),
        "[[errors.duplicates.lastCopy]]"
    );
    let foreign = dir.path().join("other.bin");
    assert_eq!(
        err(&[pick(g, &[&foreign])]),
        "[[errors.duplicates.expired]]"
    );
    assert_eq!(err(&[]), "[[errors.duplicates.nothing]]");
}

#[test]
fn nothing_is_approved_if_the_copy_that_stays_is_gone_or_changed() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let groups = scan(&[&a, &b]);
    let chosen = choose(&groups, &[pick(&groups[0], &[&b])]).unwrap();
    fs::write(&a, content(7)).unwrap();
    assert!(verify(&chosen, &planned(&[&b]), |_, _| {})
        .approved
        .is_empty());
    fs::remove_file(&a).unwrap();
    let v = verify(&chosen, &planned(&[&b]), |_, _| {});
    assert!(v.approved.is_empty());
    assert_eq!(v.refused[0].reason, "[[errors.duplicates.keeperGone]]");
    // Nor if it became another name of the file that goes.
    fs::hard_link(&b, &a).unwrap();
    assert!(verify(&chosen, &planned(&[&b]), |_, _| {})
        .approved
        .is_empty());
    assert!(b.exists());
}

#[test]
fn the_copy_that_stays_is_held_until_the_deletion_ends() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let groups = scan(&[&a, &b]);
    let chosen = choose(&groups, &[pick(&groups[0], &[&b])]).unwrap();
    let v = verify(&chosen, &planned(&[&b]), |_, _| {});
    assert_eq!(v.approved, vec![b.clone()]);
    assert_eq!(v.locked(), 1);
    assert!(fs::remove_file(&a).is_err());
    assert!(fs::write(&a, b"x").is_err());
    fs::remove_file(&b).unwrap();
    drop(v);
    assert_eq!(fs::read(&a).unwrap(), content(1));
}

#[test]
fn the_usual_pipeline_deletes_only_what_was_approved() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), r"d\a.bin", &content(1));
    let b = write(dir.path(), r"d\b.bin", &content(1));
    let c = write(dir.path(), r"d\c.bin", &content(1));
    let groups = scan(&[&a, &b, &c]);
    let chosen = choose(&groups, &[pick(&groups[0], &[&b, &c])]).unwrap();
    let full = plan(&chosen, CleanupMode::Permanent).unwrap();
    assert_eq!(full.items.len(), 2);
    fs::write(&c, content(3)).unwrap();
    let v = verify(&chosen, &planned(&[&b, &c]), |_, _| {});
    let left = restrict(&full, &v.approved);
    assert_eq!(left.plan_id, full.plan_id);
    assert_eq!(left.items.len(), 1);
    let logs = dir.path().join("logs");
    let guard = SandboxGuard::new(dir.path());
    let res = execute_cleanup_plan(&left, true, Some(&logs), Some(&guard)).unwrap();
    assert_eq!(res.succeeded_count, 1, "{:?}", res.outcomes);
    assert!(a.exists() && !b.exists() && c.exists());
}

#[test]
fn a_protected_copy_never_enters_the_plan() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let mut groups = scan(&[&a, &b]);
    groups[0].members[1].path = PathBuf::from(r"C:\Windows\System32\config\SAM");
    let sam = groups[0].members[1].path.clone();
    let chosen = choose(&groups, &[pick(&groups[0], &[&sam])]).unwrap();
    let p = plan(&chosen, CleanupMode::RecycleBin).unwrap();
    assert!(p.items.is_empty());
    assert_eq!(p.blocked_items.len(), 1);
    let (items, blocked) = hardlink::plan(&chosen);
    assert!(items.is_empty());
    assert_eq!(blocked.len(), 1);
}

fn key(path: &Path) -> FileKey {
    facts_at(path).unwrap().key
}

#[test]
fn a_hard_link_replaces_the_copy_and_leaves_nothing_behind() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let groups = scan(&[&a, &b]);
    let chosen = choose(&groups, &[pick(&groups[0], &[&b])]).unwrap();
    let (items, blocked) = hardlink::plan(&chosen);
    assert!(blocked.is_empty(), "{blocked:?}");
    let going = HashSet::from([key(&b)]);
    hardlink::replace(&items[0], &going).unwrap();
    assert_eq!(key(&a), key(&b));
    assert_eq!(fs::read(&b).unwrap(), content(1));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    // Run again, the copy is no longer the file of the scan.
    assert!(hardlink::replace(&items[0], &going).is_err());
}

#[test]
fn a_hard_link_between_volumes_is_refused() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let mut groups = scan(&[&a, &b]);
    for m in &mut groups[0].members {
        if m.path == a {
            m.facts.key.volume ^= 1;
        }
    }
    let chosen = choose(&groups, &[pick(&groups[0], &[&b])]).unwrap();
    let (items, blocked) = hardlink::plan(&chosen);
    assert!(items.is_empty());
    assert_eq!(blocked[0].1, "[[errors.duplicates.otherVolume]]");
}

#[test]
fn a_hard_link_is_refused_if_anything_changed_and_the_copy_keeps_its_content() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let groups = scan(&[&a, &b]);
    let chosen = choose(&groups, &[pick(&groups[0], &[&b])]).unwrap();
    let (items, _) = hardlink::plan(&chosen);
    let going = HashSet::from([key(&b)]);
    let refused = |why: &str| {
        let got = hardlink::replace(&items[0], &going);
        assert!(got.is_err(), "{why}");
        assert_ne!(key(&a), key(&b), "{why}");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2, "{why}");
    };

    fs::write(&b, content(5)).unwrap();
    refused("other content");
    assert_eq!(fs::read(&b).unwrap(), content(5));
    fs::write(&b, content(1)).unwrap();

    fs::write(format!("{}:note", b.display()), b"hidden").unwrap();
    refused("another stream");
    fs::remove_file(format!("{}:note", b.display())).unwrap();

    set_attributes(&b, "+R");
    refused("read only");
    set_attributes(&b, "-R");

    // Somebody else has it open without sharing: the rename fails and the copy stays.
    let held = open(&b, Share::ReadOnly).unwrap();
    refused("in use");
    drop(held);

    hardlink::replace(&items[0], &going).unwrap();
    assert_eq!(key(&a), key(&b));
}

#[test]
fn a_folder_inside_another_is_searched_once() {
    let roots: Vec<String> = [r"D:\x\y", r"d:\X", r"D:\xy"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let got = outermost(&roots);
    assert_eq!(got.len(), 2);
    assert!(got.contains(&PathBuf::from(r"D:\xy")));
}

#[test]
fn the_export_has_a_line_per_copy_and_no_formulas() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b,1.bin", &content(1));
    let mut groups = scan(&[&a, &b]);
    groups[0].members[0].path = PathBuf::from("=cmd");
    let csv = to_csv(&groups);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[1].contains(",'=cmd,"));
    assert!(lines[2].contains("b,1.bin\""));
}

/// `cargo test --release --test duplicates_tests -- --ignored --nocapture`
#[test]
#[ignore = "measurement for docs/PERFORMANCE.md"]
fn measure_a_synthetic_set() {
    let dir = TempDir::new().unwrap();
    let mut files = Vec::new();
    for i in 0..400u32 {
        // 200 pairs of 4 MB and 1600 files of the same size that only the partial hash reads.
        let mut bytes = vec![0u8; 4 << 20];
        let seed = i / 2;
        for (n, c) in bytes.chunks_mut(4).enumerate() {
            c.copy_from_slice(&(seed ^ n as u32).wrapping_mul(2_654_435_761).to_le_bytes());
        }
        files.push(cand(&write(dir.path(), &format!("p{i}"), &bytes)));
        for k in 0..4u32 {
            bytes[..4].copy_from_slice(&(1_000_000 + i * 4 + k).to_le_bytes());
            files.push(cand(&write(dir.path(), &format!("u{i}-{k}"), &bytes)));
        }
    }
    let mut cache = HashCache::default();
    for pass in ["first", "cached"] {
        let t = std::time::Instant::now();
        let found = find(
            files.clone(),
            &engine(),
            &mut cache,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        println!(
            "{pass}: {} files, {} groups, {:?}",
            files.len(),
            found.groups.len(),
            t.elapsed()
        );
    }
}

#[test]
fn a_hard_link_is_refused_when_owner_access_list_or_download_mark_differ() {
    let dir = TempDir::new().unwrap();
    let a = write(dir.path(), "a.bin", &content(1));
    let b = write(dir.path(), "b.bin", &content(1));
    let groups = scan(&[&a, &b]);
    let chosen = choose(&groups, &[pick(&groups[0], &[&b])]).unwrap();
    let going = HashSet::from([key(&b)]);

    // A download mark on the copy only: the preview says why, nothing is planned.
    let zone = format!("{}:Zone.Identifier", b.display());
    fs::write(&zone, b"[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
    let (items, blocked) = hardlink::plan(&chosen);
    assert!(items.is_empty());
    assert_eq!(blocked[0].1, "[[errors.duplicates.otherZone]]");
    fs::remove_file(&zone).unwrap();

    // Planned while alike; the access list of the copy changes before the run.
    let (items, blocked) = hardlink::plan(&chosen);
    assert!(blocked.is_empty(), "{blocked:?}");
    let ok = std::process::Command::new("icacls")
        .arg(&b)
        .args(["/grant", "*S-1-1-0:(R)"])
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok);
    assert_eq!(
        hardlink::replace(&items[0], &going).unwrap_err(),
        "[[errors.duplicates.otherSecurity]]"
    );
    assert_ne!(key(&a), key(&b));
    assert_eq!(fs::read(&b).unwrap(), content(1));
    let (items, blocked) = hardlink::plan(&chosen);
    assert!(items.is_empty());
    assert_eq!(blocked[0].1, "[[errors.duplicates.otherSecurity]]");
}
