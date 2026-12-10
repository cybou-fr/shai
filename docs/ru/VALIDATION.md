<!--
Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at https://www.apache.org/licenses/LICENSE-2.0
Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
-->
# Техническая валидация десяти contributions

Дата проверки: 10 декабря 2026 г. Базовый upstream: `ba31c76b072fd41d6eb519d8a2b73395c197f25b` (`main`).

## Итог

Проверены десять независимых веток `fix/*` и интеграция `learn`. Для каждой fix-ветки полный `cargo check --workspace --locked`, `cargo fmt --all -- --check` и `cargo clippy --workspace --all-targets --locked` завершились с кодом 0. Все указанные ниже узкие регрессионные фильтры нашли тесты и прошли в WSL2 на Linux x86_64. Дополнительно полный workspace `cargo test --workspace --no-run --locked` собрал пять тестовых бинарников на чистом upstream и на итоговой `learn`.

Текущая проверенная интеграция `learn` содержит три follow-up commit: форматирование rustfmt, тест реального повторного использования fd в PTY и проверку агрегации benchmark. Русские учебные комментарии сохранены. `main` не менялся. Pull Request не создавались; названия и описания будущих PR приведены в конце.

### Сводка веток

| Ветка | Финальный commit | Регрессионные тесты | check / fmt / clippy | Статус PR |
|---|---|---:|---|---|
| `fix/pty-cstring` | `36f417c81fd863a041a3968a6fb3ae510ac0fd78` | 6 passed | PASS / PASS / PASS | Готова |
| `fix/pty-fd-lifecycle` | `4467b9e311c6a042d45fe92584e48f9c5b88d0ff` | 7 passed | PASS / PASS / PASS | Готова с ограничениями ниже |
| `fix/empty-llm-choices` | `502b2807802c2d514c6b0b46b61c6a9eeae8fb51` | 2 passed | PASS / PASS / PASS | Готова |
| `fix/session-registry-lock` | `b13e469616f4874dfc317c4a7073fdd0fc6ecacd` | 2 passed | PASS / PASS / PASS | Готова |
| `fix/anthropic-retry` | `7bf7dea471a2e48bf243f4d9257de8a438a2b23c` | 10 passed | PASS / PASS / PASS | Готова |
| `fix/unicode-completion` | `3b62df99e9876db40d2e1f7d065418abe12478f9` | 9 passed | PASS / PASS / PASS | Готова |
| `fix/auth-backtab` | `3dbb96f001153f547e5142f91cf44d86bbefbf71` | 2 passed | PASS / PASS / PASS | Готова |
| `fix/verification-timeout` | `fac78ae76936a76d378103973bf7a0a6a89eb413` | 7 passed | PASS / PASS / PASS | Готова с ограничениями ниже |
| `fix/benchmark-reporting` | `a9e1d2db0f3198791399b983e35291704197cd61` | 5 passed | PASS / PASS / PASS | Готова |
| `fix/benchmark-utf8` | `17bdc28ce3a69c5cdaf39c20c5ddb12e08ded8cc` | 3 passed | PASS / PASS / PASS | Готова с ограничениями ниже |

Команды workspace выполнялись раздельно в каждом clean fix ref. Тестовые фильтры запускались в одном последовательном checkout-пути: параллельное использование нескольких worktree с одним `CARGO_TARGET_DIR` переиспользовало одноимённые артефакты и давало неверные фильтры. Такие первые результаты отброшены и не учитываются в таблице.

## Среда и базовый upstream

- Хост: Windows x86_64, MSVC stable Rust 1.100.0. Для Unix и PTY использован WSL2 Ubuntu 26.04, Rust 1.96.0, `x86_64-unknown-linux-gnu`.
- Зависимости не обновлялись; сборки выполнялись с `--locked`. PTY тесты выполнены в Linux WSL2; `fix/pty-cstring` дополнительно прошёл AArch64 Linux cross-check. Целевые фильтры не выполняли реальные LLM запросы.
- Чистый `main` точно совпал с базой `ba31c76b072fd41d6eb519d8a2b73395c197f25b`.

На чистом upstream все четыре базовые проверки завершились с кодом 0:

```text
cargo check --workspace --locked                 PASS
cargo test --workspace --no-run --locked         PASS (5 test binaries built)
cargo fmt --all -- --check                       PASS
cargo clippy --workspace --all-targets --locked  PASS
```

В Clippy upstream уже есть предупреждение `ratatui::prelude::Buffer::get` в `shai-cli/src/tui/auth/config_list.rs`. Оно не относится к десяти contributions. На итоговой `learn` Clippy также сообщает `clippy::doc_lazy_continuation` в учебных rustdoc-комментариях; команда завершается кодом 0. Комментарии не удалялись ради подавления этих предупреждений.

### Ошибки окружения, уже присутствующие в upstream

1. Нативная Windows `cargo check --workspace --locked` на `learn` не проходит: `shai-core/Cargo.toml` помещает практически все зависимости после `[target.'cfg(unix)'.dependencies]` в Unix-only таблицу. На Windows из-за этого не видны `openai_dive`, `chrono`, `tracing` и другие crates. Сравнение манифеста с базовым upstream commit подтверждает, что это исходная ошибка; её не исправляли в `main` или в fix-ветках.
2. Нативный Windows запуск LLM тестов также остановился на сборке vendored OpenSSL: в окружении отсутствует `perl`. Unix проверки выполнены через WSL2, где vendored OpenSSL собрался.
3. macOS runtime и macOS ARM64 target не были доступны; macOS сборке статус не присваивался.

## Проверка каждой contribution

### `fix/pty-cstring` — `36f417c81fd863a041a3968a6fb3ae510ac0fd78`

- **Дефект:** `ptsname` возвращает C-строку с NUL, но исходный путь преобразовывался в `String`; `String::as_ptr()` сам по себе не обещает C-терминатор. Передача такого указателя в `libc::open` нарушала FFI контракт.
- **Review и изменения:** `CStr::from_ptr(...).to_owned()` создаёт `CString`, который сохраняет завершающий NUL; `CString::as_ptr()` передаётся непосредственно в `open`. Удалено лишнее приведение указателя. Review не нашёл ошибки в выбранном API. Исправлено форматирование rustfmt.
- **Известные ограничения:** macOS не проверялся.
- **Проверки:** `cargo test -p shai shell::pty::tests --locked` — 6 passed; `cargo check -p shai --target aarch64-unknown-linux-gnu --locked` — PASS; workspace check, fmt и clippy — PASS.
- **Готовность:** готова к PR.

### `fix/pty-fd-lifecycle` — `4467b9e311c6a042d45fe92584e48f9c5b88d0ff`

- **Дефект:** поля `RawFd` не сбрасывались при `close`. Поздний `Drop` мог закрыть тот же номер после его повторного назначения ОС другому ресурсу.
- **Review и изменения:** `close_fd` инвалидирует поле перед закрытием, `close_master_fd` снимает совпадающую регистрацию `MASTER_FD`, обычная очистка и ошибка `fork` используют эти функции. Изначальный тест проверял только helper. Он заменён тестом, который закрывает master через manager, принудительно повторно занимает тот же номер через `dup2`, сбрасывает manager и доказывает, что замещённый Unix stream всё ещё работает.
- **Проверки:** `cargo test -p shai shell::pty::tests --locked` — 7 passed; workspace check, fmt и clippy — PASS.
- **Ограничения:** RawFd остаётся ручным владением, как и в текущей архитектуре. Гонка обработчика `SIGWINCH` с закрытием и фоновый поток stdin, который держит скопированный номер fd, не устранены. Ранний выход освобождает дескрипторы через `Drop`, но восстановление терминала и завершение shell/thread требуют отдельного изменения. Эти сценарии не выдаются за решённые этим patch.
- **Готовность:** готова к PR с явным описанием границ исправления.

### `fix/empty-llm-choices` — `502b2807802c2d514c6b0b46b61c6a9eeae8fb51`

- **Дефект:** успешный HTTP ответ мог содержать пустой `choices`; последующие consumers предполагают первый вариант и могли завершиться паникой или неполной обработкой.
- **Review и изменения:** инвариант проверяется в `LlmClient::chat` до `extract_think_content`, централизованно для не-streaming consumers. Streaming API не менялся. Тесты через mockito подтверждают отклонение пустого списка и сохранение валидного ответа с reasoning content.
- **Проверки:** `cargo test -p shai-llm completion_validation_tests --locked` — 2 passed; workspace check, fmt и clippy — PASS.
- **Готовность:** готова к PR.

### `fix/session-registry-lock` — `b13e469616f4874dfc317c4a7073fdd0fc6ecacd`

- **Дефект:** ссылка на сессию заимствовалась из HashMap под `MutexGuard`, а `cancel().await` выполнялся до снятия блокировки реестра.
- **Review и изменения:** `Arc<AgentSession>` клонируется под lock, guard освобождается перед ожиданием. Тест без таймеров опрашивает cancellation future до подтверждения, проверяет доступность реестра и затем посылает Ack; неизвестная сессия остаётся no-op.
- **Проверки:** `cargo test -p shai-http session::manager::tests --locked` — 2 passed; workspace check, fmt и clippy — PASS.
- **Ограничения:** блокировка контроллера внутри `AgentSession::cancel` остаётся отдельной проблемой и не решается этой веткой.
- **Готовность:** готова к PR.

### `fix/anthropic-retry` — `7bf7dea471a2e48bf243f4d9257de8a438a2b23c`

- **Дефект:** Anthropic постоянные HTTP ошибки возвращались как обычный текст, из-за чего существующая retry-классификация клиента не могла различать категории API.
- **Review и изменения:** используются `ChatClient::error_from_status` и существующий `LlmClient::is_retryable_error`. Особая обработка 429/503/529 сохраняет `RateLimitedError` и `Retry-After`; остальные коды получают типизированную `APIError` по установленной версии `openai_dive`.
- **Проверки:** `cargo test -p shai-llm http_error_tests --locked` — 3 passed; `cargo test -p shai-llm retry_logic --locked` — 7 passed; workspace check, fmt и clippy — PASS. Проверки классификации используют локальные значения статусов, не HTTP вызовы.
- **Готовность:** готова к PR.

### `fix/unicode-completion` — `3b62df99e9876db40d2e1f7d065418abe12478f9`

- **Дефект:** байтовые длины `String::len()` использовались как колонки курсора Ratatui TextArea, которые считаются Unicode scalar values. Это сдвигало позицию после многобайтного текста и могло удалить лишние символы.
- **Review и изменения:** позиции и длины вычисляются через `.chars().count()`, поиск `@` работает по `Vec<char>`. Проверки покрывают ASCII, французские акценты, кириллицу, китайские символы, emoji, cursor position и текст до/после замены.
- **Проверки:** `cargo test -p shai tui::suggestion::tests --locked` — 8 passed; `cargo test -p shai tui::input::tests --locked` — 1 passed; workspace check, fmt и clippy — PASS.
- **Ограничения:** разделитель запроса по-прежнему проверяет обычный пробел; поведение для табов не менялось.
- **Готовность:** готова к PR.

### `fix/auth-backtab` — `3dbb96f001153f547e5142f91cf44d86bbefbf71`

- **Дефект:** `(current_field - 1) % len` выполнял unsigned underflow на первом поле.
- **Review и изменения:** индекс оборачивается явной проверкой нуля, а пустая форма не меняет индекс. Сигнатуры `ProviderInfo` и `EnvVar` соответствуют существующему API.
- **Проверки:** `cargo test -p shai tui::auth::config_env::tests --locked` — 2 passed для пустой, одно- и трёхполевой формы; workspace check, fmt и clippy — PASS.
- **Готовность:** готова к PR.

### `fix/verification-timeout` — `fac78ae76936a76d378103973bf7a0a6a89eb413`

- **Дефект:** timeout отменял future чтения результата процесса; без `kill_on_drop` непосредственный verifier мог продолжить работу.
- **Review и изменения:** `tokio::process::Command::kill_on_drop(true)` поддерживается зафиксированной версией Tokio. Unix тест запускает shell, который пишет маркер до ожидания и должен записать второй маркер после него; по timeout второй маркер не появляется.
- **Проверки:** `cargo test -p shai-core tools::fs::verification::tests --locked` — 7 passed, включая timeout тест; workspace check, fmt и clippy — PASS.
- **Ограничения:** тест подтверждает, что непосредственный shell не продолжил последовательность команд. Его потомок `sleep` может завершиться самостоятельно; прекращение всего дерева процессов не гарантируется. BashTool уже создаёт отдельную process group и посылает SIGTERM/SIGKILL группе, но этот более широкий механизм не извлекался в общий helper: verifier сейчас использует `Command::output()`, а поддержка дерева процессов потребовала бы отдельного изменения управления stdout/stderr и отменой.
- **Готовность:** готова к PR, если утверждение ограничено остановкой непосредственного child process.

### `fix/benchmark-reporting` — `a9e1d2db0f3198791399b983e35291704197cd61`

- **Дефект:** запуск и разбор measurement harness сводились к `Option`, скрывая ошибки процесса и JSON; ошибки выпадали из итоговой статистики.
- **Review и изменения:** harness результат теперь классифицируется как `Result`; проверяются запуск, exit status, маркеры и десериализация. В отдельную функцию вынесена итоговая агрегация. Тесты покрывают PASS/FAIL/NO VERIFY, ERROR, ненулевой exit status, отсутствующие/неверные маркеры, mixed outcomes и случай, когда все попытки завершились ERROR. Несуществующие метрики не подменяются; токены и время суммируются только по корректным отчётам, токены накапливаются в `u64`.
- **Проверки:** `cargo test -p shai-core --example benchmark_runner --locked` — 5 passed; workspace check, fmt и clippy — PASS.
- **Ограничения:** код завершения runner по-прежнему не меняется при FAIL/ERROR; ошибка сборки harness выводится через `expect` до цикла попыток. Эти состояния видимы, но не превращены в новый CLI контракт.
- **Готовность:** готова к PR.

### `fix/benchmark-utf8` — `17bdc28ce3a69c5cdaf39c20c5ddb12e08ded8cc`

- **Дефект:** `s.len()` и срез `&s[..max_len - 3]` считали байты и могли разрезать строку на невалидной границе UTF-8.
- **Review и изменения:** лимит выражен числом Unicode scalar values, префикс строится через `.chars().take(...)`; пределы 0–3 дают соответствующее число точек. Новая зависимость не добавлялась.
- **Проверки:** `cargo test -p shai-core --example benchmark_runner --locked` на отдельной ветке — 3 passed; workspace check, fmt и clippy — PASS.
- **Ограничения:** функция гарантирует границы scalar values, но не объединяет grapheme clusters и не измеряет ширину терминальных ячеек; CJK и emoji могут занимать больше одной колонки.
- **Готовность:** готова к PR с описанием лимита как символов, а не ячеек терминала.

## Итоговая интеграция `learn`

После переноса новых исправлений выполнено:

```text
cargo check --workspace --locked                 PASS
cargo test --workspace --no-run --locked         PASS (5 test binaries built)
cargo fmt --all -- --check                       PASS
cargo clippy --workspace --all-targets --locked  PASS (предупреждения перечислены выше)
```

После интеграции повторно прошли `cargo test -p shai shell::pty::tests --locked` (7 passed) и `cargo test -p shai-core --example benchmark_runner --locked` (8 passed; reporting и UTF-8 вместе). Всего узкие подтверждённые regression tests по десяти contributions: 47 passed. Полный `cargo test --workspace` не является PASS и не маркируется как таковой.

### Зафиксированная ошибка выполнения тестов

В начале проверки некорректно собранный shell-вызов потерял фильтры `cargo test` и случайно запустил широкий набор тестов. В него попали `shai-core/src/tools/tests_llm.rs`, где тесты вызывают `ShaiConfig::get_llm()` и реальный `llm_client.chat(request)`. Несколько таких тестов завершились с ошибкой. Этот запуск был остановлен, его результаты не использовались для оценки contributions и он не повторялся. Поскольку тесты используют настроенный провайдер и могли отправить реальные запросы, нельзя утверждать, что внешний запрос точно не был сделан; в command output учётные данные не печатались. Все последующие запуски были точечными локальными тестами или `--no-run`.

## Английские названия и описания будущих Pull Requests

1. **Preserve the NUL terminator in PTY slave paths** — Keep the `ptsname` result as a `CString` and pass a valid C string to `libc::open`.
2. **Prevent PTY cleanup from closing reused file descriptors** — Invalidate owned fd fields before closing and cover actual descriptor-number reuse during `Drop`.
3. **Reject chat completions with no choices** — Validate the non-streaming response invariant before returning it to downstream agent code.
4. **Release the session registry lock before cancellation awaits** — Clone the session `Arc` under the registry lock and wait for cancellation after unlocking.
5. **Map Anthropic HTTP errors to typed API errors** — Reuse the existing status mapping so retry policy can distinguish permanent and transient errors while preserving `Retry-After`.
6. **Use Unicode character offsets for file completion** — Keep completion detection, deletion and cursor placement aligned with Ratatui TextArea character columns.
7. **Wrap Shift-Tab navigation without underflow** — Move backward safely across empty, single-field and multi-field provider forms.
8. **Stop verifier child processes when timeouts cancel output capture** — Enable Tokio child cleanup when the verifier future is dropped; document that descendant process groups are outside this change.
9. **Include harness failures in benchmark summaries** — Report launch, exit-status and report-parsing errors alongside successful, failed and unverified runs.
10. **Truncate benchmark labels on UTF-8 character boundaries** — Avoid byte slicing through Unicode text while keeping the existing character-count limit.
