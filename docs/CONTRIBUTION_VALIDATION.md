# SHAI contribution branch validation

Final upstream-preparation check: 2026-12-10. Baseline `main`: `ba31c76b072fd41d6eb519d8a2b73395c197f25b`. The five follow-up commits below were based on the current remote branch tips and pushed by fast-forward. Existing history was not rewritten. All eleven final tips descend from the baseline and have DCO sign-offs.

## Final branch tips

| Branch | Final remote SHA |
|---|---|
| `fix/pty-cstring` | `6acb52b0918fba412f0f1551f6c1fe36c1c013e9` |
| `fix/pty-fd-lifecycle` | `bb97233cce25e1b26ec342a5d10e82c562a09179` |
| `fix/empty-llm-choices` | `13490ed8cd04b10e5a92911d9794b0abb4768fec` |
| `fix/session-registry-lock` | `26e1e253c98ce6691e39e2575a724cf1dd963ea2` |
| `fix/anthropic-retry` | `71d5e049866286cb11621b91438c93c7b58d5baf` |
| `fix/unicode-completion` | `eb3c8e59071ca321d75657fae7c2c057f418e3ad` |
| `fix/auth-backtab` | `8d1fc70bc3c72d40342ac434ca828b43b73d84cd` |
| `fix/verification-timeout` | `f215eeefe46e3bee716dfd949fe453aba82a889f` |
| `fix/benchmark-reporting` | `291e2c2c57deec97ee74fbf0a858e9054f551156` |
| `fix/benchmark-utf8` | `aa6b32684ad3b9da8925670f1475879f010069bf` |
| `fix/windows-native` | `2ddf687a879cc459c9cf364568c59f6a657752b0` |

## Follow-up validation

- **PTY CString:** `cargo fmt --all -- --check` and `cargo test -p shai shell::pty::tests --locked` passed on `fix/pty-cstring` (7 passed). The new test reads the real `ptsname` C string, copies it with `CStr::to_owned`, and compares source bytes, byte length plus the terminator, and the final NUL byte. It does not construct an invalid pointer or invoke undefined behavior.
- **PTY fd lifecycle:** The regression runs its descriptor reuse sequence in a child test process. On clean `main`, a temporary reproduction of the original close-then-`Drop` sequence observed `fcntl(F_GETFD) == -1` after `Drop`; the child failed at the expected validity assertion, and the parent reported the reproduction. No owned Rust resource was constructed from the stale descriptor. On `fix/pty-fd-lifecycle`, the focused PTY filter passed (7 passed); it checks descriptor validity before `Drop` and again before `UnixStream::from_raw_fd`.
- **Empty LLM choices:** `cargo test -p shai-llm completion_validation_tests --locked` passed (3 passed) on `fix/empty-llm-choices`, including a loopback mock through `ToolCallStructuredOutput::chat_with_tools_so`.
- **Anthropic retry:** On `fix/anthropic-retry`, `anthropic_retry_tests` passed (2: 401 causes 1 request; 503 causes 1 initial request plus 3 retries), `http_error_tests` passed (3), and `retry_logic` passed (7). Requests used only a local mock. The structured-output test is in the separate `fix/empty-llm-choices` branch.
- **Windows native:** On `fix/windows-native`, `cargo fmt --all -- --check`, `cargo test -p shai-core windows_bash_tests --locked` (4 passed), and `cargo clippy --workspace --all-targets --locked` passed. Cancellation waits for a parseable child PID and asserts `Command was cancelled by user`; timeout asserts its timeout error. Suspended test children are terminated and reaped on Job assignment or resume failure. `docs/windows.md` records this behavior.

The other six branches were not changed in this preparation; their refs remain at the previously validated tips above. No new dependency was added. No external LLM provider, CI workflow, or Pull Request was used. `main` was not modified.
