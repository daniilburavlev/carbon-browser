# AGENTS.md

Guidance for AI agents (and humans) working in this repository.

## Project

**Carbon** is a tiny web browser engine built from scratch in Rust for learning
purposes. It is a Cargo workspace (MIT licensed, `edition = "2024"`,
`rust-version = "1.98"`).

## Repository layout

The workspace is defined in the root `Cargo.toml` with `resolver = "2"`. Members:

| Crate            | Kind    | Responsibility |
|------------------|---------|----------------|
| `engine`         | lib+bin | Binary entry point; wires the whole pipeline together (`engine/src/main.rs` → `engine::run`). CLI parsing in `engine/src/cli.rs`, fetching in `engine/src/net.rs`. |
| `parser`         | lib     | The core engine stages: `html/` (tokenizer → tree builder → DOM), `css.rs`, `style.rs` (cascade → `StyledNode`), `layout.rs` (`LayoutBox`, `Dimensions`, `Rectangle`). Has no external dependencies — keep it that way. |
| `render`         | lib     | wgpu/winit presentation layer: `app.rs`, `render_loop.rs`, `event.rs`, `command.rs` (`build_display_commands`), `state.rs`, `text.rs`. Assets (fonts) live in `render/assets/`. |
| `network`        | lib     | URL handling and the HTTP client (`url/`, `client/`, `util.rs`). Contains a criterion benchmark in `network/benches/`. |
| `cache`          | lib     | Caching primitives (uses `dashmap`). |
| `common`         | lib     | Shared error type: `common::error::AppError` and the `AppResult<T>` alias. |
| `common-macros`  | lib     | Proc-macro crate (`syn` / `quote` / `proc-macro2` / `heck`), re-exported through `common`. Tests in `common-macros/tests/`. |
| `runner`         | bin     | Secondary/dev binary target. |

Non-crate directories:

- `example/` — sample documents (`index.html`, `hackernews.html`, `style.css`) used as manual test input. **Not** a workspace member.
- `parser/assets/` — CSS fixture used by parser code/tests.

## Build, run, test

```bash
# Build everything
cargo build --workspace

# Run the engine on a local document
cargo run -p engine -- --html example/index.html --css example/style.css

# Run the engine against a remote URL
cargo run -p engine -- --url https://example.com

# Tests / lints / docs
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all -- --check

# Benchmarks (criterion, HTML reports)
cargo bench -p network
```

The binary crate is `engine` (plus `runner`). Library crates are not runnable.

## Architectural rules

1. **The pipeline order is fixed.** `engine` drives it and nothing else should:
   `Html::parse` → `Stylesheet` → `StyledNode::style_tree` → `LayoutBox::tree`
   → `build_display_commands` → `RenderLoop`/`RenderEvent::Render`.
2. **Dependencies flow one way.** `engine` depends on `parser`, `render`,
   `network`, `common`; `parser` must not depend on `render`, `network`, or
   `engine`. `common` is the leaf crate everything may depend on.
3. **Errors:** use `common::AppError` / `common::AppResult<T>` (thiserror-based)
   in library code; `engine` may use `anyhow::Result` at the binary boundary.
4. **Viewport is currently hardcoded** to 800×600 in
   `engine::run_engine_with_html_css`. Layout/viewport work should replace that
   constant with the real window size rather than adding a second one.
5. **`--url` path is incomplete:** `engine/src/lib.rs` has an empty
   `if let Some(url) = cli.url { }` branch. Filling it in should reuse
   `engine::net` and `network`, and should route through
   `Stylesheet::document_stylesheet` vs `Stylesheet::parse` deliberately — the
   code currently ignores the parsed CLI `css` in favour of the document
   stylesheet.
6. **Rendering is event-driven:** display commands are sent over a channel
   obtained from `RenderLoop::split()`; never call into wgpu from the parsing or
   layout stages.

## Dependencies

All versions are declared once in `[workspace.dependencies]` and inherited via
`.workspace = true`. Crate manifests inherit package metadata the same way.
**Add new third-party dependencies to the workspace table, never to a member
`Cargo.toml` directly.** Notable deps: `wgpu`, `winit` (rendering/windowing),
`tokio` (async runtime), `clap` (CLI), `url`, `tracing`, `criterion` (benches).

## Working conventions

- Keep diffs minimal and scoped to one stage of the pipeline; cross-stage
  changes usually mean an interface change that should be discussed first.
- `parser` is deliberately dependency-free; if a change seems to need a crate
  there, reconsider the design before adding it.
- Prefer `tracing` macros over `println!`/`dbg!` for new diagnostics.
- Sample pages in `example/` are the manual smoke test: verify a change with
  `cargo run -p engine -- --html example/index.html --css example/style.css`
  before declaring it done.
- Do not commit `target/`, `.DS_Store`, or `.idea/` artifacts; they appear in
  the tree but are build/IDE output.
```
