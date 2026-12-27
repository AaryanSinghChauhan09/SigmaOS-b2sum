# SigmaOS-b2sum

BLAKE2b-512 checksum tool for SigmaOS — a zero-dependency,
pure-Rust `b2sum(1)` (GNU coreutils) compatible implementation.

## Features

- **Hand-rolled BLAKE2b-512**: unkeyed, 64-byte digest, 12-round
  permutation — no external crypto deps, `#![forbid(unsafe_code)]`
- Streaming hasher (`update`/`finalize`) + one-shot `hash()`
- `hash  filename` output identical to GNU `b2sum` (verified
  byte-for-byte on multi-block inputs)
- `--check` verifies checksum manifests — **interoperates both
  directions** with GNU `b2sum --check`
- stdin support (`-` or no args), multi-file hashing, exit codes
  matching coreutils (0 ok / 1 hash-or-check failure / 2 usage error)

## Usage

```sh
sigmaos-b2sum file1 file2        # "<128-hex>  <name>" per file
echo -n abc | sigmaos-b2sum      # stdin → "hash  -"
sigmaos-b2sum --check sums.txt   # verify manifest
b2sum --check <(sigmaos-b2sum f) # GNU verifies our manifest too
```

## Development

```sh
cargo build && cargo test          # 9 tests incl. official vectors
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
```

## Verification highlights

- Official BLAKE2b-512 test vectors (empty, "abc") pass
- **Differential parity**: `diff <(b2sum f) <(sigmaos-b2sum f)` clean
  on 100 KiB random data; GNU `--check` accepts our manifests and
  vice versa
- Streaming == one-shot across chunk boundaries (127/128/129/255/256/
  1024-byte edge cases tested)

## Known limitations

- BLAKE2b-512 unkeyed only — no `--key`, no `-l` length variants,
  no `--tag` BSD format
- No `--ignore-missing`/`--quiet`/`--status` check flags
- Single algorithm (no sha*sum family — those are separate components)

## See Above

- GNU coreutils `b2sum(1)` semantics; BLAKE2 spec (RFC 7693).
