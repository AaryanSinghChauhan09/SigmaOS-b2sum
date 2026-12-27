# STATUS — SigmaOS-b2sum

## State

**Beta** — verified coreutils-compatible BLAKE2b checksum tool.

## Implemented

- `Blake2b512` streaming hasher: param-block init, 12-round compress,
  128-bit byte counter, `~v[14]` final-block flag
- `hex_digest`/`to_hex`/`hash_file`/`hash_stdin`/`hash_reader`
- `check_lines` manifest verifier (`<128hex>  <name>` and ` *` forms)
- CLI: files/stdin hashing, `-c/--check`, `-b`, `-h`; coreutils exit
  codes; `--tag` explicitly rejected

## Verification

- `cargo test`: 9 tests green — official empty/"abc" vectors,
  streaming-vs-oneshot, block-boundary sizes, CLI roundtrip+check,
  tamper detection, exit codes
- **GNU parity**: identical output on 100 KiB random file; GNU
  `b2sum --check` validates our manifest and our `--check` validates
  GNU's
- `cargo clippy --all-targets --all-features -- -D warnings`: clean
- `cargo fmt --check`: clean

## Bugs caught during development

- `v[14]` final flag: spec requires `~v[14]` (NOT of IV word), not
  set-to-all-ones — fixed, vectors then passed
- Counter ordering: `t` must include the current block's bytes —
  increment before compress, not after (multi-block inputs were wrong
  while single-block passed)

## Known limitations

- Unkeyed BLAKE2b-512 only; no length variants, no `--tag`
- Minimal check-mode flags

## Next milestones

- `-l/--length` digest truncation, `--key`/`--salt`/`--person`
- `--ignore-missing`, `--quiet`, `--status`, `--strict`
- sha1sum/sha256sum sibling components sharing this CLI shape
