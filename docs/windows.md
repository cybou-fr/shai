<!--
Copyright (c) 2026 Stanislav Saveliev
SPDX-License-Identifier: Apache-2.0
-->

# Native Windows (experimental)

The CLI, TUI, headless agent and HTTP server support native Windows x64 (MSVC).
The Unix PTY and shell hooks remain Unix-only.

## Build and run

Requirements: stable Rust (`x86_64-pc-windows-msvc`), Visual Studio C++ Build
Tools with a Windows SDK, and Git for Windows for Bash tool calls.

From PowerShell:

```powershell
$env:SHAI_BASH_PATH = 'C:\Program Files\Git\bin\bash.exe'
cargo build --release --locked
.\target\release\shai.exe --help
.\target\release\shai.exe auth
.\target\release\shai.exe
```

Set `SHAI_BASH_PATH` to the actual absolute path of Git Bash. The Windows
`bash.exe` on PATH may be a WSL launcher. PowerShell is not substituted for
Bash.

## Platform differences

Windows uses Schannel through `native-tls`; vendored OpenSSL remains enabled
on non-Windows targets.

Bash starts suspended, is assigned to a Job Object configured with
`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, and resumes only after assignment.
Startup failures terminate the child rather than run without the Job Object.
Closing the Job handle terminates remaining member processes. Job Objects are
not a security sandbox.

## Validation

Tested on Windows 11 x64/MSVC and Ubuntu x64 under WSL2. Formatting,
workspace check and Clippy passed on both platforms (existing warnings
remain). The native release build, TUI, headless completion against a
loopback mock and HTTP listener were exercised.

Windows regression checks:

```powershell
cargo test -p shai-core windows_bash_tests --locked
cargo test -p shai-core test_windows_paths_with_drive_space_and_unicode --locked
cargo test -p shai-core test_basic_file_operations_workflow --locked
cargo test -p shai-core test_bash_tool_execution --locked
cargo test -p shai-core test_timeout_keeps_partial_stdout --locked
cargo tree -p shai --target x86_64-pc-windows-msvc -i openssl-sys --locked
```

All eight focused tests passed, including suspended startup, cancellation,
timeout, descendant cleanup and Unicode filesystem paths. OpenSSL was absent
from the Windows dependency graph. The Linux filesystem workflow test passed,
and its dependency graph retained vendored OpenSSL.

The cancellation test waits for a parseable descendant PID and checks the exact
`Command was cancelled by user` error. Suspended test children are terminated
and reaped if Job assignment or thread resume fails.

Full workspace test execution, live LM Studio integration and native macOS
builds were not performed. No external LLM provider was contacted during
these checks. Windows ConPTY, shell hooks and Unix-specific test fixtures
are outside this port's scope.
