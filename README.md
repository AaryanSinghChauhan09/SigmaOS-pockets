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

- [SigmaOS-build-system](https://github.com/AaryanSinghChauhan09/SigmaOS-build-system) — SigmaOS package build system
- [SigmaOS-ports](https://github.com/AaryanSinghChauhan09/SigmaOS-ports) — SigmaOS ports tree
- [SigmaOS-dkms](https://github.com/AaryanSinghChauhan09/SigmaOS-dkms) — SigmaOS dynamic kernel module support
- [SigmaOS-pkg-core](https://github.com/AaryanSinghChauhan09/SigmaOS-pkg-core) — SigmaOS package database & records
- [SigmaOS-pkg-solver](https://github.com/AaryanSinghChauhan09/SigmaOS-pkg-solver) — SigmaOS dependency solver
- [SigmaOS-update-system](https://github.com/AaryanSinghChauhan09/SigmaOS-update-system) — SigmaOS rolling-release update manager
- [SigmaOS-recovery-system](https://github.com/AaryanSinghChauhan09/SigmaOS-recovery-system) — SigmaOS snapshot & recovery utility
- [SigmaOS-rollback](https://github.com/AaryanSinghChauhan09/SigmaOS-rollback) — SigmaOS transactional rollback manager
