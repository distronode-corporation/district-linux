# Review instructions

Failure in district-linux means a token is written outside the secret service or reaches a log, or another person's data (a transcript, a phone number, a contact) is shown to the wrong account. That's always Important.

- A claim about behavior needs a file and a line as evidence.
- If a bug is part of a pattern, say so, so every case gets fixed.
- When sign-in (OAuth with PKCE in the system browser) changes, check the `districtai://auth` callback (`crates/district-app/src/app.rs`) and that the state is checked.
- Read SECURITY.md before judging anything security-shaped; it states what this repo protects.
- Skip lockfiles, generated code (`crates/district-app/src/l10n/text.rs`, `packaging/flatpak/cargo-sources.json`), and anything CI already checks.
- Style and naming are a Nit. Report five of those at most.
