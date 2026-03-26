# Rustle

Rustle is a Dioxus web app that helps solve Wordle-style puzzles.
It filters a dictionary down to valid candidates, ranks next guesses by entropy, and keeps the current puzzle state in a single-page interface.

The current UI lets you:

- set the target word length from 3 to 12 letters
- optionally restrict the search to words starting with a specific letter
- record each guess and its feedback
- review attempt history and remove individual guesses
- compare entropy-ranked recommendations with likely remaining answers

The solver uses frequency-weighted entries from `src/Lexique381.csv` and normalizes accented characters with `deunicode` before evaluating candidates.

# Stack

- Rust 2021
- Dioxus `0.7.3` with the web renderer
- Rayon for parallel recommendation generation where threads are available
- `wasm-bindgen-rayon` for browser-side threading in the wasm build

# Running Locally

Rustle is configured as a web app in `Dioxus.toml`, so the main local workflow is through `dx`.

Start the dev server from the repository root:

```bash
dx serve --hot-reload true
```

Then open `http://localhost:8080`.

The repo includes a dev container configured for Dioxus 0.7 on Debian trixie. If you use it, verify the setup with:

```bash
dx --version
dx doctor
```

# Development Notes

These notes stay in the README because they came from actual development failures in this repo, not generic setup advice.

## Dev Container

The project includes a dev container for Rust + Dioxus 0.7.
It uses `mcr.microsoft.com/devcontainers/rust:trixie` instead of older Debian bases such as `bullseye` or `bookworm`.

That choice is intentional: recent prebuilt `dioxus-cli` binaries can require newer `glibc` versions than older images provide.
Using `trixie` avoids runtime failures such as missing `GLIBC_2.38` or `GLIBC_2.39`.

The container installs the Linux dependencies Dioxus expects during setup:

- `libwebkit2gtk-4.1-dev`
- `libxdo-dev`
- `libssl-dev`
- `libayatana-appindicator3-dev`
- `librsvg2-dev`
- `lld`
- `pkg-config`

The post-create flow also:

- installs a stable toolchain for CLI work
- installs the pinned nightly wasm toolchain from `rust-toolchain.toml`
- adds `rustfmt` and `clippy` to the stable toolchain
- adds the `wasm32-unknown-unknown` target
- tries `cargo-binstall` first for `dioxus-cli`
- falls back to `cargo install --locked` if the prebuilt `dx` binary is incompatible with the container runtime

After changing the dev container, rebuild it in VS Code before running the project again.

## CLI And Launch Notes

In this repo's installed CLI, `dx serve` expects an explicit boolean value for hot reload.
Use:

```bash
dx serve --hot-reload true
```

Do not assume the valueless `--hot-reload` form will work.

# Verification

The following commands are currently valid in this repository:

```bash
cargo check
cargo test
```

At the time of this update, `cargo test` passes with 30 passing tests.

# Project Layout

- `src/main.rs`: application entry point
- `src/app.rs`: Dioxus UI, form handling, async recommendation refresh, and presentation
- `src/WordleSolver.rs`: dictionary parsing, rule evaluation, entropy calculation, and candidate generation
- `src/WordleSolver/tests.rs`: solver and rule tests
- `src/Lexique381.csv`: word list and frequency source
- `public/app.css`: application styling
- `.cargo/config.toml`: native and wasm rustflags, including wasm thread support flags
- `rust-toolchain.toml`: pinned nightly toolchain for the wasm build

# How Recommendations Work

For each recorded guess, Rustle converts the feedback pattern into constraint rules and applies them to the dictionary.
Remaining valid words become the candidate set.

The results view then shows two ranked lists:

- `Best next guesses`: sorted by entropy, favoring guesses that reveal the most information
- `Likely answers`: sorted by frequency, showing words that still satisfy every rule

# WebAssembly Threads

The wasm build uses `wasm-bindgen-rayon` so Rayon can run in the browser when threading is available.
That setup depends on:

- the pinned nightly toolchain in `rust-toolchain.toml`
- wasm-specific flags in `.cargo/config.toml`
- cross-origin isolation headers so `SharedArrayBuffer` is available

The wasm-specific flags are not optional here. `.cargo/config.toml` currently enables atomics, shared memory, and `build-std` for the web target.

Your app origin must send these headers for browser-side threads to initialize:

```text
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

When those headers are missing, Rustle falls back to sequential recommendation generation and shows a notice in the UI instead of failing.

In the VS Code preview or webview, those headers are typically unavailable, so sequential fallback is expected there.

# Troubleshooting

If `dx serve --hot-reload true` fails with a `wasm-bindgen` error such as:

```text
error: failed to find the `__wbindgen_externref_table_dealloc` function
```

check `.cargo/config.toml`.
Using `-Ctarget-cpu=native` under a global `[build]` section also affects `wasm32-unknown-unknown` and can break web builds.
In this repo, that flag is scoped to the native host target instead:

```toml
[target.x86_64-unknown-linux-gnu]
rustflags = ["-Ctarget-cpu=native"]
```

The wasm target settings that make the threaded web build work live in `.cargo/config.toml` under `[target.wasm32-unknown-unknown]` and `[unstable]`.

If you need formatting support in the pinned nightly toolchain, make sure the `rustfmt` component is installed for that toolchain.

