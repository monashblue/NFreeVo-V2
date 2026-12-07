# NFreeVo M0 Audit Status

Status: COMPLETE (based on maintainer-run verification reported on 2026-12-07)
Baseline: `DESIGN.md` v1.0 and NFreeVo NRD v1.1
Scope: Initial repository stabilization, coding-store validation, UI smoke/E2E checks, and legacy project opening workflow.

## Verified repository structure

- Workspace crates: `nfreevo-core` and `nfreevo-store`.
- Desktop shell and IPC: `app/src-tauri`.
- Frontend: `app/ui` (HTML, CSS, JavaScript).
- UI automation: `app/tests/ui_test.py`.
- Store integration tests: `crates/nfreevo-store/tests`.
- SQLite migrations: `001_init.sql` and `002_cases.sql`.

## Findings and changes

1. `add_coding` now propagates database lookup errors instead of masking them with `unwrap_or(false)` and validates referenced records.
2. `uncode` validates document/code existence and the requested `[start, end)` range against document length before changing coding records.
3. Added regression coverage for missing documents, missing codes, and out-of-range `uncode` requests; invalid requests must not create coding records.
4. Preserved the baseline design and NRD references under `docs/` for implementation continuity.

## Verification results

The following results were reported by the maintainer from the Windows development environment on 2026-12-07:

| Check | Result | Evidence / scope |
|---|---|---|
| `cargo test --workspace` | PASS | 105 tests passed, 0 failed. |
| `cargo test -p nfreevo-store --test coding -- --nocapture` | PASS | 9 tests passed, 0 failed. |
| `python app/tests/ui_test.py` | PASS (reported) | Maintainer reported no errors. |
| `cargo tauri dev` | PASS (reported) | Application launched successfully. |
| SAGITA project read-only integrity check | PASS | SQLite integrity `ok`; schema v2; no foreign-key violations; coding and annotation ranges within document bounds; text-length and SHA-256 checks consistent. |
| SAGITA application workflow | PASS (reported) | Maintainer confirmed opening a copy, inspecting documents and coding, saving, closing, and reopening. |

The Rust workspace test output included two non-fatal warnings about unused `workspace.package` fields (`version` and `edition`). These did not fail the tests and should be cleaned up separately if workspace inheritance is not required.

## Known limitations / follow-up

- The UI test result and manual SAGITA workflow are maintainer-reported; they were not independently rerun in this packaging environment.
- The Python v0.9.0 legacy application/database source was not included in the source archive. The SAGITA file was validated and opened through the current application, but full migration compatibility across every legacy project variant is not proven.
- A manual backup-and-restore drill against a disposable project copy was not separately confirmed in the conversation. Existing backup safeguards were inspected, including `VACUUM INTO` backup before the cases migration.
- M0 completion does not imply all future product features are implemented; it closes the scoped stabilization and verification work above.

## Milestone decision

M0 is **complete** for the tested scope. Continue future development as a new milestone, carrying forward the known limitations above. Do not treat unverified legacy variants or manual restore scenarios as passed.
