# Native Windows (experimental)

This branch supports a native `x86_64-pc-windows-msvc` build of the CLI, TUI,
headless agent, and HTTP server. It does not port the Unix PTY or shell-hook
integration.

## Prerequisites

- Stable Rust with the `x86_64-pc-windows-msvc` target.
- Visual Studio Build Tools with the Desktop development with C++ workload and
  a Windows SDK.
- Git for Windows, including Git Bash, for the `bash` agent tool.

Set `SHAI_BASH_PATH` to the absolute path of Git for Windows `bash.exe`. Do not
rely on `bash.exe` from `PATH`: on Windows it can be the WSL launcher. The Bash
tool keeps its Bash command semantics and uses native Windows working
directories.

```powershell
$env:SHAI_BASH_PATH = 'C:\Program Files\Git\bin\bash.exe'
Test-Path -LiteralPath $env:SHAI_BASH_PATH
& $env:SHAI_BASH_PATH --version
cargo build --release --locked
.\target\release\shai.exe --help
```

If Git for Windows is installed elsewhere, use its actual absolute path.
Unset, empty, and relative paths are rejected. On non-Windows targets the
existing `bash` lookup is unchanged.

## TLS dependency selection

Vendored OpenSSL and vendored `native-tls` are enabled only for non-Windows
targets. Windows uses the existing `native-tls` Schannel backend. The Windows
target dependency graph was checked with:

```powershell
cargo tree -p shai --target x86_64-pc-windows-msvc -i openssl-sys --locked
cargo tree -p shai --target x86_64-pc-windows-msvc -i native-tls --locked
```

The first command reports `warning: nothing to print` (no `openssl-sys` in the
Windows graph); the second shows `native-tls` through `schannel`. The Linux
target graph still includes `openssl-sys`, vendored `openssl`, and
`native-tls`, preserving its prior selection.

## Validation record (2026-12-10)

The branch was built and exercised on the native Windows MSVC host. These
checks were run from the repository root; `SHAI_BASH_PATH` pointed to
`C:\Program Files\Git\bin\bash.exe` for Bash tests.

Host identification reported OS version `10.0.26300.10075`, processor
architecture `AMD64`, and Rust host `x86_64-pc-windows-msvc` (Rust 1.100.0).
Build 26300 is Windows 11 version 26H2 ([Microsoft release
information](https://learn.microsoft.com/en-us/windows/release-health/windows11-release-information));
the registry `ProductName` string on this host still reported “Windows 10 Pro.”

| Check | Command or exercise | Result |
| --- | --- | --- |
| Formatting | `cargo fmt --all -- --check` | Passed |
| Native compile | `cargo check --workspace --locked` | Passed |
| Clippy | `cargo clippy --workspace --all-targets --locked` | Passed with existing warnings listed below |
| Release executable | `cargo build --release --locked` | Passed; produced `target\release\shai.exe` |
| Bash path and Job Object startup | `cargo test -p shai-core windows_bash_tests --locked` | 4 passed: explicit absolute path, suspended-start barrier, timeout descendant cleanup, cancellation descendant cleanup |
| Native path and filesystem | `cargo test -p shai-core test_windows_paths_with_drive_space_and_unicode --locked` | Passed using a drive-rooted temp path with spaces and Unicode in both directory and filename; wrote and read content |
| Filesystem workflow | `cargo test -p shai-core test_basic_file_operations_workflow --locked` | Passed |
| Git Bash execution | `cargo test -p shai-core test_bash_tool_execution --locked` | Passed with Git Bash |
| Git Bash timeout | `cargo test -p shai-core test_timeout_keeps_partial_stdout --locked` | Passed; timeout returned promptly and preserved partial output |
| TUI | `& .\target\release\shai.exe --default-shai-config-url=invalid` in an interactive terminal | TUI rendered on the native console; exited cleanly on Ctrl+C |
| Headless | `shai.exe --default-shai-config-url=invalid --prompt=hello` | Completed against a loopback-only OpenAI-compatible mock; model list and completion stayed on `127.0.0.1`; returned the mock response |
| HTTP server | `shai.exe --default-shai-config-url invalid serve --host 127.0.0.1 --port 43891`, then `GET http://127.0.0.1:43891/v1/chat/completions` | Listener responded with HTTP 405 for GET on the POST route; server process was stopped cleanly |

`cargo clippy` returned success. It reported existing warnings for a needless
borrow in `shai-core/src/runners/coder/env.rs`, deprecated `Buffer::get` in
`shai-cli/src/tui/auth/config_list.rs`, and unused dependencies in the workspace
manifests. These were outside the Windows blockers and were left unchanged.

The headless and TUI smoke tests used a temporary OpenAI-compatible mock bound
to loopback and a temporary configuration directory. No test contacted an
external LLM provider. The optional LM Studio endpoint at
`http://127.0.0.1:1234/v1` did not answer on this host, so a live LM Studio model
integration run was unavailable.

## Linux cross-check in WSL2

On 2026-12-10, the same worktree was checked from WSL2 Ubuntu 26.04, using
`CARGO_TARGET_DIR=/home/cybou/.cache/shai-target`:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked
cargo test -p shai-core test_basic_file_operations_workflow --locked
cargo tree -p shai --target x86_64-unknown-linux-gnu -i openssl-sys --locked
```

All commands passed. The focused filesystem test passed, and the Linux graph
contains `openssl-sys v0.9.109` through vendored OpenSSL and `native-tls`. The
workspace tests were not run unfiltered. No macOS host was available for a
native macOS build; the manifest retains the prior non-Windows dependency
selection.

## Process cancellation and Job Object startup

On Unix, the Bash tool continues to use process groups. On Windows, the Bash
process is created with `CREATE_SUSPENDED`; its Job Object is configured with
`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` and assigned before the primary thread is
resumed. The primary thread is found from a Tool Help thread snapshot; startup
fails closed unless exactly one process thread is found and enumeration ends
normally. A native regression launches `cmd.exe` with a marker-file command and
confirms the marker is absent before assignment and present after resuming.
This closes the earlier `spawn()` to assignment window: the primary thread
cannot run Bash code or create descendants before Job membership is in place.

Dropping the Job handle after completion, timeout, or cancellation terminates
remaining descendants. Native tests confirmed that a background Git Bash
`sleep` process is no longer alive after both timeout and cancellation.

If Windows denies Job Object configuration or assignment (for example, due to
host job restrictions), or suspended-thread lookup/resume fails, the tool
terminates the suspended process and returns an error instead of continuing
without the process-tree cleanup guarantee. Job Objects are process lifecycle
management, not a security sandbox.

## Current limitations

- Native Windows PTY shell integration is not implemented. `shai on`, `shai
  off`, `shai status`, and shell hooks remain Unix-only; ConPTY is not included.
- Git for Windows Bash must be installed and selected with `SHAI_BASH_PATH` for
  Bash tool calls. PowerShell is not substituted.
- The live LM Studio integration was not available during this validation; the
  headless completion path was exercised with a loopback mock instead.
- Some existing tests and fixtures invoke Unix commands such as `sh` or
  `python3`; their native Windows compatibility is not established. Only
  focused tests were run to avoid provider-contacting tests.
