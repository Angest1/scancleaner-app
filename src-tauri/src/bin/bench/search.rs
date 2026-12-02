//! `scancleaner-bench --search`: times the search over a synthetic index of one million files
//! that lives only in memory (nothing is read from or written to any drive).

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use scancleaner_lib::scanner::model::{
    FileSystemType, NodeFlags, NodeId, NodeKind, ScanTree, TypeCategory,
};
use scancleaner_lib::search::query::{
    KindFilter, ModifiedFilter, NameFilter, NameMode, RelativeSpan, RelativeUnit, SortKey, SortSpec,
};
use scancleaner_lib::search::{run, SearchQuery};

const NOW: i64 = 1_800_000_000;
const WORDS: [&str; 20] = [
    "report", "invoice", "photo", "backup", "readme", "index", "config", "cache", "module",
    "setup", "data", "image", "video", "notes", "archive", "log", "temp", "build", "dist", "src",
];
const EXTS: [(&str, TypeCategory); 15] = [
    ("txt", TypeCategory::Documents),
    ("log", TypeCategory::Other),
    ("jpg", TypeCategory::Image),
    ("png", TypeCategory::Image),
    ("mp4", TypeCategory::Video),
    ("docx", TypeCategory::Documents),
    ("pdf", TypeCategory::Documents),
    ("zip", TypeCategory::Archives),
    ("js", TypeCategory::Code),
    ("json", TypeCategory::Code),
    ("rs", TypeCategory::Code),
    ("dll", TypeCategory::Executables),
    ("exe", TypeCategory::Executables),
    ("tmp", TypeCategory::Other),
    ("bak", TypeCategory::Other),
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Folders about a twentieth of the files, up to 8 levels deep; every 40th one is a `node_modules`.
fn synthetic_tree(files: usize) -> ScanTree {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let dir_count = files / 20;
    let mut tree = ScanTree::with_capacity(
        "C:\\".into(),
        1,
        FileSystemType::Ntfs,
        files + dir_count + 1,
    );
    let mut dirs: Vec<(NodeId, u8)> = vec![(0, 0)];
    for d in 0..dir_count {
        let (parent, depth) = loop {
            let c = dirs[rng.below(dirs.len())];
            if c.1 < 8 {
                break c;
            }
        };
        let name = if d % 40 == 39 {
            "node_modules".to_string()
        } else {
            format!("{}{d}", WORDS[rng.below(WORDS.len())])
        };
        let flags = if d % 25 == 3 {
            NodeFlags::HIDDEN
        } else {
            NodeFlags::empty()
        };
        let id = tree.add_child(parent, &name, NodeKind::Dir, 0, 0, 0, flags);
        dirs.push((id, depth + 1));
    }
    for f in 0..files {
        let parent = dirs[rng.below(dirs.len())].0;
        let (ext, cat) = EXTS[rng.below(EXTS.len())];
        let name = format!("{}-{f}.{ext}", WORDS[rng.below(WORDS.len())]);
        // From a few bytes to a few hundred MB, most of them small.
        let size = 1u64 << (rng.below(28) as u32);
        let ts = NOW - (rng.next() % (10 * 365 * 86_400)) as i64;
        let flags = match rng.below(100) {
            0 | 1 => NodeFlags::CLOUD_ONLY,
            2 | 3 => NodeFlags::COMPRESSED,
            4..=6 => NodeFlags::HIDDEN,
            7 => NodeFlags::SYSTEM,
            8 => NodeFlags::HIDDEN | NodeFlags::SYSTEM,
            _ => NodeFlags::empty(),
        };
        let id = tree.add_child(parent, &name, NodeKind::File, size, size, ts, flags);
        tree.set_type_cat(id, cat);
    }
    tree.aggregate_bottom_up();
    tree
}

fn name(text: &str, mode: NameMode) -> NameFilter {
    NameFilter {
        text: text.to_string(),
        mode,
    }
}

fn sorted(key: SortKey, descending: bool) -> SortSpec {
    SortSpec { key, descending }
}

fn span(amount: u32, unit: RelativeUnit) -> Option<RelativeSpan> {
    Some(RelativeSpan { amount, unit })
}

fn cases() -> Vec<(&'static str, SearchQuery)> {
    let base = SearchQuery::default;
    vec![
        (
            "name contains \"report\"",
            SearchQuery {
                name: name("report", NameMode::Contains),
                ..base()
            },
        ),
        (
            "name contains \"e\" (very common)",
            SearchQuery {
                name: name("e", NameMode::Contains),
                ..base()
            },
        ),
        (
            "wildcard *.log",
            SearchQuery {
                name: name("*.log", NameMode::Wildcard),
                ..base()
            },
        ),
        (
            "extension jpg + at least 1 MB",
            SearchQuery {
                extensions: vec!["jpg".into()],
                min_bytes: Some(1 << 20),
                ..base()
            },
        ),
        (
            "category video, modified in the last 24 h",
            SearchQuery {
                categories: vec![TypeCategory::Video],
                modified: ModifiedFilter {
                    within: span(24, RelativeUnit::Hours),
                    ..Default::default()
                },
                ..base()
            },
        ),
        (
            "modified more than 1 year ago",
            SearchQuery {
                modified: ModifiedFilter {
                    older_than: span(1, RelativeUnit::Years),
                    ..Default::default()
                },
                ..base()
            },
        ),
        (
            "folders named node_modules",
            SearchQuery {
                name: name("node_modules", NameMode::Contains),
                kind: KindFilter::Folder,
                ..base()
            },
        ),
        (
            "path includes node_modules (every file below them)",
            SearchQuery {
                path_include: vec!["node_modules".into()],
                kind: KindFilter::File,
                ..base()
            },
        ),
        (
            "path excludes node_modules, name \"data\"",
            SearchQuery {
                name: name("data", NameMode::Contains),
                path_exclude: vec!["node_modules".into()],
                ..base()
            },
        ),
        (
            "regex: report or invoice, digits, pdf or docx",
            SearchQuery {
                name: name(r"^(report|invoice)-\d+\.(pdf|docx)$", NameMode::Regex),
                ..base()
            },
        ),
        (
            "regex (very common) e.*g",
            SearchQuery {
                name: name("e.*g", NameMode::Regex),
                ..base()
            },
        ),
        (
            "hidden items only",
            SearchQuery {
                hidden: Some(true),
                ..base()
            },
        ),
        (
            "hidden + system files",
            SearchQuery {
                hidden: Some(true),
                system: Some(true),
                kind: KindFilter::File,
                ..base()
            },
        ),
        (
            "combined: regex, hidden, size, extension",
            SearchQuery {
                name: name(r"^(backup|data)-", NameMode::Regex),
                hidden: Some(true),
                min_bytes: Some(1 << 10),
                extensions: vec!["log".into(), "tmp".into(), "bak".into()],
                ..base()
            },
        ),
        (
            "cloud files only",
            SearchQuery {
                cloud: Some(true),
                ..base()
            },
        ),
        (
            "combined: name, extension, size, date, path, kind",
            SearchQuery {
                name: name("report", NameMode::Contains),
                extensions: vec!["pdf".into(), "docx".into()],
                min_bytes: Some(1 << 16),
                modified: ModifiedFilter {
                    older_than: span(6, RelativeUnit::Months),
                    ..Default::default()
                },
                path_exclude: vec!["node_modules".into()],
                kind: KindFilter::File,
                ..base()
            },
        ),
        (
            "name contains \"e\", sorted by name",
            SearchQuery {
                name: name("e", NameMode::Contains),
                sort: sorted(SortKey::Name, false),
                ..base()
            },
        ),
        (
            "name contains \"e\", sorted by path",
            SearchQuery {
                name: name("e", NameMode::Contains),
                sort: sorted(SortKey::Path, false),
                ..base()
            },
        ),
        (
            "name contains \"e\", sorted by date",
            SearchQuery {
                name: name("e", NameMode::Contains),
                sort: sorted(SortKey::Modified, true),
                ..base()
            },
        ),
    ]
}

pub fn run_search_bench() {
    let files: usize = std::env::var("SC_BENCH_FILES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000_000);
    let runs_wanted: usize = std::env::var("SC_BENCH_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    let t0 = Instant::now();
    let tree = synthetic_tree(files);
    println!(
        "index: {} nodes ({} files, {} folders), built in {} ms, {} rayon threads",
        tree.len(),
        tree.stats.total_files,
        tree.stats.total_dirs,
        t0.elapsed().as_millis(),
        rayon::current_num_threads()
    );
    println!("| case | matches | rows | min ms | median ms | max ms |");
    println!("|---|---:|---:|---:|---:|---:|");
    let cancel = AtomicBool::new(false);
    // `SC_BENCH_ONLY=text` runs the cases whose label holds the text; `SC_BENCH_REGEX=pattern`
    // adds a regex case of your own.
    let only = std::env::var("SC_BENCH_ONLY").ok();
    let mut all = cases();
    if let Ok(pattern) = std::env::var("SC_BENCH_REGEX") {
        all.push((
            "regex from SC_BENCH_REGEX",
            SearchQuery {
                name: name(&pattern, NameMode::Regex),
                ..SearchQuery::default()
            },
        ));
    }
    for (label, query) in all {
        if only.as_deref().is_some_and(|o| !label.contains(o)) {
            continue;
        }
        let mut runs: Vec<f64> = Vec::new();
        let mut shown = (0u64, 0usize);
        // One run to warm the caches, then the ones that count.
        for i in 0..=runs_wanted {
            let t = Instant::now();
            let compiled = query.compile(NOW).expect("valid query");
            let out = run(&[&tree], &query, &compiled, &cancel).expect("not cancelled");
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            shown = (out.total_matches, out.rows.len());
            if i > 0 {
                runs.push(ms);
            }
        }
        runs.sort_by(|a, b| a.total_cmp(b));
        println!(
            "| {label} | {} | {} | {:.1} | {:.1} | {:.1} |",
            shown.0,
            shown.1,
            runs[0],
            runs[runs.len() / 2],
            runs[runs.len() - 1]
        );
    }
}
