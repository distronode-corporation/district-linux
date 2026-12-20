# Review instructions

Failure in district-linux means a token is written outside the secret store or reaches a log, or another person's data (a transcript, a phone number, a contact) is shown to the wrong account. That's always Important. These are examples, not the whole list.

- A claim about behavior needs a file and a line as evidence.
- If a bug is part of a pattern, say so, so every case gets fixed.
- When sign-in (OAuth with PKCE in the system browser) changes, check the `districtai://auth` callback (`crates/district-app/src/app.rs`) and that the state is checked.
- Read SECURITY.md and SECURITY-MODEL.md before judging anything security-shaped; they state what this repo protects.
- Skip lockfiles (but flag a new package, a changed source or integrity, or an install script in one), generated code (`crates/district-app/src/l10n/text.rs`, `packaging/flatpak/cargo-sources.json`), and findings that only repeat what a CI check already reports.
- Style and naming are a Nit. Report five of those at most.
