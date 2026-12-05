# Quickstart

The working interpreter is written in Python and needs Python 3.11 or newer.

```bash
git clone https://github.com/rsyyd/LPLang.git
cd LPLang

python3 tools/lp run examples/hello.lp
python3 tools/lp check examples/01_basics.lp
```

To run the test suite:

```bash
python3 -m unittest discover -s tests
```

The native backend emits C and needs gcc or clang:

```bash
python3 tools/lp build examples/07_native.lp
./07_native
```

The Rust workspace builds a binary named `lp`, but that binary only lexes
files right now. See [Status](status.md) for the current feature set.
