//! Matching of names and paths without allocating per node: a search looks at every node of the
//! index, so the work per name has to stay in the order of a few comparisons.

use std::cmp::Ordering;

/// A text searched inside another, ignoring case.
#[derive(Debug, Clone)]
pub struct Needle {
    /// Lowered text.
    lower: String,
    /// Only ASCII: bytes can be compared one by one, whatever the name holds.
    ascii: bool,
}

impl Needle {
    pub fn new(text: &str) -> Self {
        Self {
            lower: text.to_lowercase(),
            ascii: text.is_ascii(),
        }
    }

    /// The text in lowercase.
    pub fn lower_bytes(&self) -> &[u8] {
        self.lower.as_bytes()
    }

    /// Only ASCII: bytes compared ignoring case give the exact answer.
    pub fn is_ascii(&self) -> bool {
        self.ascii
    }

    /// `true` if `haystack` holds the text.
    pub fn is_in(&self, haystack: &str) -> bool {
        if self.lower.is_empty() {
            return true;
        }
        if self.ascii {
            // A multi-byte character never holds an ASCII byte, so bytes are enough.
            contains_ascii_ci(haystack.as_bytes(), self.lower.as_bytes())
        } else if haystack.is_ascii() {
            false
        } else {
            haystack.to_lowercase().contains(&self.lower)
        }
    }

    /// The same on the bytes of a name, without checking that they are UTF-8 when the text is ASCII.
    pub fn is_in_bytes(&self, haystack: &[u8]) -> bool {
        if self.ascii {
            contains_ascii_ci(haystack, self.lower.as_bytes())
        } else {
            std::str::from_utf8(haystack).is_ok_and(|h| self.is_in(h))
        }
    }
}

/// `needle` has to be lowered already.
fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    let Some((&first, rest)) = needle.split_first() else {
        return true;
    };
    if haystack.len() < needle.len() {
        return false;
    }
    let last_start = haystack.len() - needle.len();
    (0..=last_start).any(|i| {
        haystack[i].to_ascii_lowercase() == first
            && haystack[i + 1..i + needle.len()]
                .iter()
                .zip(rest)
                .all(|(h, n)| h.to_ascii_lowercase() == *n)
    })
}

/// What a pattern asks for, when it is simple enough to do without walking it character by character.
#[derive(Debug, Clone)]
enum Shape {
    /// `name.txt`
    Exact(Vec<u8>),
    /// `name*`
    Prefix(Vec<u8>),
    /// `*.log`
    Suffix(Vec<u8>),
    /// `*part*`
    Inside(Needle),
    General,
}

/// A pattern where `*` is any text (even none) and `?` is any single character. It has to fit the
/// whole name, ignoring case.
#[derive(Debug, Clone)]
pub struct Wildcard {
    pattern: Vec<char>,
    shape: Shape,
}

impl Wildcard {
    pub fn new(pattern: &str) -> Self {
        let lowered: String = pattern.chars().flat_map(char::to_lowercase).collect();
        let shape = Self::shape_of(&lowered);
        Self {
            pattern: lowered.chars().collect(),
            shape,
        }
    }

    fn shape_of(p: &str) -> Shape {
        if !p.is_ascii() || p.contains('?') {
            return Shape::General;
        }
        let inner = p.trim_matches('*');
        if inner.contains('*') {
            return Shape::General;
        }
        match (
            p.starts_with('*'),
            p.ends_with('*') && p.len() > 1 || p == "*",
        ) {
            (false, false) => Shape::Exact(p.as_bytes().to_vec()),
            (false, true) => Shape::Prefix(inner.as_bytes().to_vec()),
            (true, false) => Shape::Suffix(inner.as_bytes().to_vec()),
            (true, true) => Shape::Inside(Needle::new(inner)),
        }
    }

    pub fn is_match(&self, name: &str) -> bool {
        self.is_match_bytes(name.as_bytes())
    }

    pub fn is_match_bytes(&self, name: &[u8]) -> bool {
        match &self.shape {
            Shape::Exact(p) => name.eq_ignore_ascii_case(p),
            Shape::Prefix(p) => name.len() >= p.len() && name[..p.len()].eq_ignore_ascii_case(p),
            Shape::Suffix(p) => {
                name.len() >= p.len() && name[name.len() - p.len()..].eq_ignore_ascii_case(p)
            }
            Shape::Inside(n) => n.is_in_bytes(name),
            Shape::General => std::str::from_utf8(name).is_ok_and(|n| self.walk(n)),
        }
    }

    fn walk(&self, name: &str) -> bool {
        let p = &self.pattern;
        let (mut pi, mut ti) = (0usize, 0usize);
        let mut star: Option<usize> = None;
        let mut mark = 0usize;
        while ti < name.len() {
            let Some(tc) = name[ti..].chars().next() else {
                break;
            };
            if pi < p.len() && (p[pi] == '?' || same_char(p[pi], tc)) {
                pi += 1;
                ti += tc.len_utf8();
            } else if pi < p.len() && p[pi] == '*' {
                star = Some(pi);
                mark = ti;
                pi += 1;
            } else if let Some(s) = star {
                // Let the last `*` swallow one more character and try again.
                pi = s + 1;
                mark += name[mark..].chars().next().map_or(1, char::len_utf8);
                ti = mark;
            } else {
                return false;
            }
        }
        while pi < p.len() && p[pi] == '*' {
            pi += 1;
        }
        pi == p.len()
    }
}

/// `lowered` is a character of the pattern, already lowered.
fn same_char(lowered: char, actual: char) -> bool {
    if actual.is_ascii() {
        lowered == actual.to_ascii_lowercase()
    } else {
        actual.to_lowercase().next() == Some(lowered)
    }
}

/// Compiled size the regex of a name may reach, and the memory its lazy automaton may use.
const REGEX_SIZE_LIMIT: usize = 1 << 20;

/// Why a regular expression was not accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegexProblem {
    /// Does not parse; the text says what is wrong.
    Invalid(String),
    /// Parses but is too big to compile within the limit.
    TooBig,
}

/// Compiles a regular expression for names: ignores case, runs in linear time (the engine has no
/// backtracking, so no pattern can hang the search) and refuses what compiles to too much.
pub fn compile_regex(pattern: &str) -> Result<regex::bytes::Regex, RegexProblem> {
    regex::bytes::RegexBuilder::new(pattern)
        .case_insensitive(true)
        .size_limit(REGEX_SIZE_LIMIT)
        .dfa_size_limit(REGEX_SIZE_LIMIT)
        .build()
        .map_err(|e| match e {
            regex::Error::CompiledTooBig(_) => RegexProblem::TooBig,
            other => RegexProblem::Invalid(short_reason(&other.to_string())),
        })
}

/// The last line that says what failed (`error: unclosed group`), without the drawing of the
/// pattern the library adds above it.
fn short_reason(full: &str) -> String {
    let line = full
        .lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("error:"))
        .unwrap_or_else(|| full.lines().next().unwrap_or(""))
        .trim();
    line.chars().take(120).collect()
}

/// Each task of the search clones its own: a clone has its own cache of the regex, so the
/// threads never wait for each other on it.
#[derive(Debug, Clone)]
pub enum NameMatcher {
    Contains(Needle),
    Wildcard(Wildcard),
    Regex(regex::bytes::Regex),
}

impl NameMatcher {
    #[inline]
    pub fn is_match(&self, name: &str) -> bool {
        self.is_match_bytes(name.as_bytes())
    }

    /// The name as it sits in the index.
    #[inline]
    pub fn is_match_bytes(&self, name: &[u8]) -> bool {
        match self {
            Self::Contains(n) => n.is_in_bytes(name),
            Self::Wildcard(w) => w.is_match_bytes(name),
            Self::Regex(r) => r.is_match(name),
        }
    }
}

/// Order of two names ignoring ASCII case.
pub fn cmp_names_ci(a: &str, b: &str) -> Ordering {
    a.bytes()
        .map(|c| c.to_ascii_lowercase())
        .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
}

/// The first 16 bytes of a name, lowered and packed so that comparing two of them as numbers is
/// the same as comparing the names up to there. Equal keys need the full comparison.
pub fn name_key(name: &str) -> u128 {
    let mut packed = [0u8; 16];
    for (slot, b) in packed.iter_mut().zip(name.bytes()) {
        *slot = b.to_ascii_lowercase();
    }
    u128::from_be_bytes(packed)
}

/// A folder's position and the first 12 bytes of a name in one number: it orders by folder and,
/// inside a folder, like the names up to there. Equal keys need the full comparison.
pub fn folder_name_key(folder_rank: u32, name: &str) -> u128 {
    let mut packed = [0u8; 12];
    for (slot, b) in packed.iter_mut().zip(name.bytes()) {
        *slot = b.to_ascii_lowercase();
    }
    let mut full = [0u8; 16];
    full[..4].copy_from_slice(&folder_rank.to_be_bytes());
    full[4..].copy_from_slice(&packed);
    u128::from_be_bytes(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_ignores_case_and_finds_inside() {
        let n = Needle::new("Log");
        assert!(n.is_in("system.LOG"));
        assert!(n.is_in("catalog.txt"));
        assert!(!n.is_in("lo.g"));
        assert!(Needle::new("").is_in("anything"));
    }

    #[test]
    fn contains_handles_non_ascii_on_both_sides() {
        assert!(Needle::new("ÁRBOL").is_in("mi árbol.txt"));
        assert!(Needle::new("ñ").is_in("niño.png"));
        assert!(!Needle::new("ñ").is_in("nino.png"));
        // An ASCII text is never found by accident inside a multi-byte character.
        assert!(!Needle::new("a").is_in("é"));
        assert!(Needle::new("ñ").is_in_bytes("niño".as_bytes()));
        // Bytes that are not text never match a text that is not ASCII.
        assert!(!Needle::new("ñ").is_in_bytes(&[0xff, 0xfe]));
    }

    #[test]
    fn wildcard_needs_the_whole_name() {
        let w = Wildcard::new("*.LOG");
        assert!(w.is_match("a.log"));
        assert!(w.is_match(".log"));
        assert!(!w.is_match("a.log.bak"));
        let w = Wildcard::new("report?.txt");
        assert!(w.is_match("report1.txt"));
        assert!(w.is_match("REPORTé.txt"));
        assert!(!w.is_match("report.txt"));
        assert!(!w.is_match("report12.txt"));
        assert!(Wildcard::new("*").is_match(""));
        assert!(Wildcard::new("a*b*c").is_match("aXXbYYc"));
        assert!(!Wildcard::new("a*b*c").is_match("aXXbYY"));
        // Backtracking over a star that first took too little.
        assert!(Wildcard::new("*ab*ab").is_match("xabxabab"));
    }

    #[test]
    fn simple_patterns_give_the_same_answer_as_the_general_walk() {
        let names = [
            "", "a", "ab", "abc", "b.LOG", "xabcx", "ABC", "é.log", "abcé", "log",
        ];
        for pattern in [
            "abc", "ab*", "*bc", "*b*", "*", "**", "*.log", "a*c", "ab?", "?*", "*é*",
        ] {
            let w = Wildcard::new(pattern);
            let general = Wildcard {
                shape: Shape::General,
                ..w.clone()
            };
            for name in names {
                assert_eq!(
                    w.is_match(name),
                    general.is_match(name),
                    "{pattern} vs {name}"
                );
            }
        }
    }

    #[test]
    fn a_regex_ignores_case_and_matches_anywhere_in_the_name() {
        let r = compile_regex(r"^report\d+\.(docx|pdf)$").unwrap();
        assert!(r.is_match(b"REPORT12.PDF"));
        assert!(!r.is_match(b"report.pdf"));
        assert!(!r.is_match(b"my report1.pdf"));
        assert!(compile_regex("log").unwrap().is_match(b"Catalog.txt"));
        assert!(compile_regex("a\u{f1}o")
            .unwrap()
            .is_match("MI A\u{d1}O".as_bytes()));
    }

    #[test]
    fn a_bad_regex_says_what_is_wrong_in_one_line() {
        match compile_regex("(ab") {
            Err(RegexProblem::Invalid(why)) => {
                assert!(!why.contains('\n') && !why.is_empty(), "{why}");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            compile_regex("[z-a]"),
            Err(RegexProblem::Invalid(_))
        ));
        // Lookaround and backreferences are not supported by the engine: refused, not slow.
        assert!(matches!(
            compile_regex("(?=a)b"),
            Err(RegexProblem::Invalid(_))
        ));
    }

    #[test]
    fn a_regex_that_compiles_to_too_much_is_refused() {
        assert!(matches!(
            compile_regex(r"(\w{200}){200}"),
            Err(RegexProblem::TooBig)
        ));
    }

    #[test]
    fn names_sort_without_looking_at_case() {
        use std::cmp::Ordering::*;
        assert_eq!(cmp_names_ci("Alpha", "beta"), Less);
        assert_eq!(cmp_names_ci("alpha", "ALPHA"), Equal);
        assert_eq!(cmp_names_ci("b", "A"), Greater);
    }

    #[test]
    fn the_folder_key_orders_by_folder_and_then_by_name() {
        assert!(folder_name_key(1, "zzz") < folder_name_key(2, "aaa"));
        assert!(folder_name_key(2, "Alpha") < folder_name_key(2, "beta"));
        assert_eq!(folder_name_key(2, "ALPHA"), folder_name_key(2, "alpha"));
        // Only the first 12 bytes count: the rest is for the full comparison.
        assert_eq!(
            folder_name_key(2, "report-123456.pdf"),
            folder_name_key(2, "report-123456.txt")
        );
    }

    #[test]
    fn the_key_orders_like_the_name() {
        let names = [
            "a",
            "A",
            "ab",
            "abcdefgh",
            "abcdefghi",
            "abcdefgi",
            "report-1234567.pdf",
            "report-1234568.pdf",
            "b",
            "é",
            "zz",
        ];
        for a in names {
            for b in names {
                let by_prefix = name_key(a).cmp(&name_key(b));
                if by_prefix != Ordering::Equal {
                    assert_eq!(by_prefix, cmp_names_ci(a, b), "{a} vs {b}");
                }
            }
        }
    }
}
