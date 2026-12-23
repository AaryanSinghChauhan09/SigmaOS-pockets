# SigmaOS-pockets

Debian-style release pockets — packages in named pockets with apt-style pin priorities.

## Structure

- `src/lib.rs` — library implementation
- `src/main.rs` — CLI entry point
- `docs/` — architecture, principles, testing, security docs

## Usage

```sh
# apt-policy-style view of which pocket wins for a package
sigmaos-pockets policy firefox

# The install candidate (highest pin priority, then highest version)
sigmaos-pockets candidate firefox

# Feed pocket candidates + installed set into the dependency solver
sigmaos-pockets export --installed installed.json --out repo.json
sigmaos-pkg-solver --repo repo.json solve firefox 'kernel>=6.0'
```

`export` serializes pocket-selected candidates and the installed set
in `sigmaos-pkg-solver`'s `{candidates, installed}` repo format, so
the pocket policy layer and the backtracking solver compose without
a shared dependency.

## License

GPL-3.0-or-later
## Documentation

Wiki documentation is available in the SigmaOS Wiki Staging repository:

- [SigmaOS Wiki Staging](https://github.com/AaryanSinghChauhan09/sigmaos-wiki-staging#SigmaOS-pockets) - Full Wiki documentation for all SigmaOS components

## What's next

- Declared next milestone: Integration with system profile
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

Related SigmaOS **Package Management** repositories:

- [SigmaOS-build-system](https://github.com/AaryanSinghChauhan09/SigmaOS-build-system) — SigmaOS package build system — build orchestration and packaging pipeline
- [SigmaOS-ports](https://github.com/AaryanSinghChauhan09/SigmaOS-ports) — BSD pkgsrc-style source ports tree — category index, dependency build plans, build-state tracking
- [SigmaOS-dkms](https://github.com/AaryanSinghChauhan09/SigmaOS-dkms) — Out-of-tree kernel module manager — add/remove modules, per-kernel coverage checks, status tracking
- [SigmaOS-pkg-core](https://github.com/AaryanSinghChauhan09/SigmaOS-pkg-core) — Package format core — name/version validation, dependency parsing, version-constraint matching
- [SigmaOS-pkg-solver](https://github.com/AaryanSinghChauhan09/SigmaOS-pkg-solver) — Backtracking dependency solver for SigmaOS with version selection, virtual provides, and conflict resolution
- [SigmaOS-update-system](https://github.com/AaryanSinghChauhan09/SigmaOS-update-system) — SigmaOS rolling release update system — channel/pocket-based update manager
- [SigmaOS-recovery-system](https://github.com/AaryanSinghChauhan09/SigmaOS-recovery-system) — SigmaOS system recovery and rollback system
- [SigmaOS-rollback](https://github.com/AaryanSinghChauhan09/SigmaOS-rollback) — System rollback: BTRFS snapshot management, pre-update snapshots, restore on failure
