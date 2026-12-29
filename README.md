# kutils

Rust utilities shared by Kamino's Solana programs.

- [`pod-types`](./crates/pod-types/): `PodU128`, a `u128` stored as `[u8; 16]`, so zero-copy accounts have the same layout on SBF and on hosts. The type Kamino's programs store their `u128` account fields as.
- [`kmsg`](./crates/kmsg/): `kmsg!` and `kmsg_sized!`, program log lines formatted into a stack buffer instead of `msg!`'s heap `String`.
  - With the `fit-check` feature (tests only), `kmsg::assert_fits::<N>(format_args!(…))` checks that a log line fits an N-byte buffer.

## Usage

Add the crates as git dependencies, pinned to a release tag:

```toml
[dependencies]
pod-types = { git = "https://github.com/Kamino-Finance/kutils.git", tag = "pod-types-v0.3.0" }
kmsg = { git = "https://github.com/Kamino-Finance/kutils.git", tag = "kmsg-v0.2.1" }
```
