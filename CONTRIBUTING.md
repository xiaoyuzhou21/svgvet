# Contributing to svgvet

Thanks for helping make AI-generated SVG safer to accept.

## Ground rules

- **Report-only.** svgvet must never modify, clean or rewrite the files it
  checks. Cleaning belongs to sanitizers (DOMPurify, svg-hush); svgvet is
  the second opinion, not the treatment.
- **Honest claims.** Never describe a clean report as "safe". New checks
  should state their roughness in the finding message when they are rough.
- **Zero dependencies.** The crate builds with no external crates; keep it
  that way unless there is an overwhelming reason, discussed first.
- **Stable codes.** `SEC…`/`QUA…` codes are an API for agents and CI.
  Never renumber an existing code; add new codes at the end of each axis.

## Adding a check

1. Add the check in `src/lib.rs` with the next free code on its axis and a
   severity (`critical` = executes/loads on open, `high` = likely harmful
   or broken, `warn` = confirm intent).
2. Add a test in `tests/checks.rs`: one SVG that must fire, and if the
   check can false-positive, one that must not.
3. Document the code in both `README.md` and `README.zh-CN.md`.
4. Note it in `CHANGELOG.md` under Unreleased.

Payload samples for security checks must be inert in this repo: use
`evil.example` hosts and `alert(1)`-style markers, never real exfiltration
endpoints.

## Before submitting

```console
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
./target/debug/svgvet check examples/good.svg   # exits 0
./target/debug/svgvet check examples/evil.svg   # exits 1
```

## License

Contributions are accepted under the MIT license (see `LICENSE`).
