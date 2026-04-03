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
- Rayon for parallel recommendation generation in native builds
- Sequential recommendation generation in the wasm build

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

- installs Rust `1.94.0` and sets it as the default toolchain
- adds `rustfmt` and `clippy` to that toolchain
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
cargo check --target wasm32-unknown-unknown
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
- `.cargo/config.toml`: native-only rustflags for the Linux host build
- `rust-toolchain.toml`: pinned Rust `1.94.0` toolchain and wasm target

# How Recommendations Work

For each recorded guess, Rustle converts the feedback pattern into constraint rules and applies them to the dictionary.
Remaining valid words become the candidate set.

The results view then shows two ranked lists:

- `Best next guesses`: sorted by entropy, favoring guesses that reveal the most information
- `Likely answers`: sorted by frequency, showing words that still satisfy every rule

# WebAssembly Build

Rustle's browser build now runs recommendation generation sequentially.
It no longer depends on `wasm-bindgen-rayon`, `SharedArrayBuffer`, cross-origin isolation headers, or nightly-only `build-std` support.

Native builds still use Rayon for parallel recommendation generation.

# Troubleshooting

If `dx serve --hot-reload true` fails with a wasm build error, check `.cargo/config.toml`.
Using `-Ctarget-cpu=native` under a global `[build]` section also affects `wasm32-unknown-unknown` and can break web builds.
In this repo, that flag is scoped to the native host target instead:

```toml
[target.x86_64-unknown-linux-gnu]
rustflags = ["-Ctarget-cpu=native"]
```

If the wasm target is missing on your local toolchain, install it with:

```bash
rustup target add wasm32-unknown-unknown --toolchain 1.94.0
```

