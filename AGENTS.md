# Agent Guidelines for codecrafters-redis

When you need to search docs, use `context7` tools.

## Build/Test Commands

- Build: `cargo build`
- Run: `./your_program.sh` or `cargo run`
- Test all: `cargo test`
- Test single: `cargo test <test_name>`
- Check: `cargo check`
- Format: `cargo fmt`
- Lint: `cargo clippy`

## Code Style

- **Imports**: Group std/external/internal, alphabetize within groups. Use `#![allow(unused_imports)]` at crate root if needed
- **Formatting**: Use `cargo fmt` - standard Rust formatting (4 spaces, no tabs)
- **Types**: Explicit types in function signatures, use type inference in function bodies
- **Naming**: snake_case for functions/variables, PascalCase for types/enums, UPPER_SNAKE for constants
- **Error handling**: Use `anyhow::Result` for application errors, `thiserror` for custom error types (see `error.rs`)
- **Async**: Project uses `tokio` with `#[tokio::main]` and async/await patterns
- **Pattern matching**: Prefer exhaustive matches, use `_` sparingly
- **Modules**: Re-export public items through `mod.rs` or parent module
- **Comments**: Minimal inline comments, focus on "why" not "what"
- **Dependencies**: Already uses: tokio (async), anyhow/thiserror (errors), bytes (buffers)
