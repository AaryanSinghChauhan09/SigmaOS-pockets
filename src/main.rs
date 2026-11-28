//! CLI for sigmaos-pockets.

use clap::{Parser, Subcommand};
use sigmaos_pkg_core::Package;
use sigmaos_pockets::{PocketDb, PocketError};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "sigmaos-pockets", about = "SigmaOS release pocket manager")]
struct Cli {
    /// Pocket database JSON (default: ~/.local/share/sigmaos/pockets.json).
    #[arg(long, global = true)]
    db: Option<PathBuf>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show `apt policy`-style breakdown for a package.
    Policy { name: String },
    /// Show the install candidate for a package.
    Candidate { name: String },
    /// List all pockets and package counts.
    Pockets,
    /// List candidate versions for every package.
    Candidates,
    /// Add a package record (JSON on stdin/file) to a pocket.
    Add {
        /// Pocket name (stable, testing, unstable, security, ...).
        pocket: String,
        /// JSON file with a Package record or array of records.
        file: PathBuf,
    },
    /// Add a pin rule.
    Pin {
        /// Package glob (default *).
        #[arg(long, default_value = "*")]
        package: String,
        /// Pocket glob (default *).
        #[arg(long, default_value = "*")]
        pocket: String,
        /// Optional version constraint.
        #[arg(long)]
        version: Option<String>,
        /// Pin priority.
        #[arg(long)]
        priority: i32,
    },
    /// Save the database.
    Save,
    /// Hold a package against upgrades.
    Hold { name: String },
    /// Release a hold.
    Unhold { name: String },
    /// Remove pin rules for a package name.
    Unpin { package: String },
    /// List pin rules.
    Pins,
    /// List held packages.
    Holds,
    /// List installed packages with a newer pocket candidate
    /// (`apt list --upgradable` analogue). Requires --installed.
    Upgradable {
        /// JSON file with installed Package records.
        #[arg(long)]
        installed: PathBuf,
    },
    /// Export pocket-selected candidates + installed set as a
    /// sigmaos-pkg-solver repo JSON (stdout or --out file).
    Export {
        /// JSON file with installed Package records (optional).
        #[arg(long)]
        installed: Option<PathBuf>,
        /// JSON file with held package names (optional).
        #[arg(long)]
        held: Option<PathBuf>,
        /// Write to file instead of stdout.
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn db_path(cli: &Option<PathBuf>) -> PathBuf {
    cli.clone()
        .or_else(PocketDb::default_path)
        .unwrap_or_else(|| PathBuf::from("pockets.json"))
}

fn load(cli: &Option<PathBuf>) -> Result<PocketDb, PocketError> {
    let p = db_path(cli);
    if p.exists() {
        PocketDb::load(&p)
    } else {
        Ok(PocketDb::new())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let cli = Cli::parse();
    let path = db_path(&cli.db);
    match cli.command {
        Commands::Policy { name } => {
            let db = load(&cli.db)?;
            let pol = db.policy(&name);
            if pol.is_empty() {
                println!("{}:", name);
                println!("  (none)");
            } else {
                println!("{}:", name);
                for e in pol {
                    println!(
                        "  {:<22} {:<12} priority {}",
                        e.package.version, e.pocket, e.priority
                    );
                }
                if let Some(c) = db.candidate(&name) {
                    println!("  candidate: {} ({})", c.package.version, c.pocket);
                }
            }
        }
        Commands::Candidate { name } => {
            let db = load(&cli.db)?;
            match db.candidate(&name) {
                Some(c) => println!("{} {} ({})", c.package.name, c.package.version, c.pocket),
                None => {
                    eprintln!("{}: not found", name);
                    std::process::exit(1);
                }
            }
        }
        Commands::Pockets => {
            let db = load(&cli.db)?;
            for (p, pkgs) in &db.pockets {
                let prio = db.priorities.get(p).copied().unwrap_or(500);
                println!("{:<18} {:>4} package(s)  priority {}", p, pkgs.len(), prio);
            }
            if !db.holds.is_empty() {
                println!("holds: {} package(s) held", db.holds.len());
            }
        }
        Commands::Candidates => {
            let db = load(&cli.db)?;
            for (name, pkg) in db.candidates() {
                println!("{} {}", name, pkg.version);
            }
        }
        Commands::Add { pocket: pk, file } => {
            let text = std::fs::read_to_string(&file)?;
            let pkgs: Vec<Package> = serde_json::from_str(&text)
                .or_else(|_| serde_json::from_str::<Package>(&text).map(|p| vec![p]))?;
            let n = pkgs.len();
            let mut db = load(&cli.db)?;
            for p in pkgs {
                db.add(&pk, p);
            }
            db.save(&path)?;
            println!("added {} package(s) to {}", n, pk);
        }
        Commands::Pin {
            package,
            pocket: pk,
            version,
            priority,
        } => {
            let mut db = load(&cli.db)?;
            db.pins.push(sigmaos_pockets::Pin {
                package,
                pocket: pk,
                version,
                priority,
            });
            db.save(&path)?;
            println!("pin saved to {}", path.display());
        }
        Commands::Hold { name } => {
            let mut db = load(&cli.db)?;
            db.hold(&name);
            db.save(&path)?;
            println!("held {}", name);
        }
        Commands::Unhold { name } => {
            let mut db = load(&cli.db)?;
            if db.unhold(&name) {
                db.save(&path)?;
                println!("unheld {}", name);
            } else {
                println!("{} was not held", name);
            }
        }
        Commands::Unpin { package } => {
            let mut db = load(&cli.db)?;
            let before = db.pins.len();
            db.pins.retain(|p| p.package != package);
            let removed = before - db.pins.len();
            if removed > 0 {
                db.save(&path)?;
            }
            println!("removed {} pin rule(s) for {}", removed, package);
        }
        Commands::Pins => {
            for p in &load(&cli.db)?.pins {
                println!(
                    "{} {} {} -> priority {}",
                    p.package,
                    p.pocket,
                    p.version.as_deref().unwrap_or("*"),
                    p.priority
                );
            }
        }
        Commands::Holds => {
            for h in load(&cli.db)?.held_list() {
                println!("{}", h);
            }
        }
        Commands::Save => {
            let db = load(&cli.db)?;
            db.save(&path)?;
            println!("saved {}", path.display());
        }
        Commands::Upgradable { installed } => {
            let db = load(&cli.db)?;
            let pkgs: Vec<Package> = serde_json::from_str(&std::fs::read_to_string(installed)?)?;
            for (old, new) in db.upgradable(&pkgs) {
                if db.holds.contains(&old.name) {
                    println!("{} {} -> {} (held)", old.name, old.version, new.version);
                } else {
                    println!("{} {} -> {}", old.name, old.version, new.version);
                }
            }
        }
        Commands::Export {
            installed,
            held,
            out,
        } => {
            let db = load(&cli.db)?;
            let installed_pkgs: Vec<Package> = match installed {
                Some(f) => serde_json::from_str(&std::fs::read_to_string(f)?)
                    .unwrap_or_else(|_| Vec::new()),
                None => Vec::new(),
            };
            let held_pkgs: Vec<String> = match held {
                Some(f) => serde_json::from_str(&std::fs::read_to_string(f)?)
                    .unwrap_or_else(|_| Vec::new()),
                None => Vec::new(),
            };
            let json = db.solver_repo_json_with_held(&installed_pkgs, &held_pkgs)?;
            match out {
                Some(p) => {
                    std::fs::write(&p, &json)?;
                    println!("wrote {}", p.display());
                }
                None => print!("{}", json),
            }
        }
    }
    Ok(())
}
