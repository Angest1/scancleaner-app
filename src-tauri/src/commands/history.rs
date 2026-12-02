//! Commands of the "Changes" view: what the history says about a drive. Read only.

use serde::{Deserialize, Serialize};

use crate::history::diff::{self, Delta, Since, Status};
use crate::history::store::{history_dir, load_drive};
use crate::history::{Kind, Snapshot};
use crate::index::default_index_dir;
use crate::scanner::model::TypeCategory;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SinceDto {
    /// `yesterday`, `days` (value = how many) or `day` (value = days since 1970-01-01).
    pub kind: String,
    pub value: Option<i64>,
}

impl SinceDto {
    fn since(&self) -> Since {
        let v = self.value.unwrap_or(0).clamp(0, 100_000);
        match self.kind.as_str() {
            "days" => Since::Days(v),
            "day" => Since::Day(self.value.unwrap_or(0)),
            _ => Since::Yesterday,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PointDto {
    /// Local time, counted as if it were UTC.
    pub taken_at: i64,
    pub pre_clean: bool,
    pub used_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeltaDto {
    pub path: String,
    pub old_bytes: u64,
    pub new_bytes: u64,
    pub delta_bytes: i64,
    pub percent: Option<f64>,
    /// `changed`, `added` or `removed`.
    pub status: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryDeltaDto {
    pub key: String,
    pub old_bytes: u64,
    pub new_bytes: u64,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangesDto {
    /// False while there are fewer than two snapshots.
    pub available: bool,
    pub baseline_at: i64,
    pub current_at: i64,
    /// The history does not go back as far as asked: the oldest snapshot was used.
    pub approximate: bool,
    pub used_delta_bytes: i64,
    pub grown: Vec<DeltaDto>,
    pub shrunk: Vec<DeltaDto>,
    pub categories: Vec<CategoryDeltaDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowthDto {
    pub path: String,
    pub delta_bytes: i64,
}

fn used(s: &Snapshot) -> u64 {
    if s.total_bytes > 0 {
        s.total_bytes.saturating_sub(s.free_bytes)
    } else {
        s.indexed_bytes
    }
}

fn absolute(root: &str, rel: &str) -> String {
    format!("{}\\{rel}", root.trim_end_matches('\\'))
}

fn dto(root: &str, d: &Delta) -> DeltaDto {
    DeltaDto {
        path: absolute(root, &d.path),
        old_bytes: d.old,
        new_bytes: d.new,
        delta_bytes: d.delta(),
        percent: diff::percent(d),
        status: match d.status {
            Status::Changed => "changed",
            Status::Added => "added",
            Status::Removed => "removed",
        },
    }
}

fn history_of(drive_root: &str) -> Vec<Snapshot> {
    load_drive(&history_dir(&default_index_dir()), drive_root)
}

fn changes(root: &str, all: &[Snapshot], since: Since, limit: usize) -> ChangesDto {
    let (Some(new), Some((old, approximate))) = (diff::newest(all), diff::baseline(all, since))
    else {
        return ChangesDto::default();
    };
    let deltas = diff::without_explained_parents(diff::folders(old, new));
    let mut grown: Vec<&Delta> = deltas.iter().filter(|d| d.delta() > 0).collect();
    let mut shrunk: Vec<&Delta> = deltas.iter().filter(|d| d.delta() < 0).collect();
    grown.sort_by_key(|d| std::cmp::Reverse(d.delta()));
    shrunk.sort_by_key(|d| d.delta());
    let category = |s: &Snapshot, id: u8| {
        s.categories
            .iter()
            .find(|(c, _)| *c == id)
            .map_or(0, |(_, b)| *b)
    };
    ChangesDto {
        available: true,
        baseline_at: old.taken_at,
        current_at: new.taken_at,
        approximate,
        used_delta_bytes: used(new) as i64 - used(old) as i64,
        grown: grown.iter().take(limit).map(|d| dto(root, d)).collect(),
        shrunk: shrunk.iter().take(limit).map(|d| dto(root, d)).collect(),
        categories: TypeCategory::ALL
            .iter()
            .map(|c| CategoryDeltaDto {
                key: format!("{c:?}").to_ascii_lowercase(),
                old_bytes: category(old, *c as u8),
                new_bytes: category(new, *c as u8),
            })
            .collect(),
    }
}

#[tauri::command]
pub async fn cmd_history_overview(drive_root: String) -> Result<Vec<PointDto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut all = history_of(&drive_root);
        all.sort_by_key(|s| s.taken_at);
        all.iter()
            .map(|s| PointDto {
                taken_at: s.taken_at,
                pre_clean: s.kind == Kind::PreClean,
                used_bytes: used(s),
                total_bytes: s.total_bytes,
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn cmd_history_changes(
    drive_root: String,
    since: SinceDto,
    limit: Option<usize>,
) -> Result<ChangesDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        changes(
            &drive_root,
            &history_of(&drive_root),
            since.since(),
            limit.unwrap_or(15).min(200),
        )
    })
    .await
    .map_err(|e| e.to_string())
}

/// Every folder that changed, for the growth colours of the treemap.
#[tauri::command]
pub async fn cmd_history_growth_map(
    drive_root: String,
    since: SinceDto,
) -> Result<Vec<GrowthDto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let all = history_of(&drive_root);
        let (Some(new), Some((old, _))) = (diff::newest(&all), diff::baseline(&all, since.since()))
        else {
            return Vec::new();
        };
        diff::folders(old, new)
            .iter()
            .map(|d| GrowthDto {
                path: absolute(&drive_root, &d.path),
                delta_bytes: d.delta(),
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::codec::tests::snap;

    #[test]
    fn lists_the_most_specific_growth_first_and_the_shrinks_apart() {
        let all = vec![
            snap(0, Kind::Daily, &[("a", 100), ("a\\b", 100), ("z", 900)]),
            snap(
                86_400,
                Kind::Daily,
                &[("a", 400), ("a\\b", 390), ("z", 100), ("n", 50)],
            ),
        ];
        let c = changes("C:\\", &all, Since::Yesterday, 10);
        assert!(c.available && !c.approximate);
        let grown: Vec<&str> = c.grown.iter().map(|d| d.path.as_str()).collect();
        assert_eq!(grown, ["C:\\a\\b", "C:\\n"]);
        assert_eq!(c.shrunk[0].path, "C:\\z");
        assert_eq!(c.shrunk[0].delta_bytes, -800);
        assert_eq!(c.used_delta_bytes, 0);
    }

    #[test]
    fn one_snapshot_has_no_changes() {
        let all = vec![snap(0, Kind::Daily, &[("a", 1)])];
        assert!(!changes("C:\\", &all, Since::Yesterday, 10).available);
    }
}
