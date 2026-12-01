//! The query the window sends, how it is checked and what it becomes once it can be run.

use serde::{Deserialize, Serialize};

use super::matcher::{compile_regex, NameMatcher, Needle, RegexProblem, Wildcard};
use crate::scanner::model::TypeCategory;

/// Longest name or path fragment accepted.
pub const MAX_TEXT_CHARS: usize = 260;
/// Most entries in each list (extensions, categories, included and excluded paths).
pub const MAX_LIST_ITEMS: usize = 32;
/// Most hours, days, years... a relative date may reach back.
const MAX_RELATIVE_AMOUNT: u32 = 100_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameMode {
    /// The name holds the text.
    #[default]
    Contains,
    /// The whole name fits a pattern with `*` and `?`.
    Wildcard,
    /// The name matches a regular expression (case is ignored).
    Regex,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NameFilter {
    pub text: String,
    pub mode: NameMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelativeUnit {
    Hours,
    Days,
    Weeks,
    /// 30 days.
    Months,
    /// 365 days.
    Years,
}

/// "24 hours", "1 year"...
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelativeSpan {
    pub amount: u32,
    pub unit: RelativeUnit,
}

impl RelativeSpan {
    pub fn seconds(self) -> i64 {
        let unit: i64 = match self.unit {
            RelativeUnit::Hours => 3_600,
            RelativeUnit::Days => 86_400,
            RelativeUnit::Weeks => 7 * 86_400,
            RelativeUnit::Months => 30 * 86_400,
            RelativeUnit::Years => 365 * 86_400,
        };
        i64::from(self.amount) * unit
    }
}

/// Date of last modification: absolute limits (Unix seconds, both included) and relative ones,
/// which are counted back from the moment the search runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModifiedFilter {
    pub after: Option<i64>,
    pub before: Option<i64>,
    /// "Last 24 hours": modified no longer ago than this.
    pub within: Option<RelativeSpan>,
    /// "More than 1 year": modified at least this long ago.
    pub older_than: Option<RelativeSpan>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindFilter {
    #[default]
    Any,
    File,
    /// Folders and junctions.
    Folder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortKey {
    Name,
    Size,
    Modified,
    Path,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SortSpec {
    pub key: SortKey,
    pub descending: bool,
}

impl Default for SortSpec {
    fn default() -> Self {
        Self {
            key: SortKey::Size,
            descending: true,
        }
    }
}

/// Everything the window can ask. An empty list or a missing field does not filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchQuery {
    pub name: NameFilter,
    /// Without the dot: `log`, `txt`.
    pub extensions: Vec<String>,
    pub categories: Vec<TypeCategory>,
    /// Size on disk, both limits included.
    pub min_bytes: Option<u64>,
    pub max_bytes: Option<u64>,
    pub modified: ModifiedFilter,
    /// The path holds any of these pieces.
    pub path_include: Vec<String>,
    /// The path holds none of these pieces.
    pub path_exclude: Vec<String>,
    /// `Some(true)`: only files that live in the cloud; `Some(false)`: only the local ones.
    pub cloud: Option<bool>,
    pub compressed: Option<bool>,
    /// `Some(true)`: only hidden files and folders; `Some(false)`: only the visible ones.
    pub hidden: Option<bool>,
    /// The same for the system attribute.
    pub system: Option<bool>,
    pub kind: KindFilter,
    /// One drive (`C:\`); `None` searches every indexed drive.
    pub drive_root: Option<String>,
    pub sort: SortSpec,
}

/// Why a query cannot be run. Each one becomes a message the window translates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchError {
    NameTooLong,
    WildcardInContains,
    TooManyItems,
    TextTooLong,
    BadExtension(String),
    SizeRange,
    DateRange,
    RelativeAmount,
    /// The regular expression does not parse; holds a one-line reason.
    BadRegex(String),
    /// The regular expression compiles to more than the limit.
    RegexTooBig,
}

/// The common reasons the regex library gives, as the key of a message the window can say in its
/// language. Anything else is shown as a technical detail.
fn regex_reason_key(why: &str) -> Option<&'static str> {
    const KNOWN: [(&str, &str); 6] = [
        ("unclosed group", "regexUnclosedGroup"),
        ("unopened group", "regexUnopenedGroup"),
        ("unclosed character class", "regexUnclosedClass"),
        ("repetition operator missing", "regexRepeat"),
        ("escape sequence", "regexEscape"),
        ("not supported", "regexUnsupported"),
    ];
    let why = why.to_ascii_lowercase();
    KNOWN
        .iter()
        .find(|(needle, _)| why.contains(needle))
        .map(|(_, key)| *key)
}

impl SearchError {
    pub fn message(&self) -> String {
        match self {
            Self::NameTooLong => crate::msg!("errors.search.nameTooLong", max = MAX_TEXT_CHARS),
            Self::WildcardInContains => "[[errors.search.wildcardInContains]]".to_string(),
            Self::TooManyItems => crate::msg!("errors.search.tooManyItems", max = MAX_LIST_ITEMS),
            Self::TextTooLong => crate::msg!("errors.search.textTooLong", max = MAX_TEXT_CHARS),
            Self::BadExtension(ext) => crate::msg!("errors.search.badExtension", ext = ext),
            Self::SizeRange => "[[errors.search.sizeRange]]".to_string(),
            Self::DateRange => "[[errors.search.dateRange]]".to_string(),
            Self::RelativeAmount => "[[errors.search.relativeAmount]]".to_string(),
            Self::BadRegex(why) => match regex_reason_key(why) {
                Some(key) => format!("[[errors.search.{key}]]"),
                None => crate::msg!("errors.search.badRegex", reason = why),
            },
            Self::RegexTooBig => "[[errors.search.regexTooBig]]".to_string(),
        }
    }
}

impl From<SearchError> for String {
    fn from(e: SearchError) -> Self {
        e.message()
    }
}

/// A query ready to run: texts lowered, dates turned into limits.
#[derive(Debug)]
pub struct CompiledQuery {
    pub name: Option<NameMatcher>,
    pub extensions: Vec<String>,
    /// One bit per `TypeCategory`; 0 does not filter.
    pub categories: u16,
    pub min_bytes: u64,
    pub max_bytes: u64,
    /// Inclusive limits; nodes without a date never pass them.
    pub modified: Option<(i64, i64)>,
    pub path_include: Vec<Needle>,
    pub path_exclude: Vec<Needle>,
    pub cloud: Option<bool>,
    pub compressed: Option<bool>,
    pub hidden: Option<bool>,
    pub system: Option<bool>,
    pub kind: KindFilter,
}

impl SearchQuery {
    /// Without any criterion nothing is searched: listing the whole disk is not a search.
    pub fn is_empty(&self) -> bool {
        self.name.text.trim().is_empty()
            && self.extensions.iter().all(|e| e.trim().is_empty())
            && self.categories.is_empty()
            && self.min_bytes.is_none()
            && self.max_bytes.is_none()
            && self.modified == ModifiedFilter::default()
            && self.path_include.iter().all(|p| p.trim().is_empty())
            && self.path_exclude.iter().all(|p| p.trim().is_empty())
            && self.cloud.is_none()
            && self.compressed.is_none()
            && self.hidden.is_none()
            && self.system.is_none()
            && self.kind == KindFilter::Any
    }

    /// Checks the query and prepares it. `now` is Unix seconds: relative dates count back from it.
    pub fn compile(&self, now: i64) -> Result<CompiledQuery, SearchError> {
        let text = self.name.text.trim();
        if text.chars().count() > MAX_TEXT_CHARS {
            return Err(SearchError::NameTooLong);
        }
        let name = if text.is_empty() {
            None
        } else {
            Some(match self.name.mode {
                NameMode::Contains => {
                    if text.contains(['*', '?']) {
                        return Err(SearchError::WildcardInContains);
                    }
                    NameMatcher::Contains(Needle::new(text))
                }
                NameMode::Wildcard => NameMatcher::Wildcard(Wildcard::new(text)),
                NameMode::Regex => {
                    NameMatcher::Regex(compile_regex(text).map_err(|p| match p {
                        RegexProblem::Invalid(why) => SearchError::BadRegex(why),
                        RegexProblem::TooBig => SearchError::RegexTooBig,
                    })?)
                }
            })
        };

        let extensions = self
            .extensions
            .iter()
            .map(|e| e.trim().trim_start_matches("*.").trim_start_matches('.'))
            .filter(|e| !e.is_empty())
            .map(|e| {
                if e.contains(['\\', '/', '*', '?', ':', '.']) {
                    Err(SearchError::BadExtension(e.to_string()))
                } else {
                    Ok(e.to_lowercase())
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        if extensions.len() > MAX_LIST_ITEMS || self.categories.len() > MAX_LIST_ITEMS {
            return Err(SearchError::TooManyItems);
        }
        let categories = self
            .categories
            .iter()
            .fold(0u16, |bits, c| bits | (1 << (*c as u8)));

        let (min_bytes, max_bytes) = (
            self.min_bytes.unwrap_or(0),
            self.max_bytes.unwrap_or(u64::MAX),
        );
        if min_bytes > max_bytes {
            return Err(SearchError::SizeRange);
        }

        Ok(CompiledQuery {
            name,
            extensions,
            categories,
            min_bytes,
            max_bytes,
            modified: self.modified.limits(now)?,
            path_include: fragments(&self.path_include)?,
            path_exclude: fragments(&self.path_exclude)?,
            cloud: self.cloud,
            compressed: self.compressed,
            hidden: self.hidden,
            system: self.system,
            kind: self.kind,
        })
    }
}

impl ModifiedFilter {
    fn limits(&self, now: i64) -> Result<Option<(i64, i64)>, SearchError> {
        if *self == Self::default() {
            return Ok(None);
        }
        let mut low = self.after.unwrap_or(i64::MIN);
        let mut high = self.before.unwrap_or(i64::MAX);
        for span in [self.within, self.older_than].into_iter().flatten() {
            if span.amount == 0 || span.amount > MAX_RELATIVE_AMOUNT {
                return Err(SearchError::RelativeAmount);
            }
        }
        if let Some(span) = self.within {
            low = low.max(now.saturating_sub(span.seconds()));
        }
        if let Some(span) = self.older_than {
            high = high.min(now.saturating_sub(span.seconds()));
        }
        if low > high {
            return Err(SearchError::DateRange);
        }
        Ok(Some((low, high)))
    }
}

fn fragments(list: &[String]) -> Result<Vec<Needle>, SearchError> {
    let pieces: Vec<&str> = list
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    if pieces.len() > MAX_LIST_ITEMS {
        return Err(SearchError::TooManyItems);
    }
    pieces
        .into_iter()
        .map(|p| {
            if p.chars().count() > MAX_TEXT_CHARS {
                return Err(SearchError::TextTooLong);
            }
            Ok(Needle::new(&p.replace('/', "\\")))
        })
        .collect()
}
