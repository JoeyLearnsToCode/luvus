//! Shared version ordering and requirement matching.
//!
//! Semver's `VersionReq::matches` rejects every prerelease unless a comparator
//! carries the same `major.minor.patch` *and* an explicit prerelease tag. Luvus
//! treats a prerelease as ordered against every other version instead, so
//! `0.14.4-alpha5` satisfies `>=0.13.4` while still sorting below `0.14.4`.

use std::cmp::Ordering;

use semver::{Comparator, Op, Version, VersionReq};

/// Parse a version, accepting an optional leading `v` and omitted minor or
/// patch components (`1.0` becomes `1.0.0`).
pub fn parse(input: &str) -> Option<Version> {
    let trimmed = input.trim().trim_start_matches('v');
    if let Ok(version) = Version::parse(trimmed) {
        return Some(version);
    }
    if trimmed.is_empty() || trimmed.contains(['-', '+']) {
        return None;
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    let normalized = match parts.as_slice() {
        [major] => format!("{major}.0.0"),
        [major, minor] => format!("{major}.{minor}.0"),
        _ => return None,
    };
    Version::parse(&normalized).ok()
}

/// Compare two versions with full semver ordering, including prerelease
/// identifiers (`alpha < alpha.1 < beta < rc.1 < release`, numeric identifiers
/// compared numerically). Returns `None` when either side is not a version.
pub fn compare(a: &str, b: &str) -> Option<Ordering> {
    Some(parse(a)?.cmp(&parse(b)?))
}

/// True when `latest` is a strictly higher version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    compare(latest, current) == Some(Ordering::Greater)
}

/// True when `version` satisfies `requirement`.
///
/// Unlike `VersionReq::matches`, a prerelease is evaluated by ordinary
/// comparator ordering against every comparator instead of being rejected for
/// lacking an explicit prerelease match.
pub fn requirement_matches(requirement: &VersionReq, version: &Version) -> bool {
    requirement
        .comparators
        .iter()
        .all(|comparator| comparator_matches(comparator, version))
}

fn comparator_matches(cmp: &Comparator, ver: &Version) -> bool {
    match cmp.op {
        Op::Exact | Op::Wildcard => matches_exact(cmp, ver),
        Op::Greater => matches_greater(cmp, ver),
        Op::GreaterEq => matches_exact(cmp, ver) || matches_greater(cmp, ver),
        Op::Less => matches_less(cmp, ver),
        Op::LessEq => matches_exact(cmp, ver) || matches_less(cmp, ver),
        Op::Tilde => matches_tilde(cmp, ver),
        Op::Caret => matches_caret(cmp, ver),
        _ => false,
    }
}

fn matches_exact(cmp: &Comparator, ver: &Version) -> bool {
    if ver.major != cmp.major {
        return false;
    }
    if let Some(minor) = cmp.minor {
        if ver.minor != minor {
            return false;
        }
    }
    if let Some(patch) = cmp.patch {
        if ver.patch != patch {
            return false;
        }
    }
    ver.pre == cmp.pre
}

fn matches_greater(cmp: &Comparator, ver: &Version) -> bool {
    if ver.major != cmp.major {
        return ver.major > cmp.major;
    }
    match cmp.minor {
        None => return false,
        Some(minor) => {
            if ver.minor != minor {
                return ver.minor > minor;
            }
        }
    }
    match cmp.patch {
        None => return false,
        Some(patch) => {
            if ver.patch != patch {
                return ver.patch > patch;
            }
        }
    }
    ver.pre.cmp(&cmp.pre).is_gt()
}

fn matches_less(cmp: &Comparator, ver: &Version) -> bool {
    if ver.major != cmp.major {
        return ver.major < cmp.major;
    }
    match cmp.minor {
        None => return false,
        Some(minor) => {
            if ver.minor != minor {
                return ver.minor < minor;
            }
        }
    }
    match cmp.patch {
        None => return false,
        Some(patch) => {
            if ver.patch != patch {
                return ver.patch < patch;
            }
        }
    }
    ver.pre.cmp(&cmp.pre).is_lt()
}

fn matches_tilde(cmp: &Comparator, ver: &Version) -> bool {
    if ver.major != cmp.major {
        return false;
    }
    if let Some(minor) = cmp.minor {
        if ver.minor != minor {
            return false;
        }
    }
    if let Some(patch) = cmp.patch {
        if ver.patch != patch {
            return ver.patch > patch;
        }
    }
    ver.pre.cmp(&cmp.pre).is_ge()
}

fn matches_caret(cmp: &Comparator, ver: &Version) -> bool {
    if ver.major != cmp.major {
        return false;
    }
    let Some(minor) = cmp.minor else {
        return true;
    };
    let Some(patch) = cmp.patch else {
        if cmp.major > 0 {
            return ver.minor >= minor;
        }
        return ver.minor == minor;
    };
    if cmp.major > 0 {
        if ver.minor != minor {
            return ver.minor > minor;
        }
        if ver.patch != patch {
            return ver.patch > patch;
        }
    } else if minor > 0 {
        if ver.minor != minor {
            return false;
        }
        if ver.patch != patch {
            return ver.patch > patch;
        }
    } else if ver.minor != minor || ver.patch != patch {
        return false;
    }
    ver.pre.cmp(&cmp.pre).is_ge()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req_matches(requirement: &str, version: &str) -> bool {
        let requirement = VersionReq::parse(requirement).unwrap();
        let version = parse(version).unwrap();
        requirement_matches(&requirement, &version)
    }

    #[test]
    fn ordering_handles_any_prerelease_identifiers() {
        assert_eq!(compare("0.14.4-alpha5", "0.13.4"), Some(Ordering::Greater));
        assert_eq!(compare("0.14.4-alpha5", "0.14.4"), Some(Ordering::Less));
        assert_eq!(compare("1.0.0-rc.1", "1.0.0"), Some(Ordering::Less));
        assert_eq!(compare("1.0.0", "1.0.0-rc.1"), Some(Ordering::Greater));
        assert_eq!(compare("1.0.0-alpha", "1.0.0-beta"), Some(Ordering::Less));
        assert_eq!(compare("1.0.0-beta", "1.0.0-rc.1"), Some(Ordering::Less));
        assert_eq!(compare("1.0.0-rc.1", "1.0.0-rc.2"), Some(Ordering::Less));
        assert_eq!(compare("1.0.0-alpha2", "1.0.0-alpha10"), Some(Ordering::Less));
        assert_eq!(compare("1.0.0-alpha.9", "1.0.0-alpha.10"), Some(Ordering::Less));
        assert_eq!(
            compare("1.0.0-preview.1", "1.0.0-preview.2"),
            Some(Ordering::Less)
        );
        assert_eq!(
            compare("1.0.0-dev.2", "1.0.0-dev.10"),
            Some(Ordering::Less)
        );
        assert_eq!(compare("1.0.0+build1", "1.0.0+build2"), Some(Ordering::Equal));
        assert_eq!(compare("v1.0.0", "1.0.0"), Some(Ordering::Equal));
        assert_eq!(compare("invalid", "1.0.0"), None);
    }

    #[test]
    fn requirements_accept_prereleases_by_normal_ordering() {
        assert!(req_matches(">=0.13.4", "0.14.4-alpha5"));
        assert!(req_matches(">=0.13.4", "0.14.4-beta.1"));
        assert!(req_matches(">=0.13.4", "0.14.4-preview.3"));
        assert!(req_matches(">=0.13.4", "0.14.4-rc1"));
        assert!(!req_matches(">=0.14.4", "0.14.4-alpha5"));
        assert!(req_matches(">=0.14.4-alpha2", "0.14.4-alpha5"));
        assert!(!req_matches(">=0.14.4-beta1", "0.14.4-alpha5"));
        assert!(req_matches("<0.14.4", "0.14.4-alpha5"));
        assert!(req_matches("<0.14.5", "0.14.4-alpha5"));
        assert!(req_matches("<=0.14.4", "0.14.4-alpha5"));
        assert!(req_matches("^0.14.0", "0.14.4-alpha5"));
        assert!(!req_matches("^0.14.4", "0.14.4-alpha5"));
        assert!(!req_matches("^0.13.4", "0.14.4-alpha5"));
        assert!(req_matches(">=0.13.4, <0.15.0", "0.14.4-alpha5"));
        assert!(req_matches("=0.14.4-alpha5", "0.14.4-alpha5"));
        assert!(!req_matches("=0.14.4", "0.14.4-alpha5"));
        assert!(req_matches(">=0.13.4", "0.14.4"));
        assert!(!req_matches(">=0.14.4", "0.14.3"));
    }

    #[test]
    fn parse_accepts_short_and_prefixed_versions() {
        assert_eq!(parse("1.0").unwrap(), Version::new(1, 0, 0));
        assert_eq!(parse("1").unwrap(), Version::new(1, 0, 0));
        assert_eq!(parse("v1.2.3").unwrap(), Version::new(1, 2, 3));
        assert_eq!(
            parse("1.0.0-alpha.1").unwrap(),
            Version::parse("1.0.0-alpha.1").unwrap()
        );
        assert!(parse("1.0-alpha.1").is_none());
        assert!(parse("invalid").is_none());
    }
}
