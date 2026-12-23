# AGENTS.md — SigmaOS-chgrp

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; feature branches only for work needing tests.
- Tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.
- Fidelity target: byte-identical observable behaviour vs the reference
  tool where applicable.

## Component notes

- chgrp(1)-compatible group changer — shares the chown-core engine
  with SigmaOS-chown (same fts-equivalent walker, RCH_status
  restricted_chown, verbose describe_change, preserve-root failsafe).
- Faithful port of GNU coreutils chgrp.c + chown-core.c: getopt_long
  "HLPRcfhv" (no --from), -H/-L/-P traversal, --dereference/
  --no-dereference, --reference, -R/-c/-f/-v/-h.
- parse_group: getgrnam then base-10 xstrtoumax whole-string <=
  GID_T_MAX; empty spec -> gid -1 (no change); "invalid group" uses
  locale quote().
- src/lib.rs is a copy of the SigmaOS-chown engine plus parse_group;
  NSS via libc (same precedent as SigmaOS-id); unsafe confined to
  src/lib.rs.
- Known divergence: same GNU uninitialized-memory uid quirk as chown
  on dangling-symlink verbose output.
- Differential contract: stdout/stderr/exit + resulting tree group
  ownership byte-identical to GNU chgrp 9.4.

## Repository Skill

- Read `.agents/skills/sigmaos-chgrp-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
