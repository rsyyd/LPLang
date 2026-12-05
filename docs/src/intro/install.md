# Installation

No release binaries are published yet. Run LPLang from a checkout with Python
3.11 or newer:

```bash
git clone https://github.com/rsyyd/LPLang.git
cd LPLang
python3 tools/lp version
```

The native backend also needs gcc or clang on `PATH`.

Building the Rust workspace requires a nightly toolchain:

```bash
cargo build --release
./target/release/lp --version
```

That binary is a scaffold and cannot run programs. See [Status](status.md).
