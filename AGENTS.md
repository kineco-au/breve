# Breve — agent rules

This repository is Breve, an open-source plain-text music notation: the
language ([`spec/`](spec/README.md)), a library that parses, converts and
renders it (`crates/breve`), a command line, a renderer and WebAssembly
bindings. A notation server is built on the library as a separate product.
Planned work is in [`docs/stories/`](docs/stories/README.md).

## Definition of Done

- Run formatting checks and unit tests - all warnings and errors must be fixed
- For new features there must be covering unit tests
- Changes to the repo structure, architecture, or core tool chain should be documented in the README
- A change to the language is made in `spec/SPEC.md` as part of the story that needs it, with its examples, and listed in `spec/CHANGELOG.md`
- Story docs and the index table in `docs/stories/README.md` updated with the implementation details and the latest state - completed stories moved to `05_completed`, unblocked stories moved to `03_ready`

## Workflow

- Every new piece of work beyond a bug fix is captured in a story doc in `docs/stories/` before it is built: a new feature, a change in behaviour, new tooling or scripts, a refactor with a purpose, or a decision the user makes. Write the story (or add to the story it belongs to), list it in `docs/stories/README.md`, then start. A bug fix needs no story of its own, but one found while building a story is recorded in that story's As built
- Prompt for a decision for all important architectural decisions before starting work
- Put each language decision with a visible effect as a demo in `docs/demos/` (shape in `docs/demos/README.md`); the notation server's `demo` service shows this checkout's demos at `http://127.0.0.1:8070/demos/{name}` for the user to choose from. Record the decision in the demo list and the story that needed it
- Push back on any requests which don't make sense or where there's a simpler alternative
- Move a story doc to `docs/stories/04_in_progress` before starting work on it
- Move a story doc to `docs/stories/05_completed` once tested and all acceptance criteria are met
- Each time a story is closed, check every `**Depends on:**` in `docs/stories/02_backlog` and move each story whose dependencies are now all in `05_completed` to `03_ready`, updating its row in `docs/stories/README.md`
- Planned work is a story, not a section of an info doc: the docs at the root of `docs/` describe what exists and why, and point at a story by number for what is still to come
- An idea not yet decided on is a proposal, not a story: one file in `docs/proposals`, listed in its README with its status. Write stories from it only once it is accepted

## Boundaries

- The spec (`spec/`) describes the language only: it never names the library or the command line, and nothing in it depends on them
- The library (`crates/breve`) never depends on what is built on it; what a server or other program needs from it is public API
- Nothing here names or describes the notation server's internals: its code, contracts and stories are kept with it
- Do not store lengthy commentary in code files, prefer storing implementation details in md files in the docs directory

## Scripts

- The project's build, check, test and format commands run in the `dev` container, `docker compose run --rm dev <command>`, never on the host. The toolchain is pinned in `rust-toolchain.toml` and baked into the image (`docker/dev.Dockerfile`); a tool the project needs is added to the image, never installed locally
- Non-destructive shell commands and Python scripts (reading and searching files, editing docs, `curl` to a running server, `git status`) may run on the host; anything that builds, checks, tests or formats the project goes through the container
- Every build, check, test and packaging command is a script in `[workspace.metadata.scripts]` in the root `Cargo.toml`, run as `docker compose run --rm dev cargo run-script <name>`
- Never call `cargo test`, `cargo fmt`, `cargo clippy`, `wasm-pack` or any other tool directly when a script exists for it; if none does, add one rather than running the command ad hoc
- A new command is added to the scripts table, not to the README or a shell file; the README lists the scripts
- Scripts are single shell strings: chain steps with `&&`, and call other scripts with `cargo run-script <name>`. Keep them POSIX-shell only
- Anything more than a sequence of commands is written in Rust as a binary in the workspace, and named in the scripts table like any other script
- The `check` script (format check and lint) and the `test` script are what the definition of done means; `fmt` formats in place
- One-time setup: `docker compose build dev`, and again whenever `rust-toolchain.toml` or `docker/dev.Dockerfile` changes
- One exception: `install.sh`, at the root, is a user's installer, not a development command: it downloads a release and installs it without Docker. It is the only shell script; development commands still go in the scripts table
- `cargo-run-script` is installed in the image from a pinned commit, not crates.io: the published 0.2.0 exits 0 when a script fails

## Testing

- Run tests through the scripts, never the test frameworks directly
- Run tests in the background and report when complete
