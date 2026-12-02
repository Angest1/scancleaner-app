//! `scan` and `duplicates`.

use serde::Serialize;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use super::args::{DuplicatesArgs, ScanArgs};
use super::target::{load, resolve_export, resolve_folder, Loaded};
use super::{human_bytes, print_json, Failure, OK, PARTIAL};
use crate::duplicates::cache::{default_cache_path, HashCache};
use crate::duplicates::export::unix_seconds;
use crate::duplicates::scan::{candidates, find, Group};
use crate::export::{self, Entry, Format};
use crate::protection::ProtectionEngine;
use crate::scanner::model::{NodeFlags, NodeId, NodeKind, ScanTree};

const SCHEMA: u32 = 1;
/// Rows printed when the user asks for neither `--top` nor a file.
const DEFAULT_TOP: usize = 20;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanReport<'a> {
    schema_version: u32,
    command: &'static str,
    target: String,
    /// `index` (the saved index was current) or `scan`.
    source: &'static str,
    partial: bool,
    access_denied: u64,
    total_bytes: u64,
    allocated_bytes: u64,
    file_count: u64,
    entries: &'a [Entry],
    exported_to: Option<String>,
}

/// Size on disk of a path according to the index in memory.
fn index_allocated(tree: &ScanTree, path: &Path) -> Option<u64> {
    tree.find_node_by_path(path)
        .map(|n| tree.allocated_size[n as usize])
}

fn hidden() -> NodeFlags {
    NodeFlags::TOMBSTONE | NodeFlags::OPTIMISTIC_HIDDEN | NodeFlags::PENDING_TRASH
}

/// What lies up to `depth` levels under `root` and is at least `min_size` big, the biggest first.
pub fn list_entries(
    tree: &ScanTree,
    root: NodeId,
    depth: u32,
    min_size: u64,
    top: Option<usize>,
) -> Vec<Entry> {
    let mut found: Vec<NodeId> = Vec::new();
    let mut level = vec![root];
    for _ in 0..depth {
        let mut next = Vec::new();
        for dir in level {
            for child in tree.children_iter(dir) {
                if tree.flags_of(child).intersects(hidden()) {
                    continue;
                }
                if tree.kind_of(child) == NodeKind::Dir {
                    next.push(child);
                }
                if tree.logical_size[child as usize] >= min_size {
                    found.push(child);
                }
            }
        }
        level = next;
    }
    let mut entries: Vec<Entry> = found
        .into_iter()
        .map(|n| export::entry_of(tree, n))
        .collect();
    entries.sort_by(|a, b| {
        b.allocated_bytes
            .cmp(&a.allocated_bytes)
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
            .then_with(|| a.path.cmp(&b.path))
    });
    if let Some(n) = top {
        entries.truncate(n);
    }
    entries
}

fn write_export(
    path: &std::path::Path,
    format: Format,
    entries: &[Entry],
) -> Result<String, Failure> {
    export::write_new(path, entries, format).map_err(Failure::error)?;
    Ok(path.to_string_lossy().into_owned())
}

pub fn scan(args: &ScanArgs) -> Result<i32, Failure> {
    let folder = resolve_folder(&args.target).map_err(Failure::usage)?;
    let export_to = args
        .export
        .as_deref()
        .map(resolve_export)
        .transpose()
        .map_err(Failure::usage)?;
    let Loaded {
        tree,
        root,
        from_index,
    } = load(&folder, |_| {}).map_err(Failure::error)?;

    let top = args.top.or(if export_to.is_some() || args.json {
        None
    } else {
        Some(DEFAULT_TOP)
    });
    let entries = list_entries(&tree, root, args.depth, args.min_size, top);
    let exported_to = match &export_to {
        Some((path, format)) => Some(write_export(path, *format, &entries)?),
        None => None,
    };
    let denied = tree
        .stats
        .access_denied_count
        .max(tree.access_denied.len() as u64);
    let partial = denied > 0;
    let (total, allocated, files) = (
        tree.logical_size[root as usize],
        tree.allocated_size[root as usize],
        u64::from(tree.file_count[root as usize]),
    );
    let source = if from_index { "index" } else { "scan" };
    if args.json {
        print_json(&ScanReport {
            schema_version: SCHEMA,
            command: "scan",
            target: folder.to_string_lossy().into_owned(),
            source,
            partial,
            access_denied: denied,
            total_bytes: total,
            allocated_bytes: allocated,
            file_count: files,
            entries: &entries,
            exported_to,
        });
    } else {
        println!(
            "{}",
            crate::t!(
                "cli.scan.summary",
                path = folder.display(),
                size = crate::i18n::bytes(total),
                allocated = crate::i18n::bytes(allocated),
                count = crate::i18n::count(files),
                source = if from_index {
                    crate::msg!("cli.source.index")
                } else {
                    crate::msg!("cli.source.scan")
                }
            )
        );
        for e in &entries {
            let mark = if e.kind == "folder" { "\\" } else { "" };
            println!(
                "{:>10}  {}{mark}",
                human_bytes(e.allocated_bytes.unwrap_or(0)),
                e.path
            );
        }
        if let Some(path) = exported_to {
            println!("{}", crate::t!("cli.exported", path = path));
        }
        if partial {
            eprintln!(
                "{}",
                crate::t!("cli.scan.denied", count = crate::i18n::count(denied))
            );
        }
    }
    Ok(if partial { PARTIAL } else { OK })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DuplicateMember {
    path: String,
    modified_utc: String,
    hard_links: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DuplicateGroup {
    id: u32,
    size_bytes: u64,
    wasted_bytes: u64,
    members: Vec<DuplicateMember>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DuplicatesReport {
    schema_version: u32,
    command: &'static str,
    target: String,
    source: &'static str,
    partial: bool,
    unreadable: u64,
    wasted_bytes: u64,
    groups: Vec<DuplicateGroup>,
    exported_to: Option<String>,
}

fn modified_utc(filetime: u64) -> String {
    chrono::DateTime::from_timestamp(unix_seconds(filetime), 0)
        .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

/// One row per copy, with the columns of every export and the group. `allocated` is what the
/// index or the system says of a path; `None` when it does not say.
pub fn group_entries(groups: &[Group], allocated: &dyn Fn(&Path) -> Option<u64>) -> Vec<Entry> {
    groups
        .iter()
        .flat_map(|g| g.members.iter().map(move |m| (g.id + 1, m)))
        .map(|(group, m)| {
            let name = m
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Entry::new(
                m.path.to_string_lossy().into_owned(),
                name,
                m.facts.size,
                allocated(&m.path),
                unix_seconds(m.facts.modified),
                &export::category_of_path(&m.path),
                false,
            )
            .in_group(group)
        })
        .collect()
}

pub fn duplicates(args: &DuplicatesArgs) -> Result<i32, Failure> {
    let folder = resolve_folder(&args.folder).map_err(Failure::usage)?;
    let export_to = args
        .export
        .as_deref()
        .map(resolve_export)
        .transpose()
        .map_err(Failure::usage)?;
    let Loaded {
        tree,
        root,
        from_index,
    } = load(&folder, |_| {}).map_err(Failure::error)?;
    let mut files = Vec::new();
    candidates(&tree, root, args.min_size, &mut files);

    let cache_path = default_cache_path();
    let mut cache = HashCache::load(&cache_path);
    let found = find(
        files,
        &ProtectionEngine::load_default(),
        &mut cache,
        &AtomicBool::new(false),
        &mut |_| {},
    );
    let _ = cache.save(&cache_path);
    let Ok(found) = found else {
        return Err(Failure::error(crate::msg!("cli.error.cancelled")));
    };
    let exported_to = match &export_to {
        Some((path, format)) => Some(write_export(
            path,
            *format,
            &group_entries(&found.groups, &|p| index_allocated(&tree, p)),
        )?),
        None => None,
    };
    let wasted: u64 = found.groups.iter().map(Group::wasted).sum();
    // Files that could not be read may hide copies: the answer is not complete.
    let partial = found.unreadable > 0;
    let source = if from_index { "index" } else { "scan" };
    if args.json {
        print_json(&DuplicatesReport {
            schema_version: SCHEMA,
            command: "duplicates",
            target: folder.to_string_lossy().into_owned(),
            source,
            partial,
            unreadable: found.unreadable,
            wasted_bytes: wasted,
            groups: found
                .groups
                .iter()
                .map(|g| DuplicateGroup {
                    id: g.id + 1,
                    size_bytes: g.size,
                    wasted_bytes: g.wasted(),
                    members: g
                        .members
                        .iter()
                        .map(|m| DuplicateMember {
                            path: m.path.to_string_lossy().into_owned(),
                            modified_utc: modified_utc(m.facts.modified),
                            hard_links: m.facts.links,
                        })
                        .collect(),
                })
                .collect(),
            exported_to,
        });
    } else {
        println!(
            "{}",
            crate::t!(
                "cli.duplicates.summary",
                count = crate::i18n::count(found.groups.len()),
                wasted = crate::i18n::bytes(wasted)
            )
        );
        for g in &found.groups {
            println!(
                "{}",
                crate::t!(
                    "cli.duplicates.group",
                    id = g.id + 1,
                    size = crate::i18n::bytes(g.size),
                    count = crate::i18n::count(g.members.len())
                )
            );
            for m in &g.members {
                println!("    {}", m.path.display());
            }
        }
        if let Some(path) = exported_to {
            println!("{}", crate::t!("cli.exported", path = path));
        }
        if partial {
            eprintln!(
                "{}",
                crate::t!(
                    "cli.duplicates.unreadable",
                    count = crate::i18n::count(found.unreadable)
                )
            );
        }
    }
    Ok(if partial { PARTIAL } else { OK })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::{scan_directory_with_options, ScanOptions};
    use std::sync::Arc;

    fn tree_of(dir: &std::path::Path) -> ScanTree {
        scan_directory_with_options(
            dir.to_path_buf(),
            ScanOptions {
                include_ads: false,
                prefer_mft: false,
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )
    }

    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path();
        std::fs::create_dir_all(p.join("sub").join("deep")).unwrap();
        std::fs::write(p.join("big.bin"), vec![1u8; 100_000]).unwrap();
        std::fs::write(p.join("small.txt"), b"hi").unwrap();
        std::fs::write(p.join("sub").join("medio ñ.mp3"), vec![2u8; 20_000]).unwrap();
        std::fs::write(p.join("sub").join("deep").join("x.rs"), vec![3u8; 5_000]).unwrap();
        dir
    }

    #[test]
    fn depth_min_size_and_top_shape_the_listing() {
        let dir = fixture();
        let tree = tree_of(dir.path());
        let names = |e: &[Entry]| e.iter().map(|e| e.name.clone()).collect::<Vec<_>>();

        let one = list_entries(&tree, 0, 1, 0, None);
        assert_eq!(names(&one), ["big.bin", "sub", "small.txt"]);
        assert_eq!(one[1].kind, "folder");
        assert_eq!(one[0].category, "other");

        let deep = list_entries(&tree, 0, 3, 0, None);
        assert_eq!(deep.len(), 6);
        assert!(deep
            .iter()
            .any(|e| e.name == "x.rs" && e.category == "code"));
        assert!(deep
            .iter()
            .any(|e| e.name == "medio ñ.mp3" && e.category == "audio"));

        let big = list_entries(&tree, 0, 3, 10_000, None);
        assert!(big.iter().all(|e| e.size_bytes >= 10_000));
        assert_eq!(big.len(), 3);

        assert_eq!(names(&list_entries(&tree, 0, 3, 0, Some(1))), ["big.bin"]);
    }

    #[test]
    fn duplicates_are_found_and_listed_as_rows() {
        let dir = fixture();
        let copy = dir.path().join("sub").join("copy.bin");
        std::fs::copy(dir.path().join("big.bin"), &copy).unwrap();
        let tree = tree_of(dir.path());
        let mut files = Vec::new();
        candidates(&tree, 0, 1_000, &mut files);
        let found = find(
            files,
            &ProtectionEngine::load_default(),
            &mut HashCache::default(),
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(found.groups.len(), 1);
        let rows = group_entries(&found.groups, &|p| index_allocated(&tree, p));
        assert_eq!(rows.len(), 2);
        assert!(rows
            .iter()
            .all(|r| r.group == Some(1) && r.allocated_bytes.is_some()));
        let unknown = group_entries(&found.groups, &|_| None);
        assert!(unknown.iter().all(|r| r.allocated_bytes.is_none()));
        assert!(rows
            .iter()
            .all(|r| r.size_bytes == 100_000 && r.kind == "file"));
    }

    #[test]
    fn a_scan_writes_the_export_once_and_never_over_a_file() {
        let dir = fixture();
        let out = tempfile::TempDir::new().unwrap();
        let file = out.path().join("r.csv");
        let args = ScanArgs {
            target: dir.path().to_string_lossy().into_owned(),
            export: Some(file.clone()),
            min_size: 0,
            top: None,
            depth: 1,
            json: true,
        };
        assert_eq!(scan(&args).ok(), Some(OK));
        let text = std::fs::read(&file).unwrap();
        assert_eq!(&text[..3], b"\xEF\xBB\xBF");
        assert!(String::from_utf8_lossy(&text).contains("big.bin"));
        // The second time the file is there: argument error, and the file is untouched.
        let again = scan(&args);
        assert_eq!(again.err().map(|f| f.code), Some(super::super::USAGE));
        assert_eq!(std::fs::read(&file).unwrap(), text);
    }

    #[test]
    fn the_json_reports_are_valid_and_keep_their_fields() {
        let dir = fixture();
        let tree = tree_of(dir.path());
        let entries = list_entries(&tree, 0, 1, 0, None);
        let scan = serde_json::to_string_pretty(&ScanReport {
            schema_version: SCHEMA,
            command: "scan",
            target: "T".into(),
            source: "scan",
            partial: false,
            access_denied: 0,
            total_bytes: 1,
            allocated_bytes: 2,
            file_count: 3,
            entries: &entries,
            exported_to: None,
        })
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&scan).unwrap();
        for key in [
            "schemaVersion",
            "command",
            "target",
            "source",
            "partial",
            "accessDenied",
            "totalBytes",
            "allocatedBytes",
            "fileCount",
            "entries",
            "exportedTo",
        ] {
            assert!(v.get(key).is_some(), "{key}");
        }
        assert_eq!(v["entries"][0]["name"], "big.bin");
        let dup = serde_json::to_string(&DuplicatesReport {
            schema_version: SCHEMA,
            command: "duplicates",
            target: "T".into(),
            source: "index",
            partial: false,
            unreadable: 0,
            wasted_bytes: 5,
            groups: vec![DuplicateGroup {
                id: 1,
                size_bytes: 5,
                wasted_bytes: 5,
                members: vec![DuplicateMember {
                    path: r"C:\a".into(),
                    modified_utc: modified_utc(133_000_000_000_000_000),
                    hard_links: 1,
                }],
            }],
            exported_to: None,
        })
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&dup).unwrap();
        assert_eq!(v["groups"][0]["members"][0]["hardLinks"], 1);
        assert_eq!(v["wastedBytes"], 5);
    }
}
