//! Whether the product name of an installer is one of a program Windows lists as installed. It is
//! only a label: a false positive would tell the user something wrong, so the match is strict.

use std::collections::BTreeSet;

/// Words that name any installer. They never count for a match.
const GENERIC: &[&str] = &[
    "setup",
    "installer",
    "install",
    "installation",
    "update",
    "updater",
    "upgrade",
    "wizard",
    "application",
    "app",
    "software",
    "program",
    "version",
    "windows",
    "win",
    "x64",
    "x86",
    "x32",
    "amd64",
    "arm64",
    "32bit",
    "64bit",
    "bit",
    "bits",
    "edition",
    "for",
    "the",
    "and",
    "of",
    "release",
];

/// A name split in what tells the program (words), its main version or year, and its architecture.
#[derive(Debug, PartialEq, Eq)]
pub struct Parsed {
    words: Vec<String>,
    /// First number of every version or year in the name: `2010`, `6`, `23` (of `23.01`).
    versions: BTreeSet<String>,
    /// `32`, `64` or `arm64`.
    arch: BTreeSet<String>,
}

/// The words that tell programs apart: lower case, no punctuation, and without the words that
/// only say "installer". Versions and architectures are kept apart, not thrown away.
pub fn parse(name: &str) -> Parsed {
    let mut out = Parsed {
        words: Vec::new(),
        versions: BTreeSet::new(),
        arch: BTreeSet::new(),
    };
    for raw in name.split_whitespace() {
        let word: String = raw
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect();
        let trimmed = raw.trim_matches(|c: char| !c.is_alphanumeric());
        let numeric = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
        if word.is_empty() {
            continue;
        } else if let Some(arch) = architecture(&word) {
            out.arch.insert(arch.to_string());
        } else if numeric.starts_with(|c: char| c.is_ascii_digit())
            && numeric
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
        {
            let major: String = numeric.chars().take_while(char::is_ascii_digit).collect();
            out.versions.insert(major);
        } else if !GENERIC.contains(&word.as_str()) {
            out.words.push(word);
        }
    }
    out
}

fn architecture(word: &str) -> Option<&'static str> {
    match word {
        "x64" | "amd64" | "64bit" => Some("64"),
        "x86" | "x32" | "32bit" => Some("32"),
        "arm64" => Some("arm64"),
        _ => None,
    }
}

/// Enough to tell one program from another: two words, or one of at least four letters.
fn distinctive(t: &[String]) -> bool {
    t.len() >= 2 || t.first().is_some_and(|w| w.chars().count() >= 4)
}

/// Both say something about it and nothing of it is the same.
fn differ(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    !a.is_empty() && !b.is_empty() && a.is_disjoint(b)
}

/// The names Windows lists, ready to be compared.
pub struct Installed(Vec<Parsed>);

impl Installed {
    pub fn new(display_names: &[String]) -> Self {
        Self(
            display_names
                .iter()
                .map(|n| parse(n))
                .filter(|p| !p.words.is_empty())
                .collect(),
        )
    }

    /// The product name says the same program as one of the installed ones, word for word once
    /// the generic words are left out, and not another year, version or architecture of it when
    /// both say which.
    pub fn contains(&self, product_name: &str) -> bool {
        let p = parse(product_name);
        distinctive(&p.words)
            && self.0.iter().any(|i| {
                i.words == p.words && !differ(&i.versions, &p.versions) && !differ(&i.arch, &p.arch)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(names: &[&str]) -> Installed {
        Installed::new(&names.iter().map(ToString::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn the_same_product_with_other_version_or_setup_words_matches() {
        let i = installed(&[
            "Mozilla Firefox (x64 en-US)",
            "7-Zip 23.01 (x64)",
            "Notepad++ (64-bit x64)",
            "Git",
        ]);
        assert!(i.contains("7-Zip"));
        assert!(i.contains("7-Zip 23.09 Setup"));
        assert!(!i.contains("7-Zip 24.08 Setup"), "another main version");
        assert!(i.contains("Notepad++ Installer 8.6"));
        assert!(
            !i.contains("Git version 2.43.0"),
            "a single short word is not enough"
        );
        assert!(
            !i.contains("Mozilla Firefox"),
            "an extra word in the installed name"
        );
    }

    #[test]
    fn generic_words_alone_never_match() {
        let i = installed(&["Setup", "Update", "Windows Installer", "App"]);
        for p in [
            "Setup",
            "Installer",
            "Update",
            "Windows Setup",
            "Setup 2019",
            "Application Installer",
        ] {
            assert!(!i.contains(p), "{p}");
        }
    }

    #[test]
    fn a_different_program_or_a_short_prefix_does_not_match() {
        let i = installed(&["Microsoft Visual Studio Code", "Notepad++", "Python 3.12.1"]);
        assert!(!i.contains("Microsoft Visual Studio"));
        assert!(!i.contains("Visual Studio Code Insiders"));
        assert!(!i.contains("Studio"));
        assert!(!i.contains("Py"));
        assert!(i.contains("Python"));
        assert!(i.contains("Microsoft Visual Studio Code Setup"));
        assert!(!i.contains(""));
    }

    #[test]
    fn another_year_version_or_architecture_of_the_same_product_does_not_match() {
        let i = installed(&[
            "Microsoft Visual C++ 2010 x86 Redistributable - 10.0.40219",
            "Microsoft .NET SDK 6.0.400 (x64)",
        ]);
        assert!(!i.contains("Microsoft Visual C++ 2022 x86 Redistributable"));
        assert!(!i.contains("Microsoft Visual C++ 2010 x64 Redistributable"));
        assert!(!i.contains("Microsoft Visual C++ 2022 x64 Redistributable"));
        assert!(i.contains("Microsoft Visual C++ 2010 x86 Redistributable"));
        assert!(!i.contains("Microsoft .NET SDK 8.0.100"));
        assert!(!i.contains("Microsoft .NET SDK 6.0.400 (x86)"));
        assert!(i.contains("Microsoft .NET SDK 6.0.428 (x64)"));
        assert!(i.contains("Microsoft .NET SDK"), "nothing says another one");
    }

    #[test]
    fn a_short_single_word_is_not_enough() {
        let i = installed(&["Go", "VLC"]);
        assert!(!i.contains("Go"));
        assert!(!i.contains("VLC"));
    }

    #[test]
    fn no_installed_programs_labels_nothing() {
        assert!(!installed(&[]).contains("Firefox Browser"));
    }
}
