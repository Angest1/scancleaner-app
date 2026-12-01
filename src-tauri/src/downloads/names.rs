//! Whether the product name of an installer is one of a program Windows lists as installed. It is
//! only a label: a false positive would tell the user something wrong, so the match is strict.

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

/// The words that tell programs apart: lower case, no punctuation, and without version numbers,
/// words that only say "installer" or the architecture.
pub fn tokens(name: &str) -> Vec<String> {
    name.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .filter(|w| !w.is_empty() && !is_version(w) && !GENERIC.contains(&w.as_str()))
        .collect()
}

/// `2019`, `v2` and the like: a word with a number only.
fn is_version(word: &str) -> bool {
    let digits = word.strip_prefix('v').unwrap_or(word);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// Enough to tell one program from another: two words, or one of at least four letters.
fn distinctive(t: &[String]) -> bool {
    t.len() >= 2 || t.first().is_some_and(|w| w.chars().count() >= 4)
}

/// The names Windows lists, ready to be compared.
pub struct Installed(Vec<Vec<String>>);

impl Installed {
    pub fn new(display_names: &[String]) -> Self {
        Self(
            display_names
                .iter()
                .map(|n| tokens(n))
                .filter(|t| !t.is_empty())
                .collect(),
        )
    }

    /// The product name says the same program as one of the installed ones, word for word once
    /// the generic words and the numbers are left out.
    pub fn contains(&self, product_name: &str) -> bool {
        let t = tokens(product_name);
        distinctive(&t) && self.0.contains(&t)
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
        assert!(i.contains("7-Zip 24.08 Setup"));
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
