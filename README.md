# SigmaOS-pockets

SigmaOS component: **pockets** — Debian-style release pockets
(stable/testing/unstable + updates/security) with apt-style pin
priorities, per DISTRO_INSPIRATION_PLAN.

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

## See Also

Related SigmaOS **Package Management** repositories:

- [SigmaOS-build-system](../SigmaOS-build-system/README.md) — SigmaOS package build system
- [SigmaOS-ports](../SigmaOS-ports/README.md) — SigmaOS ports tree
- [SigmaOS-dkms](../SigmaOS-dkms/README.md) — SigmaOS dynamic kernel module support
- [SigmaOS-pkg-core](../SigmaOS-pkg-core/README.md) — SigmaOS package database & records
- [SigmaOS-pkg-solver](../SigmaOS-pkg-solver/README.md) — SigmaOS dependency solver
- [SigmaOS-update-system](../SigmaOS-update-system/README.md) — SigmaOS rolling-release update manager
- [SigmaOS-recovery-system](../SigmaOS-recovery-system/README.md) — SigmaOS snapshot & recovery utility
- [SigmaOS-rollback](../SigmaOS-rollback/README.md) — SigmaOS transactional rollback manager
