//! Release version ordering
//!
//! Release tags are free-form (`v1.2.3`, `jq-1.8.2`, `RELEASE_7_5`, `rust-v0.179.0`), so a
//! version is read as a numeric core after any tag prefix, plus whatever follows it.

/// Sort key of a version: core numbers, plain/later release over prerelease, then the suffix
type VersionKey = (Vec<u64>, bool, Vec<Token>);

/// A piece of a version suffix; numbers sort before words
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Token {
    Number(u64),
    Word(String),
}

/// Decide whether `latest` should replace `installed`
///
/// Comparable versions must be strictly newer, so a stale or rolled-back "latest" release
/// never downgrades. Without a numeric core on both sides (e.g. `nightly`) it falls back to
/// "differs".
pub fn should_update(installed: &str, latest: &str) -> bool {
    match (version_key(installed), version_key(latest)) {
        (Some(old), Some(new)) => new > old,
        _ => installed != latest,
    }
}

/// Returns true if `new` is strictly newer than `old`; false when they cannot be ordered
pub fn is_newer_version(old: &str, new: &str) -> bool {
    matches!((version_key(old), version_key(new)), (Some(old), Some(new)) if new > old)
}

/// `version` without its tag prefix (`rust-v0.179.0` -> `0.179.0`), for display only: looking a
/// release up needs the full tag. Unchanged when no dotted number follows the prefix.
pub fn display_version(version: &str) -> &str {
    if version.contains("://") {
        return version; // a script's version is its URL
    }
    match numeric_core(version.as_bytes()) {
        Some((start, end)) if version[start..end].contains(['.', '_']) => &version[start..],
        _ => version,
    }
}

/// [`display_version`] as `v1.2.3`; a word such as `local` or `nightly` gets no `v`
pub fn v_version(version: &str) -> String {
    let shown = display_version(version);
    if shown.starts_with(|c: char| c.is_ascii_digit()) {
        format!("v{shown}")
    } else {
        shown.to_string()
    }
}

/// The sort key of `version`, or None when it has no numeric core
fn version_key(version: &str) -> Option<VersionKey> {
    let (start, end) = numeric_core(version.as_bytes())?;
    let mut core: Vec<u64> = version[start..end]
        .split(['.', '_'])
        .map(parse_number)
        .collect();
    while core.last() == Some(&0) {
        core.pop(); // 1.0 == 1.0.0
    }

    let suffix = tokens(&version[end..]);
    let word = suffix.iter().find_map(|t| match t {
        Token::Word(w) => Some(w.as_str()),
        Token::Number(_) => None,
    });
    let prerelease =
        word.is_some_and(|w| matches!(w, "alpha" | "beta" | "rc" | "dev") || w.starts_with("pre"));
    Some((core, !prerelease, suffix))
}

/// Byte range of the numeric core, best candidate first:
/// a dotted (or `_`-separated) number starting a word, a dotted number inside one (`go1.22`),
/// then a lone number that is a word of its own (`nightly-2`, `2024-01-15`, not `9fe2ab1`)
fn numeric_core(v: &[u8]) -> Option<(usize, usize)> {
    let digit = |i: usize| v.get(i).is_some_and(u8::is_ascii_digit);
    let alnum = |i: usize| v.get(i).is_some_and(u8::is_ascii_alphanumeric);
    // Start of a word, or a `v` that starts one
    let word_start = |i: usize| {
        i == 0
            || !alnum(i - 1)
            || (v[i - 1].eq_ignore_ascii_case(&b'v') && (i == 1 || !alnum(i - 2)))
    };
    let run_end = |start: usize, separators: &[u8]| {
        let mut end = start;
        while digit(end) || (v.get(end).is_some_and(|c| separators.contains(c)) && digit(end + 1)) {
            end += 1;
        }
        end
    };
    // `15` in `2024-01-15.2` continues a number, so it is not where the version starts
    let continues = |i: usize| {
        i >= 2 && v[i - 1] == b'-' && digit(i - 2) && {
            let mut j = i - 2;
            while j > 0 && digit(j - 1) {
                j -= 1;
            }
            word_start(j)
        }
    };

    let starts: Vec<usize> = (0..v.len())
        .filter(|&i| digit(i) && (i == 0 || !digit(i - 1)) && !continues(i))
        .collect();
    let multi = |start: usize, separators: &[u8]| {
        let end = run_end(start, separators);
        (end > run_end(start, &[])).then_some((start, end))
    };

    let words = || starts.iter().copied().filter(|&i| word_start(i));
    words()
        .find_map(|i| multi(i, b"._"))
        .or_else(|| starts.iter().find_map(|&i| multi(i, b".")))
        .or_else(|| {
            words()
                .map(|i| (i, run_end(i, &[])))
                .find(|&(_, end)| !alnum(end))
        })
}

/// Split a suffix into numbers and lowercase words, dropping separators
fn tokens(suffix: &str) -> Vec<Token> {
    suffix
        .split(|c: char| !c.is_ascii_alphanumeric())
        .flat_map(|part| {
            part.as_bytes()
                .chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit())
        })
        .map(|chunk| {
            let text = String::from_utf8_lossy(chunk);
            if chunk[0].is_ascii_digit() {
                Token::Number(parse_number(&text))
            } else {
                Token::Word(text.to_ascii_lowercase())
            }
        })
        .collect()
}

/// Digits as a number; absurdly long ones saturate
fn parse_number(digits: &str) -> u64 {
    digits.parse().unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `versions` are strictly ascending
    fn assert_ascending(versions: &[&str]) {
        for (i, old) in versions.iter().enumerate() {
            assert!(!should_update(old, old), "{old} == {old}");
            for new in &versions[i + 1..] {
                assert!(should_update(old, new), "{old} < {new}");
                assert!(!should_update(new, old), "{new} > {old}");
            }
        }
    }

    #[test]
    fn displays_versions_without_tag_prefix() {
        for (version, shown) in [
            ("1.2.3", "v1.2.3"),
            ("10", "v10"),
            ("2024-01-15", "v2024-01-15"),
            ("rust-v0.179.0", "v0.179.0"),
            ("basalt/v0.14.0", "v0.14.0"),
            ("release-1.10.0-tag", "v1.10.0-tag"),
            ("RELEASE_7_5", "v7_5"),
            ("nightly-2", "nightly-2"),
            ("local", "local"),
            ("https://x/v1.2/a.sh", "https://x/v1.2/a.sh"),
        ] {
            assert_eq!(v_version(version), shown);
        }
    }

    #[test]
    fn orders_plain_versions() {
        assert_ascending(&[
            "0.9.0", "0.10.12", "0.14.1", "1.0", "1.0.1", "1.3", "v2.0.0", "10",
        ]);
        assert!(!should_update("v1.2.0", "1.2"));
    }

    #[test]
    fn prereleases_sort_before_the_release_and_other_suffixes_after() {
        assert_ascending(&[
            "1.0.0-alpha",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0-rc2",
            "1.0.0",
            "1.0.0-1",
            "1.0.1-pre",
            "1.0.1-preview.2",
            "1.0.1",
        ]);
        assert_ascending(&["3.8-rc", "3.8", "3.8a", "3.8b", "3.9"]);
    }

    /// Every odd tag in the live bucket, with a plausible older and newer release
    #[test]
    fn orders_the_tag_shapes_in_the_bucket() {
        for tags in [
            [
                "release-1.9.2-tag",
                "release-1.10.0-tag",
                "release-1.10.1-tag",
            ],
            ["0.5.1-beta", "0.6.0-beta", "0.6.1-beta"],
            ["RELEASE_7_4", "RELEASE_7_5", "RELEASE_7_10"],
            ["rust-v0.99.0", "rust-v0.179.0", "rust-v0.180.0"],
            ["basalt/v0.9.1", "basalt/v0.14.0", "basalt/v1.0.0"],
            ["bun-v1.4.9", "bun-v1.5.0", "bun-v1.5.1"],
            ["jq-1.7.1", "jq-1.8.2", "jq-2.0.0"],
            ["3.8", "3.8a", "3.9"],
            ["mosh-1.3.2", "mosh-1.4.0", "mosh-1.4.1"],
            ["release-1.36.0", "release-1.37.0", "release-2.0.0"],
        ] {
            assert_ascending(&tags);
        }
        // `latest` (FFmpeg-Builds) has no version to compare
        assert!(!should_update("latest", "latest"));
    }

    #[test]
    fn digits_in_the_project_name_are_not_the_version() {
        assert_ascending(&["aria2-1.9.0", "aria2-1.37.0"]);
        assert_ascending(&["N_m3u8DL-RE_v0.5.1", "N_m3u8DL-RE_v0.6.0"]);
        assert_ascending(&["go1.9.2", "go1.22.0"]);
    }

    #[test]
    fn orders_dates_and_falls_back_to_differs_for_unordered_tags() {
        assert_ascending(&["2024-01-15", "2024-01-15.2", "2024-02-01", "2025-01-01"]);
        assert_ascending(&["nightly-1", "nightly-2"]);
        for (a, b) in [
            ("nightly-9fe2ab1", "nightly-1ab3c4d"),
            ("nightly", "v1.0.0"),
            ("local", "1.0.0"),
        ] {
            assert!(should_update(a, b) && should_update(b, a));
            assert!(!is_newer_version(a, b) && !is_newer_version(b, a));
        }
    }
}
