//! Search over the index in memory: each filter alone, combined, dates, order, cancellation and
//! what happens with protected paths. Trees are built by hand or from a temporary folder.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use scancleaner_lib::categorizer::RulesConfig;
use scancleaner_lib::cleaner::executor::{
    build_cleanup_plan, CleanupMode, CleanupTargetInput, PreviewCleanupRequest,
};
use scancleaner_lib::protection::{
    ProtectedEntry, ProtectionEngine, ProtectionOrigin, ProtectionType,
};
use scancleaner_lib::scanner::derived::DerivedBuildContext;
use scancleaner_lib::scanner::fallback_walk::{
    reconcile_subtree_fallback, reconcile_watcher_path, walk_tree_work_stealing,
};
use scancleaner_lib::scanner::model::{
    FileSystemType, NodeFlags, NodeId, NodeKind, ScanTree, TypeCategory,
};
use scancleaner_lib::search::query::{
    KindFilter, ModifiedFilter, NameFilter, NameMode, RelativeSpan, RelativeUnit, SearchError,
    SortKey, SortSpec,
};
use scancleaner_lib::search::{run, Cancelled, Outcome, SearchQuery, MAX_ROWS};
use tempfile::TempDir;

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 3_600;
const DAY: i64 = 86_400;
const YEAR: i64 = 365 * DAY;
const MB: u64 = 1024 * 1024;

struct Fixture {
    tree: ScanTree,
}

impl Fixture {
    fn file(
        &mut self,
        parent: NodeId,
        name: &str,
        size: u64,
        ts: i64,
        cat: TypeCategory,
    ) -> NodeId {
        self.file_with(parent, name, size, ts, cat, NodeFlags::empty())
    }

    fn file_with(
        &mut self,
        parent: NodeId,
        name: &str,
        size: u64,
        ts: i64,
        cat: TypeCategory,
        flags: NodeFlags,
    ) -> NodeId {
        let id = self
            .tree
            .add_child(parent, name, NodeKind::File, size, size, ts, flags);
        self.tree.set_type_cat(id, cat);
        id
    }

    fn dir(&mut self, parent: NodeId, name: &str) -> NodeId {
        self.tree
            .add_child(parent, name, NodeKind::Dir, 0, 0, 0, NodeFlags::empty())
    }

    fn search(&self, q: &SearchQuery) -> Outcome {
        search_trees(&[&self.tree], q)
    }

    /// Names of the rows, in order.
    fn names(&self, q: &SearchQuery) -> Vec<String> {
        self.search(q)
            .rows
            .iter()
            .map(|h| self.tree.node_name(h.node).to_string())
            .collect()
    }

    /// Names of the rows, ignoring the order.
    fn found(&self, q: &SearchQuery) -> Vec<String> {
        let mut names = self.names(q);
        names.sort();
        names
    }
}

fn search_trees(trees: &[&ScanTree], q: &SearchQuery) -> Outcome {
    let compiled = q.compile(NOW).expect("the query is valid");
    run(trees, q, &compiled, &AtomicBool::new(false)).expect("not cancelled")
}

/// ```text
/// C:\
///   Users\angelo\Downloads\  setup.exe 80 MB (2 years old), Photo.JPG 4 MB (2 h), notes.txt 1 KB
///   Users\angelo\Documents\  report.docx 2 MB (30 days), report2.docx 3 MB (1 h), archive.zip 200 MB
///   Users\angelo\Cloud\      remote.bin 9 MB (cloud), packed.dat 1 MB (compressed)
///   Work\node_modules\       left-pad.js 1 KB
/// ```
fn fixture() -> Fixture {
    let mut f = Fixture {
        tree: ScanTree::new("C:\\".into(), 1, FileSystemType::Ntfs),
    };
    let users = f.dir(0, "Users");
    let angelo = f.dir(users, "angelo");
    let downloads = f.dir(angelo, "Downloads");
    let documents = f.dir(angelo, "Documents");
    let cloud = f.dir(angelo, "Cloud");
    let work = f.dir(0, "Work");
    let modules = f.dir(work, "node_modules");

    f.file(
        downloads,
        "setup.exe",
        80 * MB,
        NOW - 2 * YEAR,
        TypeCategory::Executables,
    );
    f.file(
        downloads,
        "Photo.JPG",
        4 * MB,
        NOW - 2 * HOUR,
        TypeCategory::Image,
    );
    f.file(
        downloads,
        "notes.txt",
        1024,
        NOW - 3 * DAY,
        TypeCategory::Documents,
    );
    f.file(
        documents,
        "report.docx",
        2 * MB,
        NOW - 30 * DAY,
        TypeCategory::Documents,
    );
    f.file(
        documents,
        "report2.docx",
        3 * MB,
        NOW - HOUR,
        TypeCategory::Documents,
    );
    f.file(
        documents,
        "archive.zip",
        200 * MB,
        NOW - YEAR - DAY,
        TypeCategory::Archives,
    );
    f.file_with(
        cloud,
        "remote.bin",
        9 * MB,
        NOW - 5 * DAY,
        TypeCategory::Other,
        NodeFlags::CLOUD_ONLY,
    );
    f.file_with(
        cloud,
        "packed.dat",
        MB,
        NOW - 5 * DAY,
        TypeCategory::Other,
        NodeFlags::COMPRESSED,
    );
    f.file(
        modules,
        "left-pad.js",
        512,
        NOW - 400 * DAY,
        TypeCategory::Code,
    );
    f.tree.aggregate_bottom_up();
    f
}

fn name_query(text: &str, mode: NameMode) -> SearchQuery {
    SearchQuery {
        name: NameFilter {
            text: text.to_string(),
            mode,
        },
        ..Default::default()
    }
}

fn sorted(v: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = v.iter().map(|s| s.to_string()).collect();
    out.sort();
    out
}

// ---------------------------------------------------------------------------------------------
// Each filter on its own
// ---------------------------------------------------------------------------------------------

#[test]
fn name_contains_ignores_case() {
    let f = fixture();
    assert_eq!(
        f.found(&name_query("REPORT", NameMode::Contains)),
        sorted(&["report.docx", "report2.docx"])
    );
    assert_eq!(
        f.found(&name_query("photo", NameMode::Contains)),
        sorted(&["Photo.JPG"])
    );
    assert!(f
        .found(&name_query("nothing like this", NameMode::Contains))
        .is_empty());
}

#[test]
fn name_wildcards_fit_the_whole_name() {
    let f = fixture();
    assert_eq!(
        f.found(&name_query("*.docx", NameMode::Wildcard)),
        sorted(&["report.docx", "report2.docx"])
    );
    assert_eq!(
        f.found(&name_query("report?.docx", NameMode::Wildcard)),
        sorted(&["report2.docx"])
    );
    // No stars: the name has to be that one.
    assert!(f
        .found(&name_query("report", NameMode::Wildcard))
        .is_empty());
    assert_eq!(
        f.found(&name_query("NOTES.TXT", NameMode::Wildcard)),
        sorted(&["notes.txt"])
    );
}

#[test]
fn extension_and_category() {
    let f = fixture();
    let by_ext = |exts: &[&str]| SearchQuery {
        extensions: exts.iter().map(|e| e.to_string()).collect(),
        ..Default::default()
    };
    assert_eq!(f.found(&by_ext(&["jpg"])), sorted(&["Photo.JPG"]));
    assert_eq!(
        f.found(&by_ext(&[".DOCX", "*.zip"])),
        sorted(&["archive.zip", "report.docx", "report2.docx"])
    );
    // A folder never has an extension, even when its name has a dot.
    let mut dotted = fixture();
    dotted.dir(0, "photos.jpg");
    dotted.tree.aggregate_bottom_up();
    assert_eq!(dotted.found(&by_ext(&["jpg"])), sorted(&["Photo.JPG"]));

    let by_cat = SearchQuery {
        categories: vec![TypeCategory::Documents, TypeCategory::Archives],
        ..Default::default()
    };
    assert_eq!(
        f.found(&by_cat),
        sorted(&["archive.zip", "notes.txt", "report.docx", "report2.docx"])
    );
}

#[test]
fn size_range_uses_both_limits_included() {
    let f = fixture();
    let range = |min: Option<u64>, max: Option<u64>| SearchQuery {
        min_bytes: min,
        max_bytes: max,
        kind: KindFilter::File,
        ..Default::default()
    };
    assert_eq!(
        f.found(&range(Some(80 * MB), None)),
        sorted(&["archive.zip", "setup.exe"])
    );
    assert_eq!(
        f.found(&range(Some(2 * MB), Some(4 * MB))),
        sorted(&["Photo.JPG", "report.docx", "report2.docx"])
    );
    assert_eq!(
        f.found(&range(None, Some(1024))),
        sorted(&["left-pad.js", "notes.txt"])
    );
}

#[test]
fn kind_separates_files_and_folders() {
    let f = fixture();
    let kind = |kind| SearchQuery {
        kind,
        name: NameFilter {
            text: "o".into(),
            mode: NameMode::Contains,
        },
        ..Default::default()
    };
    let folders = f.found(&kind(KindFilter::Folder));
    assert_eq!(
        folders,
        sorted(&[
            "Cloud",
            "Documents",
            "Downloads",
            "Work",
            "angelo",
            "node_modules"
        ])
    );
    let files = f.found(&kind(KindFilter::File));
    assert!(files.contains(&"notes.txt".to_string()) && !files.contains(&"Cloud".to_string()));
    let any = f.found(&kind(KindFilter::Any));
    assert_eq!(any.len(), folders.len() + files.len());
}

#[test]
fn attributes_are_three_state() {
    let f = fixture();
    let attrs = |cloud, compressed| SearchQuery {
        cloud,
        compressed,
        kind: KindFilter::File,
        ..Default::default()
    };
    assert_eq!(f.found(&attrs(Some(true), None)), sorted(&["remote.bin"]));
    assert_eq!(f.found(&attrs(None, Some(true))), sorted(&["packed.dat"]));
    assert_eq!(f.found(&attrs(Some(false), Some(false))).len(), 7);
    assert!(f.found(&attrs(Some(true), Some(true))).is_empty());
}

#[test]
fn a_cloud_placeholder_counts_as_cloud() {
    let mut f = fixture();
    let id = f.tree.add_child(
        0,
        "placeholder.docx",
        NodeKind::CloudPlaceholder,
        10,
        10,
        NOW,
        NodeFlags::empty(),
    );
    assert!(id > 0);
    f.tree.aggregate_bottom_up();
    let q = SearchQuery {
        cloud: Some(true),
        ..Default::default()
    };
    assert_eq!(f.found(&q), sorted(&["placeholder.docx", "remote.bin"]));
}

#[test]
fn path_include_and_exclude() {
    let f = fixture();
    let paths = |include: &[&str], exclude: &[&str]| SearchQuery {
        path_include: include.iter().map(|s| s.to_string()).collect(),
        path_exclude: exclude.iter().map(|s| s.to_string()).collect(),
        kind: KindFilter::File,
        ..Default::default()
    };
    assert_eq!(
        f.found(&paths(&["users/angelo/downloads"], &[])),
        sorted(&["Photo.JPG", "notes.txt", "setup.exe"])
    );
    assert_eq!(
        f.found(&paths(&["node_modules"], &[])),
        sorted(&["left-pad.js"])
    );
    // Either of the included pieces is enough.
    assert_eq!(
        f.found(&paths(&["\\Cloud\\", "node_modules"], &[])),
        sorted(&["left-pad.js", "packed.dat", "remote.bin"])
    );
    // Excluding wins, and also covers what sits inside the folder.
    let everything_but = f.found(&paths(&[], &["NODE_MODULES", "\\Documents"]));
    assert!(!everything_but.contains(&"left-pad.js".to_string()));
    assert!(!everything_but.contains(&"report.docx".to_string()));
    assert_eq!(everything_but.len(), 5);
    assert!(f.found(&paths(&["downloads"], &["downloads"])).is_empty());
}

/// The path of a node, built the slow way.
fn full_path(tree: &ScanTree, node: NodeId) -> String {
    let mut parts = Vec::new();
    let mut cur = node;
    while cur != 0 {
        parts.push(tree.node_name(cur).to_string());
        cur = tree.parent[cur as usize];
    }
    parts.reverse();
    format!("C:\\{}", parts.join("\\"))
}

#[test]
fn the_path_filter_gives_the_same_answer_as_building_every_path() {
    let mut f = fixture();
    let year = f.dir(0, "A\u{f1}o");
    let cache = f.dir(year, "cach\u{e9}");
    f.file(cache, "deep.TMP", 5, NOW, TypeCategory::Other);
    f.file(year, "top.txt", 5, NOW, TypeCategory::Other);
    let cases: [(&[&str], &[&str]); 9] = [
        (&["users\\angelo"], &[]),
        // A fragment that starts in the parent's path and ends in the name.
        (&["gelo\\dow", "ork\\node"], &[]),
        (&["s\\setup", "\\n"], &["documents"]),
        (&[], &["downloads", "node_modules"]),
        (&["angelo"], &["\\cloud\\"]),
        (&["c:\\wo"], &[]),
        (&["x"], &[]),
        // Not ASCII: the path is built for them.
        (&["a\u{f1}o\\cach"], &[]),
        (&["\u{c9}"], &["top"]),
    ];
    for (include, exclude) in cases {
        let q = SearchQuery {
            path_include: include.iter().map(|s| s.to_string()).collect(),
            path_exclude: exclude.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let compiled = q.compile(NOW).unwrap();
        let inc: Vec<String> = include.iter().map(|s| s.to_lowercase()).collect();
        let exc: Vec<String> = exclude.iter().map(|s| s.to_lowercase()).collect();
        let mut expected: Vec<NodeId> = (1..f.tree.len() as NodeId)
            .filter(|&n| {
                let path = full_path(&f.tree, n).to_lowercase();
                let has = |pieces: &[String]| pieces.iter().any(|p| path.contains(p));
                (inc.is_empty() || has(&inc)) && !has(&exc)
            })
            .collect();
        let mut found: Vec<NodeId> = run(&[&f.tree], &q, &compiled, &AtomicBool::new(false))
            .unwrap()
            .rows
            .iter()
            .map(|h| h.node)
            .collect();
        expected.sort_unstable();
        found.sort_unstable();
        assert_eq!(found, expected, "include {include:?}, exclude {exclude:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Dates
// ---------------------------------------------------------------------------------------------

fn dated(modified: ModifiedFilter) -> SearchQuery {
    SearchQuery {
        modified,
        kind: KindFilter::File,
        ..Default::default()
    }
}

fn span(amount: u32, unit: RelativeUnit) -> Option<RelativeSpan> {
    Some(RelativeSpan { amount, unit })
}

#[test]
fn absolute_dates_include_both_ends() {
    let f = fixture();
    let q = dated(ModifiedFilter {
        after: Some(NOW - 30 * DAY),
        before: Some(NOW - 3 * DAY),
        ..Default::default()
    });
    assert_eq!(
        f.found(&q),
        sorted(&["notes.txt", "packed.dat", "remote.bin", "report.docx"])
    );
}

#[test]
fn relative_dates_count_back_from_now() {
    let f = fixture();
    let within = |amount, unit| {
        dated(ModifiedFilter {
            within: span(amount, unit),
            ..Default::default()
        })
    };
    // "Last 24 hours".
    assert_eq!(
        f.found(&within(24, RelativeUnit::Hours)),
        sorted(&["Photo.JPG", "report2.docx"])
    );
    assert_eq!(
        f.found(&within(1, RelativeUnit::Hours)),
        sorted(&["report2.docx"])
    );
    // The limit is included: exactly one hour ago still counts.
    assert_eq!(f.found(&within(3, RelativeUnit::Days)).len(), 3);
    assert_eq!(f.found(&within(1, RelativeUnit::Weeks)).len(), 5);
    assert_eq!(f.found(&within(2, RelativeUnit::Months)).len(), 6);

    // "More than 1 year".
    let older = dated(ModifiedFilter {
        older_than: span(1, RelativeUnit::Years),
        ..Default::default()
    });
    assert_eq!(
        f.found(&older),
        sorted(&["archive.zip", "left-pad.js", "setup.exe"])
    );
    let older_2y = dated(ModifiedFilter {
        older_than: span(2, RelativeUnit::Years),
        ..Default::default()
    });
    assert_eq!(f.found(&older_2y), sorted(&["setup.exe"]));
}

#[test]
fn relative_and_absolute_limits_combine() {
    let f = fixture();
    let q = dated(ModifiedFilter {
        within: span(2, RelativeUnit::Years),
        older_than: span(1, RelativeUnit::Years),
        ..Default::default()
    });
    assert_eq!(
        f.found(&q),
        sorted(&["archive.zip", "left-pad.js", "setup.exe"])
    );
    let q = dated(ModifiedFilter {
        after: Some(NOW - 2 * YEAR + 1),
        older_than: span(1, RelativeUnit::Years),
        ..Default::default()
    });
    assert_eq!(f.found(&q), sorted(&["archive.zip", "left-pad.js"]));
}

#[test]
fn an_unknown_date_is_neither_old_nor_recent() {
    let mut f = fixture();
    f.file(0, "undated.bin", 10, 0, TypeCategory::Other);
    f.tree.aggregate_bottom_up();
    let old = dated(ModifiedFilter {
        older_than: span(1, RelativeUnit::Days),
        ..Default::default()
    });
    assert!(!f.found(&old).contains(&"undated.bin".to_string()));
    let recent = dated(ModifiedFilter {
        within: span(100, RelativeUnit::Years),
        ..Default::default()
    });
    assert!(!f.found(&recent).contains(&"undated.bin".to_string()));
}

#[test]
fn impossible_dates_are_rejected_with_a_clear_message() {
    let bad = |modified| SearchQuery {
        modified,
        ..Default::default()
    };
    let inverted = bad(ModifiedFilter {
        after: Some(NOW),
        before: Some(NOW - DAY),
        ..Default::default()
    });
    assert_eq!(inverted.compile(NOW).unwrap_err(), SearchError::DateRange);
    // Last hour and more than a day ago cannot both be true.
    let never = bad(ModifiedFilter {
        within: span(1, RelativeUnit::Hours),
        older_than: span(1, RelativeUnit::Days),
        ..Default::default()
    });
    assert_eq!(never.compile(NOW).unwrap_err(), SearchError::DateRange);
    let zero = bad(ModifiedFilter {
        within: span(0, RelativeUnit::Days),
        ..Default::default()
    });
    assert_eq!(zero.compile(NOW).unwrap_err(), SearchError::RelativeAmount);
    assert_eq!(
        SearchError::DateRange.message(),
        "[[errors.search.dateRange]]"
    );
}

// ---------------------------------------------------------------------------------------------
// Combination, validation and what is never shown
// ---------------------------------------------------------------------------------------------

#[test]
fn filters_combine_with_and() {
    let f = fixture();
    let q = SearchQuery {
        name: NameFilter {
            text: "report".into(),
            mode: NameMode::Contains,
        },
        extensions: vec!["docx".into()],
        categories: vec![TypeCategory::Documents],
        min_bytes: Some(MB),
        modified: ModifiedFilter {
            within: span(7, RelativeUnit::Days),
            ..Default::default()
        },
        path_include: vec!["Documents".into()],
        path_exclude: vec!["Downloads".into()],
        kind: KindFilter::File,
        cloud: Some(false),
        compressed: Some(false),
        ..Default::default()
    };
    assert_eq!(f.found(&q), sorted(&["report2.docx"]));

    // Remove one condition and the rest stays enforced.
    let mut wider = q.clone();
    wider.modified = ModifiedFilter::default();
    assert_eq!(f.found(&wider), sorted(&["report.docx", "report2.docx"]));
    let mut other = q.clone();
    other.path_include = vec!["Downloads".into()];
    assert!(f.found(&other).is_empty());
}

#[test]
fn queries_without_criteria_are_empty_and_invalid_ones_do_not_compile() {
    assert!(SearchQuery::default().is_empty());
    let sort_only = SearchQuery {
        sort: SortSpec {
            key: SortKey::Name,
            descending: false,
        },
        drive_root: Some("C:\\".into()),
        ..Default::default()
    };
    assert!(sort_only.is_empty());
    assert!(name_query("   ", NameMode::Contains).is_empty());
    assert!(!name_query("a", NameMode::Contains).is_empty());

    let err = |q: SearchQuery| q.compile(NOW).unwrap_err();
    assert_eq!(
        err(name_query("*.log", NameMode::Contains)),
        SearchError::WildcardInContains
    );
    assert_eq!(
        err(name_query(&"a".repeat(300), NameMode::Contains)),
        SearchError::NameTooLong
    );
    assert_eq!(
        err(SearchQuery {
            min_bytes: Some(10),
            max_bytes: Some(5),
            ..Default::default()
        }),
        SearchError::SizeRange
    );
    assert_eq!(
        err(SearchQuery {
            extensions: vec!["a\\b".into()],
            ..Default::default()
        }),
        SearchError::BadExtension("a\\b".into())
    );
    assert_eq!(
        err(SearchQuery {
            path_include: vec!["x".into(); 40],
            ..Default::default()
        }),
        SearchError::TooManyItems
    );
    assert!(SearchError::WildcardInContains
        .message()
        .starts_with("[[errors.search."));
}

#[test]
fn gone_and_staged_nodes_never_show_up() {
    let mut f = fixture();
    let ids: Vec<NodeId> = (1..f.tree.len() as NodeId)
        .filter(|&n| f.tree.node_name(n) == "report.docx")
        .collect();
    assert_eq!(ids.len(), 1);
    let q = name_query("report", NameMode::Contains);
    assert_eq!(f.found(&q).len(), 2);
    assert!(f.tree.optimistic_hide(ids[0]));
    assert_eq!(f.found(&q), sorted(&["report2.docx"]));

    let trash = f.dir(0, ".scancleaner-trash");
    f.file(trash, "report-staged.docx", 5, NOW, TypeCategory::Documents);
    f.tree.add_flag(trash, NodeFlags::PENDING_TRASH);
    // Only the staging folder itself is flagged; what it holds is deleted by the drain.
    let names = f.found(&q);
    assert!(!names.contains(&".scancleaner-trash".to_string()));
}

#[test]
fn totals_do_not_count_what_sits_inside_a_matching_folder_twice() {
    let f = fixture();
    // Matches the folder `Downloads` and, by path, every file inside it.
    let q = SearchQuery {
        path_include: vec!["Downloads".into()],
        ..Default::default()
    };
    let out = f.search(&q);
    assert_eq!(out.total_matches, 4);
    assert_eq!(out.folder_matches, 1);
    assert_eq!(out.file_matches, 3);
    assert_eq!(out.total_bytes, 80 * MB + 4 * MB + 1024);
    assert!(!out.truncated);

    // Files only: they add up.
    let files = SearchQuery {
        kind: KindFilter::File,
        ..q.clone()
    };
    assert_eq!(f.search(&files).total_bytes, 80 * MB + 4 * MB + 1024);
}

// ---------------------------------------------------------------------------------------------
// Order and limits
// ---------------------------------------------------------------------------------------------

fn sorted_by(key: SortKey, descending: bool) -> SearchQuery {
    SearchQuery {
        kind: KindFilter::File,
        min_bytes: Some(0),
        sort: SortSpec { key, descending },
        ..Default::default()
    }
}

#[test]
fn rows_come_sorted_by_name_size_date_and_path() {
    let f = fixture();
    let names = |key, desc| f.names(&sorted_by(key, desc));

    let by_name = names(SortKey::Name, false);
    assert_eq!(&by_name[..3], &["archive.zip", "left-pad.js", "notes.txt"]);
    assert_eq!(names(SortKey::Name, true).first().unwrap(), "setup.exe");

    let by_size = names(SortKey::Size, true);
    assert_eq!(&by_size[..3], &["archive.zip", "setup.exe", "remote.bin"]);
    assert_eq!(names(SortKey::Size, false)[0], "left-pad.js");

    let by_date = names(SortKey::Modified, true);
    assert_eq!(&by_date[..3], &["report2.docx", "Photo.JPG", "notes.txt"]);
    assert_eq!(names(SortKey::Modified, false)[0], "setup.exe");

    let by_path = names(SortKey::Path, false);
    // C:\Users\angelo\Cloud\... comes first, C:\Work\... last.
    assert_eq!(by_path.first().unwrap(), "packed.dat");
    assert_eq!(by_path.last().unwrap(), "left-pad.js");
    assert_eq!(names(SortKey::Path, true).first().unwrap(), "left-pad.js");
}

#[test]
fn sorting_by_path_groups_each_folder_and_orders_by_name_inside_it() {
    let mut f = Fixture {
        tree: ScanTree::new("C:\\".into(), 1, FileSystemType::Ntfs),
    };
    let docs = f.dir(0, "Docs");
    let nested = f.dir(docs, "Beta");
    let other = f.dir(0, "Apps");
    let cat = TypeCategory::Other;
    for (parent, name) in [
        (docs, "zeta.txt"),
        (docs, "Alpha.txt"),
        (nested, "aaa.txt"),
        (other, "mid.txt"),
    ] {
        f.file(parent, name, 1, NOW, cat);
    }
    let by_path = |descending| SearchQuery {
        kind: KindFilter::File,
        sort: SortSpec {
            key: SortKey::Path,
            descending,
        },
        ..name_query(".txt", NameMode::Contains)
    };
    // Folders in the order of their path; inside each one the files by name. The files of
    // `Docs` stay together and do not mix with the ones of `Docs\Beta`.
    assert_eq!(
        f.names(&by_path(false)),
        ["mid.txt", "Alpha.txt", "zeta.txt", "aaa.txt"]
    );
    assert_eq!(
        f.names(&by_path(true)),
        ["aaa.txt", "zeta.txt", "Alpha.txt", "mid.txt"]
    );
}

#[test]
fn the_list_is_capped_but_the_totals_are_not() {
    let mut f = Fixture {
        tree: ScanTree::new("C:\\".into(), 1, FileSystemType::Ntfs),
    };
    let dir = f.dir(0, "many");
    let extra = 1_500usize;
    for i in 0..MAX_ROWS + extra {
        f.file(
            dir,
            &format!("f{i}.dat"),
            (i as u64 + 1) * 10,
            NOW - i as i64,
            TypeCategory::Other,
        );
    }
    f.tree.aggregate_bottom_up();
    for (key, descending) in [
        (SortKey::Size, true),
        (SortKey::Size, false),
        (SortKey::Name, false),
        (SortKey::Modified, true),
        (SortKey::Path, false),
    ] {
        let q = SearchQuery {
            extensions: vec!["dat".into()],
            sort: SortSpec { key, descending },
            ..Default::default()
        };
        let out = f.search(&q);
        assert_eq!(out.total_matches as usize, MAX_ROWS + extra, "{key:?}");
        assert_eq!(out.rows.len(), MAX_ROWS, "{key:?}");
        assert!(out.truncated);
        let total: u64 = (1..=(MAX_ROWS + extra) as u64).map(|n| n * 10).sum();
        assert_eq!(out.total_bytes, total);
        if key == SortKey::Size && descending {
            // The largest one is first, and the cap drops the smallest ones.
            let size = |i: usize| f.tree.allocated_size[out.rows[i].node as usize];
            assert_eq!(size(0), (MAX_ROWS + extra) as u64 * 10);
            assert_eq!(size(MAX_ROWS - 1), (extra as u64 + 1) * 10);
            assert!((1..MAX_ROWS).all(|i| size(i - 1) > size(i)));
        }
        if key == SortKey::Size && !descending {
            assert_eq!(f.tree.allocated_size[out.rows[0].node as usize], 10);
        }
    }
}

#[test]
fn several_volumes_are_searched_and_sorted_together() {
    let a = fixture();
    let mut b = Fixture {
        tree: ScanTree::new("D:\\".into(), 2, FileSystemType::Ntfs),
    };
    b.file(0, "report-d.docx", 500 * MB, NOW, TypeCategory::Documents);
    b.tree.aggregate_bottom_up();
    let q = name_query("report", NameMode::Contains);
    let out = search_trees(&[&a.tree, &b.tree], &q);
    assert_eq!(out.total_matches, 3);
    let first = out.rows[0];
    assert_eq!(
        (first.volume, b.tree.node_name(first.node)),
        (1, "report-d.docx")
    );
    assert_eq!(out.total_bytes, 505 * MB);
}

// ---------------------------------------------------------------------------------------------
// Cancellation
// ---------------------------------------------------------------------------------------------

#[test]
fn a_cancelled_search_stops_and_a_new_one_is_not_affected() {
    let f = fixture();
    let q = name_query("report", NameMode::Contains);
    let compiled = q.compile(NOW).unwrap();

    let cancel = AtomicBool::new(true);
    assert_eq!(
        run(&[&f.tree], &q, &compiled, &cancel).unwrap_err(),
        Cancelled
    );

    let fresh = AtomicBool::new(false);
    assert_eq!(
        run(&[&f.tree], &q, &compiled, &fresh)
            .unwrap()
            .total_matches,
        2
    );
}

#[test]
fn cancelling_while_it_runs_ends_it_before_it_looks_at_everything() {
    let mut f = Fixture {
        tree: ScanTree::new("C:\\".into(), 1, FileSystemType::Ntfs),
    };
    let dir = f.dir(0, "d");
    for i in 0..200_000 {
        f.file(
            dir,
            &format!("file{i}.txt"),
            1,
            NOW,
            TypeCategory::Documents,
        );
    }
    f.tree.aggregate_bottom_up();
    let q = name_query("file", NameMode::Contains);
    let compiled = q.compile(NOW).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let tree = &f.tree;
    let result = std::thread::scope(|s| {
        // The flag is raised from another thread while the search is already looking.
        s.spawn(move || flag.store(true, Ordering::Relaxed));
        // Either it saw the flag or it finished first: both are valid, never a partial answer.
        run(&[tree], &q, &compiled, &cancel)
    });
    match result {
        Err(Cancelled) => {}
        Ok(out) => assert_eq!(out.total_matches, 200_000),
    }
}

// ---------------------------------------------------------------------------------------------
// Regular expressions
// ---------------------------------------------------------------------------------------------

#[test]
fn name_regex_ignores_case_and_matches_inside_the_name() {
    let f = fixture();
    assert_eq!(
        f.found(&name_query(r"^report\d?\.docx$", NameMode::Regex)),
        sorted(&["report.docx", "report2.docx"])
    );
    assert_eq!(
        f.found(&name_query(r"\.(jpg|exe)$", NameMode::Regex)),
        sorted(&["Photo.JPG", "setup.exe"])
    );
    // Anywhere in the name, like "contains".
    assert_eq!(
        f.found(&name_query("rt2", NameMode::Regex)),
        sorted(&["report2.docx"])
    );
    // And it combines with the other filters.
    let q = SearchQuery {
        min_bytes: Some(3 * MB),
        ..name_query(r"report|archive", NameMode::Regex)
    };
    assert_eq!(f.found(&q), sorted(&["archive.zip", "report2.docx"]));
}

#[test]
fn an_invalid_regex_gives_a_clear_translatable_error() {
    let q = name_query("(unclosed", NameMode::Regex);
    let err = q.compile(NOW).unwrap_err();
    assert!(matches!(err, SearchError::BadRegex(_)), "{err:?}");
    let message = err.message();
    assert!(
        message.starts_with("[[errors.search."),
        "the window translates it: {message}"
    );
    // The reason is a single line, not the drawing the library makes of the pattern.
    assert!(!message.contains('\n'), "{message}");
    // Lookaround is not supported: it is refused, never slow.
    assert!(matches!(
        name_query("(?=a)b", NameMode::Regex).compile(NOW),
        Err(SearchError::BadRegex(_))
    ));
    // The command turns the error into the same message for the window.
    assert_eq!(String::from(err.clone()), message);
}

/// The reason is in the language of the window, not the English of the library, for the mistakes
/// people make most; anything else keeps the library's words as a technical detail.
#[test]
fn the_usual_regex_mistakes_have_a_message_of_their_own() {
    let key = |pattern: &str| {
        let message = name_query(pattern, NameMode::Regex)
            .compile(NOW)
            .unwrap_err()
            .message();
        message
            .strip_prefix("[[errors.search.")
            .and_then(|m| m.strip_suffix("]]"))
            .unwrap_or(&message)
            .to_string()
    };
    assert_eq!(key("(ab"), "regexUnclosedGroup");
    assert_eq!(key("ab)"), "regexUnopenedGroup");
    assert_eq!(key("[ab"), "regexUnclosedClass");
    assert_eq!(key("*ab"), "regexRepeat");
    assert_eq!(key(r"\q"), "regexEscape");
    assert_eq!(key("(?=a)b"), "regexUnsupported");
    assert_eq!(key(r"(a)\1"), "regexUnsupported");
    // Not one of those: the library's reason travels as a detail.
    let other = key("a{2,1}");
    assert!(other.starts_with("badRegex|reason="), "{other}");
}

#[test]
fn a_regex_that_compiles_to_too_much_is_refused_before_searching() {
    let q = name_query(r"(\w{200}){200}", NameMode::Regex);
    assert_eq!(q.compile(NOW).unwrap_err(), SearchError::RegexTooBig);
    assert_eq!(
        SearchError::RegexTooBig.message(),
        "[[errors.search.regexTooBig]]"
    );
}

// ---------------------------------------------------------------------------------------------
// Hidden and system attributes
// ---------------------------------------------------------------------------------------------

/// ```text
/// C:\
///   Hidden Folder\ (hidden)   inside.txt, vault.bin (hidden)
///   System Folder\ (system)   driver.sys (system), readme.txt
///   pagefile.sys (hidden + system)   plain.txt   notes.txt (hidden)
/// ```
fn attribute_fixture() -> Fixture {
    let mut f = Fixture {
        tree: ScanTree::new("C:\\".into(), 1, FileSystemType::Ntfs),
    };
    let dir_with = |f: &mut Fixture, name: &str, flags: NodeFlags| {
        f.tree.add_child(0, name, NodeKind::Dir, 0, 0, 0, flags)
    };
    let hidden_dir = dir_with(&mut f, "Hidden Folder", NodeFlags::HIDDEN);
    let system_dir = dir_with(&mut f, "System Folder", NodeFlags::SYSTEM);
    let cat = TypeCategory::Other;
    f.file(hidden_dir, "inside.txt", 10, NOW, cat);
    f.file_with(hidden_dir, "vault.bin", 20, NOW, cat, NodeFlags::HIDDEN);
    f.file_with(system_dir, "driver.sys", 30, NOW, cat, NodeFlags::SYSTEM);
    f.file(system_dir, "readme.txt", 40, NOW, cat);
    f.file_with(
        0,
        "pagefile.sys",
        50,
        NOW,
        cat,
        NodeFlags::HIDDEN | NodeFlags::SYSTEM,
    );
    f.file(0, "plain.txt", 60, NOW, cat);
    f.file_with(0, "notes.txt", 70, NOW, cat, NodeFlags::HIDDEN);
    f
}

#[test]
fn hidden_and_system_are_three_state_filters_on_files_and_folders() {
    let f = attribute_fixture();
    let q = |hidden: Option<bool>, system: Option<bool>| SearchQuery {
        hidden,
        system,
        ..Default::default()
    };
    assert_eq!(
        f.found(&q(Some(true), None)),
        sorted(&["Hidden Folder", "notes.txt", "pagefile.sys", "vault.bin"])
    );
    assert_eq!(
        f.found(&q(None, Some(true))),
        sorted(&["System Folder", "driver.sys", "pagefile.sys"])
    );
    // Only visible items: neither hidden nor in the "hidden" list above.
    assert_eq!(
        f.found(&q(Some(false), None)),
        sorted(&[
            "System Folder",
            "driver.sys",
            "inside.txt",
            "plain.txt",
            "readme.txt"
        ])
    );
    assert_eq!(
        f.found(&q(None, Some(false))),
        sorted(&[
            "Hidden Folder",
            "inside.txt",
            "notes.txt",
            "plain.txt",
            "readme.txt",
            "vault.bin"
        ])
    );
    // Both at once: the intersection.
    assert_eq!(
        f.found(&q(Some(true), Some(true))),
        sorted(&["pagefile.sys"])
    );
    assert_eq!(
        f.found(&q(Some(false), Some(false))),
        sorted(&["inside.txt", "plain.txt", "readme.txt"])
    );
}

#[test]
fn hidden_and_system_combine_with_the_other_filters() {
    let f = attribute_fixture();
    let q = SearchQuery {
        hidden: Some(true),
        kind: KindFilter::File,
        extensions: vec!["txt".into(), "bin".into()],
        min_bytes: Some(15),
        ..Default::default()
    };
    assert_eq!(f.found(&q), sorted(&["notes.txt", "vault.bin"]));
    let q = SearchQuery {
        system: Some(true),
        name: NameFilter {
            text: r"\.sys$".into(),
            mode: NameMode::Regex,
        },
        path_exclude: vec!["System Folder".into()],
        ..Default::default()
    };
    assert_eq!(f.found(&q), sorted(&["pagefile.sys"]));
    // They count as criteria on their own.
    assert!(!SearchQuery {
        hidden: Some(true),
        ..Default::default()
    }
    .is_empty());
}

/// Sets the attributes of a path the way the user does, with the tool Windows ships.
fn set_attributes(path: &std::path::Path, flags: &[&str]) {
    let status = std::process::Command::new("attrib")
        .args(flags)
        .arg(path)
        .status()
        .expect("attrib runs");
    assert!(status.success());
}

#[test]
fn the_walk_and_the_refresh_keep_the_attributes_the_disk_has() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("vol");
    fs::create_dir_all(root.join("secret")).unwrap();
    fs::create_dir_all(root.join("open")).unwrap();
    fs::write(root.join("secret").join("inside.txt"), b"x").unwrap();
    fs::write(root.join("open").join("seen.txt"), b"x").unwrap();
    fs::write(root.join("open").join("hidden.txt"), b"x").unwrap();
    fs::write(root.join("open").join("system.dat"), b"x").unwrap();
    set_attributes(&root.join("secret"), &["+h"]);
    set_attributes(&root.join("open").join("hidden.txt"), &["+h"]);
    set_attributes(&root.join("open").join("system.dat"), &["+s", "+h"]);

    let ctx = DerivedBuildContext::new(RulesConfig::load(), ProtectionEngine::load_default(), None);
    let mut tree = walk_tree_work_stealing(
        root.clone(),
        0x7171,
        FileSystemType::Ntfs,
        None,
        Arc::new(AtomicBool::new(false)),
        &ctx,
        |_| {},
    );
    let names = |tree: &ScanTree, q: &SearchQuery| {
        let mut n: Vec<String> = search_trees(&[tree], q)
            .rows
            .iter()
            .map(|h| tree.node_name(h.node).to_string())
            .collect();
        n.sort();
        n
    };
    let hidden = SearchQuery {
        hidden: Some(true),
        ..Default::default()
    };
    assert_eq!(
        names(&tree, &hidden),
        sorted(&["hidden.txt", "secret", "system.dat"])
    );
    let system = SearchQuery {
        system: Some(true),
        ..Default::default()
    };
    assert_eq!(names(&tree, &system), sorted(&["system.dat"]));

    // The user reveals one file and hides another: the refresh of the folder follows.
    set_attributes(&root.join("open").join("hidden.txt"), &["-h"]);
    set_attributes(&root.join("open").join("seen.txt"), &["+h"]);
    reconcile_subtree_fallback(&mut tree, &root.join("open"), &ctx);
    assert_eq!(
        names(&tree, &hidden),
        sorted(&["secret", "seen.txt", "system.dat"])
    );
    // The same for a single file touched by the watcher.
    set_attributes(&root.join("open").join("system.dat"), &["-s", "-h"]);
    reconcile_watcher_path(&mut tree, &root.join("open").join("system.dat"), &ctx);
    assert!(names(&tree, &system).is_empty());
    assert_eq!(names(&tree, &hidden), sorted(&["secret", "seen.txt"]));
}

// ---------------------------------------------------------------------------------------------
// Protected paths: they are found, but the pipeline does not delete them
// ---------------------------------------------------------------------------------------------

#[test]
fn protected_paths_show_up_in_results_but_the_cleanup_blocks_them() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("vol");
    fs::create_dir_all(root.join("app")).unwrap();
    fs::write(root.join("app").join(".env.production"), b"SECRET=1").unwrap();
    fs::write(root.join("app").join("config.json"), b"{}").unwrap();
    fs::write(root.join("app").join("config.bak"), b"{}").unwrap();

    // The factory rules and the user's own: the second one marks the file in the index.
    let secret = root.join("app").join(".env.production");
    let mut engine = ProtectionEngine::load_default();
    engine.user_entries.push(ProtectedEntry {
        id: "search-test".to_string(),
        patron: secret.to_string_lossy().into_owned(),
        tipo: ProtectionType::Archivo,
        origen: ProtectionOrigin::Usuario,
        motivo: "protected by the test".to_string(),
        todas_las_unidades: false,
    });
    let ctx = DerivedBuildContext::new(RulesConfig::load(), engine, None);
    let tree = walk_tree_work_stealing(
        root.clone(),
        0x5151,
        FileSystemType::Ntfs,
        None,
        Arc::new(AtomicBool::new(false)),
        &ctx,
        |_| {},
    );

    let all = SearchQuery {
        name: NameFilter {
            text: "o".into(),
            mode: NameMode::Contains,
        },
        kind: KindFilter::File,
        ..Default::default()
    };
    let out = search_trees(&[&tree], &all);
    let hits: Vec<(String, bool)> = out
        .rows
        .iter()
        .map(|h| {
            let f = NodeFlags::from_bits_truncate(tree.flags[h.node as usize]);
            (
                tree.node_name(h.node).to_string(),
                f.contains(NodeFlags::PROTECTED),
            )
        })
        .collect();
    assert!(
        hits.contains(&(".env.production".to_string(), true)),
        "the protected file is a result and carries its mark: {hits:?}"
    );
    assert!(hits.contains(&("config.json".to_string(), false)));

    // What the window does with a selection: send the paths to the usual preview.
    let paths: Vec<String> = out
        .rows
        .iter()
        .map(|h| tree.reconstruct_path(h.node).to_string_lossy().into_owned())
        .collect();
    let plan = build_cleanup_plan(PreviewCleanupRequest {
        targets: paths
            .iter()
            .map(|p| CleanupTargetInput {
                path: p.clone(),
                category: "user_other".into(),
                is_temp_dir_contents: false,
            })
            .collect(),
        mode: CleanupMode::Permanent,
    });
    assert!(
        plan.blocked_items
            .iter()
            .any(|b| b.path.ends_with(".env.production")),
        "{:?}",
        plan.blocked_items
    );
    assert!(!plan
        .items
        .iter()
        .any(|i| i.path.ends_with(".env.production")));
    assert!(plan.items.iter().any(|i| i.path.ends_with("config.json")));
    // The preview only plans: nothing was deleted.
    assert!(root.join("app").join(".env.production").exists());
}
