<!--
Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at https://www.apache.org/licenses/LICENSE-2.0
-->
# Windows: нативный порт и совместная валидация learn

[Оглавление](README.md) · [Отчёт отдельной Windows-ветки](../windows.md) · [Исторический аудит десяти исправлений](VALIDATION.md)

Ветка fix/windows-native на коммите `8f03f01aa3b23faffce9c3e1ed0d5d6f48addc6e` интегрирована в learn поверх десяти ранее проверенных contributions. Отдельная ветка остаётся независимой от учебных комментариев. Результаты отдельных проверок нельзя автоматически переносить на объединённую ветку.

## Что изменилось

- Общие зависимости ядра вынесены из Unix-only Cargo-таблицы; libc остаётся Unix-only.
- windows-sys предоставляет FFI для Windows Job Objects. Cargo.lock обновлён минимально.
- Прямые vendored OpenSSL зависимости ограничены не-Windows платформами; Windows использует Schannel.
- SHAI_BASH_PATH задаёт абсолютный путь к Git Bash. PowerShell не подменяет Bash; WSL не требуется для нативного запуска.
- Job Object с JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE завершает оставшиеся назначенные процессы при закрытии HANDLE. Отказ настройки/назначения приводит к ошибке и остановке непосредственного Child.
- Новый файловый тест проверяет Windows путь с диском, пробелом и Unicode.
- Unix PTY и shell hooks не портированы. Отдельный verifier по-прежнему не гарантирует завершение потомков.

## Границы проверки

В отчёте Windows-ветки зафиксированы MSVC build, TUI, headless с loopback mock, ответ HTTP 405 на GET к POST-маршруту, тесты Git Bash и файловой системы, WSL2 cross-check. HTTP 405 доказывает доступность маршрута, но не полноценный POST inference. LM Studio был недоступен. macOS не проверялся.

При статическом review обнаружено ограничение: Bash запускается до AssignProcessToJobObject. Между spawn и назначением существует окно, в котором ранний потомок может появиться вне Job Object. Успешные тесты timeout/cancellation не исключают эту гонку. Нужно отдельно исследовать назначение job до исполнения (например, атомарное назначение при создании процесса или корректный suspended launch с последующим resume). Нельзя обещать строгую гарантию cleanup до её проверки. Не изменять Unix backend и не подменять проблему дополнительным sleep.

## План совместной проверки

В PowerShell, из clean checkout learn:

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
cargo build --release --locked
.\target\release\shai.exe --help
```

Повторить десять узких регрессионных фильтров из VALIDATION.md под WSL2; платформозависимые PTY-тесты запускать только на Unix. Не запускать unfiltered workspace tests: в них есть реальные LLM-запросы. Использовать отдельные target-dir для разных окружений, временный config directory и loopback-only mock. Проверить TUI, headless и реальный POST HTTP с mock, а также остановку потомков и failure path Job Objects. При доступности LM Studio отдельно проверить обычный chat и structured output, без внешнего провайдера.

**Статус совместной валидации: ожидает локального запуска.** Записать точные SHA, команды, результаты и ограничения в новый раздел этого файла после реального выполнения; исторический VALIDATION.md не переписывать как свежий результат.
