# Native Windows (experimental)

This branch targets a native Windows MSVC build of the interactive coding agent,
headless mode and HTTP server. It does not port the Unix PTY/shell-hook integration.

## Prerequisites

- Rust stable with the `x86_64-pc-windows-msvc` target.
- Visual Studio Build Tools with the Desktop development with C++ workload
  and a Windows SDK.
- Git for Windows, including Git Bash, for the existing `bash` agent tool.

The shared core dependencies are available to all targets. Vendored OpenSSL
dependencies remain enabled on non-Windows targets; the intended Windows TLS
backend is the existing native-tls/Schannel stack. Check the actual dependency
graph during validation.

## Build and launch from PowerShell

From the repository root:

```powershell
cargo check --workspace --locked
cargo build --release -p shai --locked
.\target\release\shai.exe --help
```

Set the path to the Bash executable for your Git for Windows installation.
Do not use the WSL launcher or silently replace Bash with PowerShell: their
filesystem and command semantics differ.

```powershell
$env:SHAI_BASH_PATH = 'C:\Program Files\Git\bin\bash.exe'
Test-Path -LiteralPath $env:SHAI_BASH_PATH
& $env:SHAI_BASH_PATH --version
.\target\release\shai.exe auth
.\target\release\shai.exe
```

The environment variable applies to the current process and its descendants.
If Git for Windows is installed elsewhere, substitute its actual absolute
path. An unset or relative path produces a tool error on Windows rather than
invoking a potentially unrelated `bash.exe` from PATH. On non-Windows targets
the previous Bash lookup is unchanged.

## Local model smoke test (optional)

Start an OpenAI-compatible server (for example LM Studio) on loopback,
verify its model catalog, and select OpenAI Compatible API in `shai auth`.

```powershell
(Invoke-RestMethod http://127.0.0.1:1234/v1/models).data
```

Use `http://127.0.0.1:1234/v1` as the base URL, the server's actual model ID,
and the server's configured API key (or a non-secret placeholder if it does
not require authentication). Do not use a cloud provider for a local-only
smoke test. The model/server must separately support the selected tool call
format. Initial configuration bootstrap may still contact upstream.

## Validation checklist

These are proposed checks, not completed Windows validation results.

```powershell
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo test --workspace --no-run --locked
cargo test -p shai-core windows_bash_tests --locked
cargo tree -p shai --target x86_64-pc-windows-msvc -i openssl-sys --locked
```

If the last command reports no matching package, inspect the target graph
to confirm OpenSSL is absent. Do not regenerate Cargo.lock without first
investigating any locked-build failure.

After a successful build, test --help, auth, the TUI and headless mode against
a deliberately configured local model or mock. In a disposable directory,
test read/write/edit, Git Bash commands, paths containing spaces and Unicode,
nonzero exit codes, timeouts and cancellation. Repeat the workspace checks
and focused tests under Linux to detect regressions.

Avoid unfiltered workspace test execution: upstream contains tests that can
contact configured LLM providers.

## Known limitations

- No native Windows PTY, `shai on/off/status`, or shell hooks. These are
  already gated to Unix.
- Git Bash remains a prerequisite for shell commands. PowerShell is not
  transparently substituted.
- Windows command cancellation currently kills only the direct process; it
  does not guarantee termination of descendants. Do not use this as a
  sandbox or a guarantee of process-tree cleanup.
- Some existing benchmarks and test fixtures use Unix commands such as
  `sh` or `python3`; their native Windows compatibility is not established.
- Windows compilation, runtime behavior and the TLS dependency graph have not
  yet been validated on a real Windows host for this branch.
