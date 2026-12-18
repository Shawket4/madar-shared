# Claude Code Conventions: madar-shared

I/O-free Rust crates shared by the backend (MadarRust) and the POS core (madar/rust-core), consumed by git tag. Read README.md for what lives here and how releases work.


## Madar brain: keep it current (owner rule, 2026-12-18)
The Madar brain vault (`~/ClaudeProjects/madar-brain` on the Linux box, `~/madar-brain` on the Mac; start at `00 Home.md`)
is Claude's shared memory for Madar across sessions and machines. **Updating it is part of done, in every session.**
- **Before work:** read the relevant `Features/`, `Decisions/` and `Repos/` notes and the code map instead of re-deriving.
- **After work that ships, changes behaviour, or settles a decision**, in the same session and before you report done:
  - update the `Features/` note(s): what changed, the new rules, the traps. Set `verified` to today only for what you
    checked against the code or a live system;
  - add or update a `Decisions/` note for every owner decision or new standing rule;
  - update the `Repos/` card (versions, tags), and log anything deployed in `Ops/Production.md`;
  - put designs and plans in `Specs/`;
  - after a backend release, run `Setup/refresh-reference.sh`. After a release that moves many files, regenerate
    `Code maps/` with graphify; never hand-edit them.
- **Before ending a session, ask:** did anything I did change behaviour, a version, an ops fact or a decision that the
  vault doesn't say yet? If yes, fix the vault first.
- The vault's hooks commit and push it. Never put secrets, dumps or customer data in it.

## Building
- **Faster builds: always `. scripts/dev-env.sh` first** in the shell that runs cargo (agents included). It turns on sccache (a compile cache shared by every worktree and agent) and, on Linux, the mold linker (much faster links of the big test binaries). Each part activates only when its tool is installed, so it is safe everywhere. Install once per machine: `cargo install --locked sccache`; Linux also `apt install mold clang`. Several worktrees or agents building at once: also give each its own `CARGO_TARGET_DIR`; sccache then shares the compiled dependencies between them. Never put the wrapper or linker in `.cargo/config.toml`: a machine or CI image without them would stop building.
