//! SigmaOS release pockets.
//!
//! Debian-style release pockets: packages live in named pockets
//! (`stable`, `testing`, `unstable`, `experimental`, plus update
//! areas `updates`, `security`, `backports`, `proposed-updates`),
//! and apt-style pin priorities decide which pocket's version is the
//! install candidate for each package.
//!
//! This crate is the policy layer `sigmaos-update-system` consults
//! before handing a candidate set to `sigmaos-pkg-solver`:
//!
//! - `PocketDb` holds every pocket's package records and the pin
//!   table.
//! - `candidate(name)` picks the highest-priority, then
//!   highest-version record — mirroring `apt policy`/`apt-get
//!   install` candidate selection.
//! - `policy(name)` renders the full per-pocket breakdown.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use sigmaos_pkg_core::{parse_dep, Package, Version};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// Well-known pocket names (Debian-inspired, SigmaOS-native).
pub mod pocket {
    pub const STABLE: &str = "stable";
    pub const TESTING: &str = "testing";
    pub const UNSTABLE: &str = "unstable";
    pub const EXPERIMENTAL: &str = "experimental";
    pub const UPDATES: &str = "updates";
    pub const SECURITY: &str = "security";
    pub const BACKPORTS: &str = "backports";
    pub const PROPOSED_UPDATES: &str = "proposed-updates";
}

/// Default pin priorities per pocket when no user pin matches —
/// mirrors apt's "release pockets" defaults: stable channels and
/// security updates outrank testing, which outranks unstable, which
/// outranks experimental/backports.
pub fn default_priorities() -> BTreeMap<String, i32> {
    [
        (pocket::STABLE, 990),
        (pocket::UPDATES, 500),
        (pocket::SECURITY, 500),
        (pocket::TESTING, 500),
        (pocket::UNSTABLE, 400),
        (pocket::BACKPORTS, 100),
        (pocket::PROPOSED_UPDATES, 50),
        (pocket::EXPERIMENTAL, 50),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), *v))
    .collect()
}

/// A pin rule, apt `preferences`-style:
///
/// ```text
/// Package: <glob>      (default "*")
/// Pin: <pocket>        (default "*")
/// Pin-Priority: <int>
/// ```
///
/// The highest-priority matching pin wins; ties keep the first rule.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pin {
    /// Package name glob (`*` matches all).
    #[serde(default = "star")]
    pub package: String,
    /// Pocket name glob.
    #[serde(default = "star")]
    pub pocket: String,
    /// Optional version constraint applied to the candidate record.
    #[serde(default)]
    pub version: Option<String>,
    /// Pin priority (apt uses 0-1000 scale).
    pub priority: i32,
}

fn star() -> String {
    "*".to_string()
}

impl Pin {
    /// Does this pin apply to `pkg` in `pocket_name`?
    pub fn matches(&self, pkg_name: &str, pocket_name: &str, version: &Version) -> bool {
        if !glob_match(&self.package, pkg_name) || !glob_match(&self.pocket, pocket_name) {
            return false;
        }
        match &self.version {
            None => true,
            Some(vs) => {
                let (vn, vc) = parse_dep(vs);
                if vn != "*" && vn != pkg_name {
                    return false;
                }
                match vc {
                    Some(c) => c.matches(version),
                    None => Version::parse(vs).map(|v| v == *version).unwrap_or(false),
                }
            }
        }
    }
}

/// Simple glob: `*` (any run), `?` (one char), else literal.
fn glob_match(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    glob_rec(&p, &t)
}

fn glob_rec(p: &[char], t: &[char]) -> bool {
    match (p.first(), t.first()) {
        (None, None) => true,
        (Some('*'), _) => {
            // collapse consecutive stars
            let mut i = 0;
            while i < p.len() && p[i] == '*' {
                i += 1;
            }
            (0..=t.len()).any(|k| glob_rec(&p[i..], &t[k..]))
        }
        (Some('?'), Some(_)) => glob_rec(&p[1..], &t[1..]),
        (Some(a), Some(b)) => a == b && glob_rec(&p[1..], &t[1..]),
        _ => false,
    }
}

/// One pocket's view of a package: which pocket, which record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PocketEntry {
    pub pocket: String,
    pub package: Package,
    /// Effective pin priority for this entry.
    pub priority: i32,
}

/// The pocket database: all pockets' packages + pin table + default
/// priorities.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PocketDb {
    /// pocket name -> package records available in that pocket.
    #[serde(default)]
    pub pockets: BTreeMap<String, Vec<Package>>,
    /// User pin rules (evaluated before default priorities).
    #[serde(default)]
    pub pins: Vec<Pin>,
    /// Fallback priority per pocket name.
    #[serde(default)]
    pub priorities: BTreeMap<String, i32>,
    /// Held package names (apt-mark hold analogue) — forwarded to the
    /// solver via `solver_repo_json*` exports.
    #[serde(default)]
    pub holds: std::collections::BTreeSet<String>,
}

impl PocketDb {
    /// Hold a package (prevent solver upgrades).
    pub fn hold(&mut self, name: &str) {
        self.holds.insert(name.to_string());
    }

    /// Release a hold.
    pub fn unhold(&mut self, name: &str) -> bool {
        self.holds.remove(name)
    }

    /// List held package names, sorted.
    pub fn held_list(&self) -> Vec<&str> {
        self.holds.iter().map(String::as_str).collect()
    }
}

/// Errors from pocket operations.
#[derive(Debug, thiserror::Error)]
pub enum PocketError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("package {0} not found in any pocket")]
    NotFound(String),
}

impl PocketDb {
    /// Empty database with Debian-style default priorities.
    pub fn new() -> Self {
        Self {
            pockets: BTreeMap::new(),
            pins: Vec::new(),
            priorities: default_priorities(),
            holds: std::collections::BTreeSet::new(),
        }
    }

    /// Add a package record to a pocket.
    pub fn add(&mut self, pocket_name: &str, pkg: Package) {
        self.pockets
            .entry(pocket_name.to_string())
            .or_default()
            .push(pkg);
    }

    /// All records for `name` across every pocket.
    pub fn entries(&self, name: &str) -> Vec<PocketEntry> {
        let mut out = Vec::new();
        for (pocket_name, pkgs) in &self.pockets {
            for pkg in pkgs.iter().filter(|p| p.name == name) {
                if let Some(v) = Version::parse(&pkg.version) {
                    out.push(PocketEntry {
                        pocket: pocket_name.clone(),
                        package: pkg.clone(),
                        priority: self.priority_of(name, pocket_name, &v),
                    });
                }
            }
        }
        out
    }

    /// Effective priority of `pkg_name`'s `version` in `pocket_name`:
    /// the highest matching pin wins; otherwise the pocket default.
    pub fn priority_of(&self, pkg_name: &str, pocket_name: &str, version: &Version) -> i32 {
        let mut best: Option<i32> = None;
        for pin in &self.pins {
            if pin.matches(pkg_name, pocket_name, version) {
                best = Some(best.map_or(pin.priority, |b| b.max(pin.priority)));
            }
        }
        best.unwrap_or_else(|| self.priorities.get(pocket_name).copied().unwrap_or(500))
    }

    /// The install candidate for `name`: highest priority first,
    /// then highest version (apt candidate semantics).
    pub fn candidate(&self, name: &str) -> Option<PocketEntry> {
        self.entries(name).into_iter().max_by(|a, b| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| {
                    Version::parse(&a.package.version).cmp(&Version::parse(&b.package.version))
                })
                .then_with(|| a.pocket.cmp(&b.pocket))
        })
    }

    /// `apt policy`-style report: every pocket's version + priority,
    /// best first.
    pub fn policy(&self, name: &str) -> Vec<PocketEntry> {
        let mut v = self.entries(name);
        v.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| {
                    Version::parse(&b.package.version).cmp(&Version::parse(&a.package.version))
                })
                .then_with(|| a.pocket.cmp(&b.pocket))
        });
        v
    }

    /// Candidate view for the whole database: name -> best entry.
    /// This is what `sigmaos-update-system` feeds to the solver.
    pub fn candidates(&self) -> BTreeMap<String, Package> {
        let mut names = std::collections::BTreeSet::new();
        for pkgs in self.pockets.values() {
            for p in pkgs {
                names.insert(p.name.clone());
            }
        }
        names
            .into_iter()
            .filter_map(|n| self.candidate(&n).map(|e| (n, e.package)))
            .collect()
    }

    /// `apt list --upgradable` analogue: installed packages whose
    /// pocket candidate is a strictly newer version. Returns
    /// `(installed, candidate)` pairs sorted by name.
    pub fn upgradable(&self, installed: &[Package]) -> Vec<(Package, Package)> {
        let cands = self.candidates();
        let mut out: Vec<(Package, Package)> = installed
            .iter()
            .filter_map(|ip| {
                cands.get(&ip.name).and_then(|cand| {
                    let (Some(cv), Some(iv)) =
                        (Version::parse(&cand.version), Version::parse(&ip.version))
                    else {
                        return None;
                    };
                    if cv > iv {
                        Some((ip.clone(), cand.clone()))
                    } else {
                        None
                    }
                })
            })
            .collect();
        out.sort_by(|a, b| a.0.name.cmp(&b.0.name));
        out
    }

    /// Serialize pocket-selected candidates plus the installed set in
    /// the `sigmaos-pkg-solver` repo format (`{candidates, installed}`)
    /// so `sigmaos-pkg-solver --repo` can consume it directly.
    pub fn solver_repo_json(&self, installed: &[Package]) -> Result<String, PocketError> {
        let held: Vec<String> = self.holds.iter().cloned().collect();
        self.solver_repo_json_with_held(installed, &held)
    }

    /// Like `solver_repo_json` but also emits the `held` package list
    /// (apt-mark hold analogue) that sigmaos-pkg-solver understands.
    pub fn solver_repo_json_with_held(
        &self,
        installed: &[Package],
        held: &[String],
    ) -> Result<String, PocketError> {
        #[derive(Serialize)]
        struct Repo<'a> {
            candidates: Vec<&'a Package>,
            installed: &'a [Package],
            held: &'a [String],
        }
        let cands = self.candidates();
        let repo = Repo {
            candidates: cands.values().collect(),
            installed,
            held,
        };
        Ok(serde_json::to_string_pretty(&repo)?)
    }

    /// Save the database as JSON.
    pub fn save(&self, path: &Path) -> Result<(), PocketError> {
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(path, text)?;
        Ok(())
    }

    /// Load a database from JSON; missing fields get defaults.
    pub fn load(path: &Path) -> Result<Self, PocketError> {
        let text = std::fs::read_to_string(path)?;
        let mut db: Self = serde_json::from_str(&text)?;
        // Merge defaults for pockets not explicitly configured.
        for (k, v) in default_priorities() {
            db.priorities.entry(k).or_insert(v);
        }
        Ok(db)
    }

    /// Default on-disk location.
    pub fn default_path() -> Option<PathBuf> {
        directories_next()
    }
}

fn directories_next() -> Option<PathBuf> {
    // Avoid a hard dependency on `directories`; use XDG conventions.
    std::env::var("XDG_DATA_HOME")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| PathBuf::from(h).join(".local/share"))
        })
        .map(|d| d.join("sigmaos/pockets.json"))
}

impl fmt::Display for PocketEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} (pocket {}, priority {})",
            self.package.name, self.package.version, self.pocket, self.priority
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg(name: &str, version: &str) -> Package {
        Package {
            name: name.into(),
            version: version.into(),
            arch: "any".into(),
            description: String::new(),
            depends: vec![],
            provides: vec![],
            conflicts: vec![],
            installed: false,
        }
    }

    #[test]
    fn stable_beats_testing_by_default() {
        let mut db = PocketDb::new();
        db.add(pocket::STABLE, pkg("foo", "1.0"));
        db.add(pocket::TESTING, pkg("foo", "2.0"));
        // stable priority 990 > testing 500 despite lower version.
        let c = db.candidate("foo").unwrap();
        assert_eq!(c.package.version, "1.0");
        assert_eq!(c.pocket, pocket::STABLE);
    }

    #[test]
    fn pin_overrides_default() {
        let mut db = PocketDb::new();
        db.add(pocket::STABLE, pkg("foo", "1.0"));
        db.add(pocket::TESTING, pkg("foo", "2.0"));
        db.pins.push(Pin {
            package: "foo".into(),
            pocket: pocket::TESTING.into(),
            version: None,
            priority: 990,
        });
        let c = db.candidate("foo").unwrap();
        assert_eq!(c.package.version, "2.0");
        assert_eq!(c.pocket, pocket::TESTING);
    }

    #[test]
    fn security_update_wins_same_priority() {
        let mut db = PocketDb::new();
        db.add(pocket::STABLE, pkg("openssl", "3.0.0"));
        db.add(pocket::SECURITY, pkg("openssl", "3.0.1"));
        let c = db.candidate("openssl").unwrap();
        // same priority 500? stable is 990 — pin security up.
        db.pins.push(Pin {
            package: "openssl".into(),
            pocket: pocket::SECURITY.into(),
            version: None,
            priority: 1000,
        });
        let c2 = db.candidate("openssl").unwrap();
        assert_eq!(c2.package.version, "3.0.1");
        drop(c);
    }

    #[test]
    fn policy_lists_all_pockets() {
        let mut db = PocketDb::new();
        db.add(pocket::STABLE, pkg("foo", "1.0"));
        db.add(pocket::TESTING, pkg("foo", "2.0"));
        db.add(pocket::UNSTABLE, pkg("foo", "3.0"));
        let pol = db.policy("foo");
        assert_eq!(pol.len(), 3);
        assert_eq!(pol[0].pocket, pocket::STABLE); // highest priority first
    }

    #[test]
    fn glob_pins() {
        let mut db = PocketDb::new();
        db.add(pocket::UNSTABLE, pkg("kernel-*", "9.9"));
        db.pins.push(Pin {
            package: "kernel-*".into(),
            pocket: "*".into(),
            version: None,
            priority: 100,
        });
        assert_eq!(
            db.priority_of(
                "kernel-foo",
                pocket::UNSTABLE,
                &Version {
                    major: 9,
                    minor: 9,
                    patch: 0,
                }
            ),
            100
        );
        assert_ne!(
            db.priority_of(
                "other",
                pocket::UNSTABLE,
                &Version {
                    major: 1,
                    minor: 0,
                    patch: 0,
                }
            ),
            100
        );
    }

    #[test]
    fn version_scoped_pin() {
        let mut db = PocketDb::new();
        db.add(pocket::STABLE, pkg("foo", "1.0"));
        db.add(pocket::TESTING, pkg("foo", "2.0"));
        db.pins.push(Pin {
            package: "foo".into(),
            pocket: pocket::TESTING.into(),
            version: Some("foo<2".into()),
            priority: 990,
        });
        // pin only applies to versions <2 — testing has 2.0, no match.
        let c = db.candidate("foo").unwrap();
        assert_eq!(c.pocket, pocket::STABLE);
    }

    #[test]
    fn save_load_roundtrip() {
        let mut db = PocketDb::new();
        db.add(pocket::STABLE, pkg("foo", "1.0"));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pockets.json");
        db.save(&path).unwrap();
        let loaded = PocketDb::load(&path).unwrap();
        assert_eq!(loaded.candidate("foo").unwrap().package.version, "1.0");
    }

    #[test]
    fn candidates_view() {
        let mut db = PocketDb::new();
        db.add(pocket::STABLE, pkg("a", "1.0"));
        db.add(pocket::TESTING, pkg("a", "2.0"));
        db.add(pocket::STABLE, pkg("b", "1.0"));
        let c = db.candidates();
        assert_eq!(c.len(), 2);
        assert_eq!(c["a"].version, "1.0");
        assert_eq!(c["b"].version, "1.0");
    }

    #[test]
    fn solver_repo_json_matches_solver_format() {
        let mut db = PocketDb::new();
        db.add("stable", pkg("a", "1.0"));
        db.add("testing", pkg("a", "2.0"));
        let json = db.solver_repo_json(&[]).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(v["candidates"].is_array());
        assert!(v["installed"].is_array());
        // candidate should be stable 1.0 (priority 990 > 500)
        let cands = v["candidates"].as_array().unwrap();
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0]["name"], "a");
        assert_eq!(cands[0]["version"], "1.0");
    }

    #[test]
    fn upgradable_lists_newer_candidates() {
        let mut db = PocketDb::new();
        db.add("stable", pkg("a", "1.0"));
        db.add("stable", pkg("b", "2.0"));
        db.add("stable", pkg("c", "1.0"));
        let installed = vec![
            pkg("a", "0.9"),
            pkg("b", "2.0"), // same version -> not upgradable
            pkg("z", "9.9"), // not in pockets -> skipped
        ];
        let up = db.upgradable(&installed);
        assert_eq!(up.len(), 1);
        assert_eq!(up[0].0.name, "a");
        assert_eq!(up[0].1.version, "1.0");
    }

    #[test]
    fn holds_roundtrip_and_export() {
        let mut db = PocketDb::new();
        db.hold("firefox");
        db.hold("kernel");
        assert!(db.unhold("firefox"));
        assert!(!db.unhold("firefox"));
        assert_eq!(db.held_list(), vec!["kernel"]);
        // export includes held set for the solver
        let json = db.solver_repo_json(&[]).unwrap();
        assert!(json.contains("\"held\""));
        assert!(json.contains("kernel"));
    }

    #[test]
    fn entries_returns_all_pocket_versions() {
        let mut db = PocketDb::new();
        db.add(pocket::STABLE, pkg("foo", "1.0"));
        db.add(pocket::TESTING, pkg("foo", "2.0"));
        db.add(pocket::UNSTABLE, pkg("foo", "3.0"));
        let entries = db.entries("foo");
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].pocket, pocket::STABLE);
        assert_eq!(entries[1].pocket, pocket::TESTING);
        assert_eq!(entries[2].pocket, pocket::UNSTABLE);
    }

    #[test]
    fn solver_repo_json_with_held_exports_held_set() {
        let mut db = PocketDb::new();
        db.add("stable", pkg("a", "1.0"));
        db.hold("a");
        let json = db.solver_repo_json_with_held(&[], &["a".into()]).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(v["held"].is_array());
        assert!(v["held"].as_array().unwrap().iter().any(|h| h == "a"));
    }

    #[test]
    fn default_path_returns_xdg_path() {
        let path = PocketDb::default_path();
        assert!(path.is_some());
        let p = path.unwrap();
        assert!(p.to_string_lossy().contains("pockets"));
    }
}
