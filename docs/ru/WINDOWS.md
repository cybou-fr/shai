<!--
Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at https://www.apache.org/licenses/LICENSE-2.0
-->
# Windows: нативный порт и совместная валидация learn

[Оглавление](README.md) · [Английские инструкции Windows](../windows.md) · [Исторический аудит десяти исправлений](VALIDATION.md)

## Итог интеграционной проверки

Проверен `learn` после merge-коммита `4d2977bc9fc949d2e28b2be47b60f52c6d2cbba3`. Перед этой проверкой выполнен `git fetch origin --prune`; исходная ветка совпадала с `origin/learn`. Все десять contribution commit из `VALIDATION.md` и финальный Windows commit `2c64b50` являются предками интеграционного checkout. Отдельный Windows commit `2c64b50` сначала проверен и отправлен в `fix/windows-native`, затем интегрирован в `learn` коммитом `fac76d4208108b7b9994573694628d574357ae56`. Русскоязычные комментарии исходного кода сохранены; комментарий о гонке запуска обновлён согласно новой последовательности. `main` не изменялся, Pull Request не создавался.

После интеграции native Windows MSVC и WSL2 Linux проверки завершились успешно. На Windows собран и запущен `target\release\shai.exe`. HTTP проверка отправила настоящий `POST /v1/chat/completions` в SHAI и получила HTTP 200 с ответом loopback mock; она не ограничивалась проверкой маршрута через GET/405.

## Ветки и интеграционные commit

Проверка предков `git merge-base --is-ancestor <sha> HEAD` прошла для всех одиннадцати contribution refs:

| Contribution | Интегрированный commit |
|---|---|
| `fix/pty-cstring` | `36f417c81fd863a041a3968a6fb3ae510ac0fd78` |
| `fix/pty-fd-lifecycle` | `4467b9e311c6a042d45fe92584e48f9c5b88d0ff` |
| `fix/empty-llm-choices` | `502b2807802c2d514c6b0b46b61c6a9eeae8fb51` |
| `fix/session-registry-lock` | `b13e469616f4874dfc317c4a7073fdd0fc6ecacd` |
| `fix/anthropic-retry` | `7bf7dea471a2e48bf243f4d9257de8a438a2b23c` |
| `fix/unicode-completion` | `3b62df99e9876db40d2e1f7d065418abe12478f9` |
| `fix/auth-backtab` | `3dbb96f001153f547e5142f91cf44d86bbefbf71` |
| `fix/verification-timeout` | `fac78ae76936a76d378103973bf7a0a6a89eb413` |
| `fix/benchmark-reporting` | `a9e1d2db0f3198791399b983e35291704197cd61` |
| `fix/benchmark-utf8` | `17bdc28ce3a69c5cdaf39c20c5ddb12e08ded8cc` |
| `fix/windows-native` (race correction) | `2c64b50` |

Исторический список фиксирует десять contribution и их Linux regression. К этой интеграции добавлены новый Windows commit и новая проверка API/runtime; приведённые ниже результаты — отдельный запуск, а не перенесённый исторический отчёт.

## Среда

- Нативная Windows x86_64/MSVC: host Rust `1.100.0`, target `x86_64-pc-windows-msvc`, Visual Studio Build Tools и Windows SDK. ОС сообщила build `10.0.26300.10075` (Windows 11 26H2); устаревшее значение ProductName в реестре отображало Windows 10.
- Bash: Git for Windows `C:\Program Files\Git\bin\bash.exe`; для Cargo-проверок установлено `$env:SHAI_BASH_PATH` на этот абсолютный путь.
- Linux: WSL2 Ubuntu 26.04, Rust `1.96.0`, target `x86_64-unknown-linux-gnu`. Отдельный `CARGO_TARGET_DIR=/home/cybou/.cache/shai-target-learn-audit`; WSL2 использовал исходники checkout через `/mnt/c/Users/cybou/Desktop/shai`.
- Все Cargo команды ниже запускались с `--locked`, когда эта опция применима. Полный workspace `cargo test` не запускался. Никакие тесты не обращались к внешним LLM провайдерам.

## Проверки Windows MSVC

Команды выполнялись из корня checkout `learn`:

```powershell
$env:SHAI_BASH_PATH = 'C:\Program Files\Git\bin\bash.exe'
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --no-run --locked
cargo clippy --workspace --all-targets --locked
cargo test -p shai-core windows_bash_tests --locked
cargo test -p shai-core test_windows_paths_with_drive_space_and_unicode --locked
cargo test -p shai-core test_basic_file_operations_workflow --locked
cargo test -p shai-core test_bash_tool_execution --locked
cargo test -p shai-core test_timeout_keeps_partial_stdout --locked
cargo tree -p shai --target x86_64-pc-windows-msvc -i openssl-sys --locked
cargo tree -p shai --target x86_64-pc-windows-msvc -i schannel --locked
cargo build --release --locked
.\target\release\shai.exe --help
```

| Проверка | Результат |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace --locked` | PASS |
| `cargo test --workspace --no-run --locked` | PASS; собраны 5 тестовых executable, тесты не запускались |
| `cargo clippy --workspace --all-targets --locked` | PASS, с предупреждениями ниже |
| `windows_bash_tests` (serial) | 4 passed: абсолютный Git Bash path, suspended-start barrier, cleanup потомка при timeout, cleanup потомка при cancellation |
| `test_windows_paths_with_drive_space_and_unicode` | 1 passed; drive letter, пробелы и Unicode проверены в файловом пути и имени файла |
| `test_basic_file_operations_workflow` | 1 passed |
| `test_bash_tool_execution` | 1 passed с Git Bash |
| `test_timeout_keeps_partial_stdout` | 1 passed |
| Windows `openssl-sys` graph | Пустой: Cargo сообщил `warning: nothing to print` |
| Windows Schannel graph | `native-tls` использует `schannel`; vendored OpenSSL не компилируется для Windows target |
| `cargo build --release --locked` и `shai.exe --help` | PASS; release executable скомпилирован и запущен |

Первый запуск `windows_bash_tests` в ограниченной sandbox-среде дал 2 ошибки запуска Git Bash: MSYS2 завершался с `NtCreateDirectoryObject(...): 0xC0000022`, до проверки timeout/cancellation. Прямой запуск Git Bash имел ту же ошибку. Повтор точной команды из `docs/windows.md` с правами хоста (нужными для создания MSYS named object) прошёл все 4 теста при штатном параллельном запуске; serial retry также прошёл. С теми же правами прошёл и `test_bash_tool_execution`. Это ограничение изоляции тестовой среды, не замалчиваемый результат.

Clippy завершился с кодом 0. Существуют предупреждения `clippy::doc_lazy_continuation` в учебных русскоязычных rustdoc-комментариях, deprecated `ratatui::Buffer::get`, `needless_borrows_for_generic_args` и Cargo unused-dependency warnings. Учебные комментарии и не относящиеся к Windows manifest зависимости не менялись ради удаления этих предупреждений.

## Нативный runtime Windows

Все сетевые тесты использовали только loopback `127.0.0.1`. Временная конфигурация XDG и OpenAI-compatible mock удалены после тестирования.

| Путь | Испытание и фактический результат |
|---|---|
| TUI | `shai.exe --default-shai-config-url=invalid` запущен в интерактивной native console; экран TUI и статус `local-mock on openai_compatible` отрисовались, `Ctrl+C` завершил программу чисто |
| Headless | `shai.exe --default-shai-config-url=invalid --agent=local-mock --prompt=hello from native headless`; код выхода 0, вывод содержит `Windows native mock completion` |
| HTTP server | Native release server запущен на `127.0.0.1:43991`; отправлен `POST /v1/chat/completions` с JSON user message. Ответ HTTP 200 включал `Windows native mock completion`; downstream mock получил completion запрос на `127.0.0.1:43990` |
| Файловые операции | Фокусированные native tests выше создали, записали и прочитали файлы в Windows пути с диском, пробелами и Unicode |
| Git Bash | `SHAI_BASH_PATH=C:\Program Files\Git\bin\bash.exe`; выполнение прошло, background descendant остановлен после timeout и cancellation |

Временный API mock возвращал статическое OpenAI-совместимое completion. Он проверяет запуск и транспортный путь, но не поведение реальной модели.

## Гонка Windows Job Object

Review подтвердил дефект в прежней последовательности `cmd.spawn()` → `AssignProcessToJobObject`: первичный поток уже мог исполнять Bash и создать потомка до назначения процесса Job Object. Windows `CREATE_SUSPENDED` удерживает первичный поток до `ResumeThread`, поэтому correction в `fix/windows-native` создаёт и настраивает Job, запускает Bash suspended, назначает process handle в Job, находит первичный thread через Tool Help snapshot и только затем возобновляет его. Если assignment, поиск единственного потока или resume завершается ошибкой, выполнение не продолжается без Job: suspended child останавливается и возвращается ошибка.

`suspended_process_does_not_run_before_job_assignment` проверяет marker-файл: до assignment/resume marker отсутствует, после resume появляется. Отдельные native timeout и cancellation regressions подтвердили, что потомок Git Bash не остаётся работающим после обоих сценариев. Это доказательство для проверенных сценариев; Job Objects не являются sandbox. Вложенное ограничение Job на хосте может запретить assignment, в этом случае Bash tool завершается ошибкой.

## Linux WSL2

Команды выполнялись в Ubuntu-26.04 через WSL2 из корня репозитория:

```bash
export CARGO_TARGET_DIR=/home/cybou/.cache/shai-target-learn-audit
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --no-run --locked
cargo clippy --workspace --all-targets --locked
cargo tree -p shai --target x86_64-unknown-linux-gnu -i openssl-sys --locked
cargo test -p shai shell::pty::tests --locked
cargo test -p shai-llm completion_validation_tests --locked
cargo test -p shai-http session::manager::tests --locked
cargo test -p shai-llm http_error_tests --locked
cargo test -p shai-llm retry_logic --locked
cargo test -p shai tui::suggestion::tests --locked
cargo test -p shai tui::input::tests --locked
cargo test -p shai tui::auth::config_env::tests --locked
cargo test -p shai-core tools::fs::verification::tests --locked
cargo test -p shai-core --example benchmark_runner --locked
```

| Проверка | Результат |
|---|---|
| fmt, workspace check, workspace `--no-run`, Clippy | PASS; собраны 5 test executables; Clippy вернул код 0 с учебными/deprecation warnings |
| Linux OpenSSL graph | Содержит `openssl-sys v0.9.109`, `openssl v0.10.73` и `native-tls`; Linux backend сохранён |
| Десять focused regression filters в порядке команд | 7 + 2 + 2 + 3 + 7 + 8 + 1 + 2 + 7 + 8 = **47 passed, 0 failed** |

Первый WSL shell wrapper с ошибочно разобранным циклом завершился до вызова focused тестов; он не запускал широкий test набор. Табличные 47 результатов относятся только к явным командам выше.

## Не проверялось и ограничения

- LM Studio на `http://127.0.0.1:1234/v1/models` не ответил в пределах 2 секунд. Внешние LLM провайдеры не использовались. Поэтому нет живого model run для reasoning extraction, structured output или model-driven tool invocation; локальный mock подтверждает только обычный completion/API путь.
- Нативный macOS build не выполнялся. Unix-зависимости не менялись; WSL2 подтвердил Linux build и focused regressions.
- ConPTY и Windows shell hooks не реализованы. `shai on/off/status` и PTY остаются Unix-only. Bash tool требует установленный Git for Windows и явный абсолютный `SHAI_BASH_PATH`; PowerShell не подменяется.
- Windows compatibility проверялась на указанном Windows 11 x64/MSVC хосте, а не на всех вариантах nested Job Object policy или Windows SDK.
- Полный `cargo test --workspace` не запускался; таким образом избегались тесты, способные использовать настроенную внешнюю LLM конфигурацию. Workspace тесты только компилировались с `--no-run`.

<!--
Исторический документ docs/ru/VALIDATION.md сохранён отдельно: его десять fix audit и известное описание прежней ошибки Job Object не переписывались как новый native run. Новый совместный результат выше относится к указанному learn checkout.
-->

## Повторная проверка в maintainer-аудите

После предыдущего отчёта повторно проверен `learn` `7a4bab9714715251fafa09f04e713bb084f68a4f` (audit baseline); upstream `main` зафиксирован как `ba31c76b072fd41d6eb519d8a2b73395c197f25b`. Подробная сводка всех одиннадцати contributions и red/green evidence находится в [VALIDATION.md](VALIDATION.md).

На Windows x64/MSVC повторены:

```powershell
$env:SHAI_BASH_PATH = 'C:\Program Files\Git\bin\bash.exe'
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --no-run --locked
cargo clippy --workspace --all-targets --locked
cargo test -p shai-core windows_bash_tests --locked
cargo test -p shai-core test_windows_paths_with_drive_space_and_unicode --locked
cargo test -p shai-core test_basic_file_operations_workflow --locked
cargo test -p shai-core test_bash_tool_execution --locked
cargo test -p shai-core test_timeout_keeps_partial_stdout --locked
cargo tree -p shai --target x86_64-pc-windows-msvc -i openssl-sys --locked
cargo tree -p shai --target x86_64-pc-windows-msvc -i schannel --locked
cargo build --release --locked
.\target\release\shai.exe --help
```

Все команды завершились с кодом 0. `windows_bash_tests`: 4 passed; затем три одновременных запуска одного собранного test executable дали 12 passed (по 4 в каждом запуске). Отдельно прошли path/filesystem/Git Bash/timeout фильтры по одному. MSVC `--no-run` собрал пять test executables. `openssl-sys` отсутствует в Windows dependency graph (`nothing to print`), Schannel присутствует. Release executable запущен с `--help`.

Для cancellation test убрано фиксированное ожидание: тест ждёт, пока Git Bash child PID file станет читаемым целым PID, и только после этого посылает cancellation. На ошибке Job assignment suspended child явно убивается и ожидается; при ошибке resume Job закрывается и child ожидается до падения теста. Это предотвращает оставление suspended test process и делает момент cancellation связанным с наблюдаемым запуском потомка.

Внешние LLM providers не использовались. Нативный `POST /v1/chat/completions`, TUI, headless run, локальная конфигурация mock и Git Bash runtime были фактически проверены в предыдущем блоке документа. В этом повторном maintainer-прогоне запущены release `--help` и focused process/path tests, но TUI/headless/HTTP runtime заново не повторялись. LM Studio endpoint не ответил в предыдущем integration run и в этом audit не был повторно доступен; живой локальный model тест остаётся непроверенным. Полная совместимость всех Windows Job nesting policies и macOS runtime остаётся за пределами проверенной среды.
