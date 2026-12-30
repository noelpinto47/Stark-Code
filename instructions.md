# Building and Running Stark Code

## Prerequisites

- Rust and Cargo with support for the Rust 2024 edition
- A native desktop build toolchain for your operating system

On macOS, install the Xcode Command Line Tools if they are not already available:

```sh
xcode-select --install
```

## Run in development

From the repository root:

```sh
cargo run
```

Cargo downloads the dependencies, builds the `stark-code` binary, and starts the desktop application.

## Run with automatic rebuilds

Install `cargo-watch` once:

```sh
cargo install cargo-watch
```

Then run the application and rebuild/restart it whenever source files change:

```sh
cargo watch -x run
```

## Build

Create a debug build:

```sh
cargo build
```

Create an optimized release build:

```sh
cargo build --release
```

The binaries are written to `target/debug/stark-code` or `target/release/stark-code` on macOS.

To build and run the release binary directly:

```sh
cargo run --release
```

Remove generated build artifacts:

```sh
cargo clean
```

## Development checks

Format the Rust sources:

```sh
cargo fmt
```

Check types and compilation without producing a full build:

```sh
cargo check
```

Run the test suite:

```sh
cargo test
```

Run Clippy if it is installed:

```sh
cargo clippy --all-targets --all-features
```
