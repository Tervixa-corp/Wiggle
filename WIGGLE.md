# Wiggle project guidance

Keep the workbench flat and monochrome. Never add gradients or decorative glow.

The desktop workbench is a Rust + Slint app in `crates/wiggle-ui`; it never opens a local HTTP listener
and drives the OpenCode engine over `stdio` ACP. Do not hand filesystem or shell access to the UI or the
engine without the workspace path jail, and do not open external targets that are not `http(s)` URLs or
existing local `.html` files. Be explicit in the UI and documentation about functionality that is not
implemented.

For changes in `crates/wiggle-ui` run `cargo test` and `cargo clippy --all-targets` (plus
`cargo check` while iterating). For changes in the root workspace run `cargo test --workspace`.
