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

## Финальный maintainer-аудит веток `fix/*`

Дата: 10 декабря 2026 г. Проверенный checkout перед audit follow-up: `learn` `7a4bab9714715251fafa09f04e713bb084f68a4f`; upstream `main`: `ba31c76b072fd41d6eb519d8a2b73395c197f25b`. Все одиннадцать интеграционных SHA из таблиц выше — предки проверенного `learn`. `git fetch origin --prune` подтвердил текущие remote tips, указанные ниже; они содержат позднейшие branch commits, поэтому их tips не являются предками `learn`. Независимые ветки и `main` не изменялись. HEAD-коммиты всех одиннадцати текущих remote refs имеют `Signed-off-by`.

| Remote ref | Текущий tip | Решение | Red/green и граница доказательства |
|---|---|---|---|
| `fix/pty-cstring` | `84a0a05d490517c49fc5ffcba1f612700e883316` | **NO-GO** | Код сохраняет `ptsname` как `CString`, поэтому C ABI получает завершающий NUL и исходные байты. Но upstream PTY filter тоже проходит (6 passed); отдельного regression test, который различает старое и новое преобразование, нет. Не принимать без красного теста. |
| `fix/pty-fd-lifecycle` | `2858554a26127dcf2dae8a5ce83ea57e26c29bcb` | **NO-GO** | Проверка повторного использования fd в дочернем test process проходит; `cargo test -p shai shell::pty::tests --locked` на `learn` — 7 passed. Текущий тест вызывает новый `close_master_fd`, отсутствующий в upstream; независимый поведенческий red-run на upstream не получен. Этот пробел не скрывается успешным запуском исправленной версии. |
| `fix/empty-llm-choices` | `2717f4f6906f58a80d098a16752006e58e9b451d` | **GO** | Удаление проверки в baseline mutation ломает как обычный completion test, так и structured-output consumer: пустой список приводит к индексированию `choices[0]`. Исправленная версия: 5 focused tests passed, включая mockito structured-output путь. |
| `fix/session-registry-lock` | `26e1e253c98ce6691e39e2575a724cf1dd963ea2` | **GO** | Возврат `cancel().await` под registry lock ломает проверку `try_lock` для несвязанной сессии. Исправленная версия: 2 tests passed; неизвестная сессия сохраняет no-op поведение. |
| `fix/anthropic-retry` | `3281aeb08f56bd44bb4406394dbe97c88bc6a586` | **GO** | Loopback mock: 401 должен дать 1 запрос, 503 + `Retry-After: 0` — начальный запрос и 3 retries. Исходный upstream mapping в отдельном baseline checkout повторил запрос после 401 и провалил exact-count test; исправленный код прошёл оба сценария. В трёх retry-фильтрах текущей `learn`: 5 + 3 + 7 passed. Сеть только loopback. |
| `fix/unicode-completion` | `eb3c8e59071ca321d75657fae7c2c057f418e3ad` | **GO** | Возврат байтовой длины ломает cursor/deletion тест: в Unicode-примере удаляется лишний символ. Исправленная версия: 8 suggestion tests и 1 input test passed; покрыты Unicode scalar values и cursor semantics, не grapheme/display width. |
| `fix/auth-backtab` | `8d1fc70bc3c72d40342ac434ca828b43b73d84cd` | **GO** | Возврат `(index - 1) % len` вызывает unsigned underflow на первом поле. Исправленный focused filter: 2 passed для пустой, одно- и многополевой формы. |
| `fix/verification-timeout` | `f215eeefe46e3bee716dfd949fe453aba82a889f` | **GO** | Baseline mutation без `kill_on_drop(true)` записывает маркер после timeout. Исправленная версия: 7 passed. Доказана остановка непосредственного child process; произвольная группа потомков вне гарантии этого Unix изменения. |
| `fix/benchmark-reporting` | `291e2c2c57deec97ee74fbf0a858e9054f551156` | **GO** | Дополнительно выполнен end-to-end loopback-style smoke с fake harness, который выдаёт валидный PASS JSON и выходит с кодом 9. `main` отображает PASS и считает попытку успешной; `learn` отображает ERROR и итог `1 errors`. Runner unit tests: 8 passed; реальные модели не запускались. |
| `fix/benchmark-utf8` | `aa6b32684ad3b9da8925670f1475879f010069bf` | **GO** | Возврат byte slicing вызывает UTF-8 boundary panic и неверно обрезает `résumé`; исправленные тесты границ Unicode проходят. Вместе с reporting filter: 8 benchmark tests passed. |
| `fix/windows-native` | `494d67013b6b3f37d5572c8ef22de04932c588b7` | **GO** | На чистом upstream native MSVC check останавливается на vendored `openssl-sys`; интегрированный порт проходит MSVC workspace checks. Race исправлен suspended launch → Job assignment → resume. На текущем checkout 3 параллельных test harness × 4 Windows tests = 12 passed; отдельно timeout/cancel проверяют отсутствие Git Bash descendants. Гарантия относится к процессам, назначенным в Job; это не sandbox и не универсальная проверка всех host Job policies. |

`pty-cstring` и `pty-fd-lifecycle` оставлены без дополнительных production abstractions: ревью сочло их исправления минимальными, но в этой проверке не выполнено требование о воспроизводимом red test на точном unpatched upstream. Это **NO-GO для upstream acceptance**, а не заявление, что текущий код неверен.

### Повторная общая проверка `learn`

В WSL2 Ubuntu-26.04, Rust 1.96.0, `CARGO_TARGET_DIR=/home/cybou/.cache/shai-target-maintainer` прошли `cargo fmt --all -- --check`, `cargo check --workspace --locked`, `cargo test --workspace --no-run --locked` (5 test executables) и `cargo clippy --workspace --all-targets --locked`. Затем прошли десять явных фильтров: PTY 7, completion 5, Anthropic HTTP errors 3, retry logic 7, session manager 2, Unicode suggestions 8, Unicode input 1, auth 2, verification 7, benchmark runner 8: **50 passed, 0 failed**. Полный workspace test не запускался.

На Windows 11 x64/MSVC повторены fmt, workspace check, workspace `--no-run` (5 test executables), Clippy и `windows_bash_tests` (4 passed). Три параллельных повторных запуска дали ещё 12/12 passed. Отдельно прошли drive-letter path с пробелами и Unicode, filesystem workflow, Git Bash execution, partial output timeout; Windows dependency graph не содержит `openssl-sys`, содержит Schannel. `cargo build --release --locked` завершился успешно; собранный `target/release/shai.exe --help` исполнился. Clippy завершился с кодом 0, сохранились ранее описанные предупреждения документации/API и unused dependencies.

LM Studio не был проверен доступным локальным model endpoint в этом audit; внешние LLM providers не использовались. Anthropic и benchmark red/green сценарии работали исключительно с loopback/fake harness. macOS runtime остаётся непроверенным. См. [WINDOWS.md](WINDOWS.md) по Job Object, Windows runtime и ограничениям.

## Follow-up для upstream-подготовки

Следующая проверка закрыла два NO-GO выше: `fix/pty-cstring` получил тест реального `ptsname` на сохранение байтов и NUL-терминатора; `fix/pty-fd-lifecycle` получил воспроизведение старого stale-close на чистом `main` в дочернем test process и проверку `fcntl` до создания `UnixStream`. Structured Output и Anthropic retry tests находятся в отдельных ветках. Windows cancellation test теперь требует точную ошибку, а suspended test child очищается при ошибке назначения/возобновления.

Все одиннадцать текущих branch tips имеют DCO sign-off и являются потомками upstream `main`; пять обоснованных follow-up commits отправлены fast-forward. Итоговые SHA и команды с результатами записаны в [коротком английском отчёте](../CONTRIBUTION_VALIDATION.md). `main` и шесть остальных contribution refs не изменялись.

## Вторая фаза — 11 декабря 2026 г.

Обновлённые refs получены командой `git fetch --all --prune`. `main` остался на `ba31c76b072fd41d6eb519d8a2b73395c197f25b`; `learn` на проверенной исходной ревизии `3c682777ff4ae362496a4020236eeaec418aa0c1`. Все четыре Phase II branch tips присутствуют в истории `learn`:

| Contribution | Проверенный branch tip | Фокусный результат Linux WSL2 | Фокусный результат Windows MSVC |
|---|---|---:|---:|
| `fix/benchmark-fixture-cleanup` | `299f62a75e837e366380dc4e6c9a49234b49b436` | 5 passed | Тест Unix-only: 0 собранных тестов |
| `fix/edit-line-endings` | `287a5786c85d23660706b754594e60445bae2662` | 24 passed | 24 passed |
| `fix/verify-written-files` | `7066212aa21b1972b8ad7b1c551928f310cf3842` | operation log 6 + write 8 passed | operation log 6 + write 7 passed |
| `fix/fetch-response-limit` | `5a95cfcc547f4cd424c7fb9fcf492ed6527170fa` | 6 passed | 6 passed |

Linux среда: Ubuntu 26.04 в WSL2, Rust 1.96.0. Windows: Windows 11 x64, stable Rust 1.100.0, `x86_64-pc-windows-msvc`. Все проверки ниже использовали `--locked`; `Cargo.lock` не менялся.

### Workspace checks

На обеих платформах прошли `cargo fmt --all -- --check`, `cargo check --workspace --locked` и `cargo clippy --workspace --all-targets --locked` (Clippy exit code 0). Сначала Windows `fmt --check` нашёл rustfmt differences в пяти затронутых Rust-файлах; `cargo fmt --all` применил только форматирование, после чего проверка прошла. Clippy сообщил прежние предупреждения в русских rustdoc и deprecated `ratatui::Buffer::get`; на Windows также предупреждения unused dependencies. Полный workspace test не запускался.

На Windows прошёл `cargo test --workspace --no-run --locked`: собраны 5 тестовых executable. Прошёл `cargo build --release --locked`; `target/release/shai.exe --help` исполнился с кодом 0.

На WSL2 команда `cargo test --workspace --no-run --locked` сначала исчерпала место при линковке. После удаления только временного каталога `/tmp/shai-phase2-target` повторная команда прошла и собрала 5 executable:

```bash
CARGO_TARGET_DIR=/tmp/shai-phase2-target CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
  cargo test --workspace --no-run --locked
```

Сначала проверены независимые diffs четырёх fix refs относительно `main`, затем интегрированные тесты на `learn`. Linux focused команды и результаты:

```text
cargo test -p shai-core --example measurement_harness fixture_tests --locked  5 passed
cargo test -p shai-core tools::fs::edit::tests --locked                    24 passed
cargo test -p shai-core tools::fs::operation_log::tests --locked             6 passed
cargo test -p shai-core tools::fs::write::tests --locked                     8 passed
cargo test -p shai-core tools::fetch --locked                                6 passed
Итого: 49 passed, 0 failed.
```

На Windows те же focused filters дали 43 passed; Unix fixture-фильтр собрал 0 тестов и не засчитан как подтверждение. Отдельно Windows regression filters дали 8/8: `windows_bash_tests` (4), `test_windows_paths_with_drive_space_and_unicode` (1), `test_basic_file_operations_workflow` (1), `test_bash_tool_execution` (1), `test_timeout_keeps_partial_stdout` (1). Git Bash нужно задавать явно:

```powershell
$env:SHAI_BASH_PATH = 'C:\Program Files\Git\bin\bash.exe'
cargo test -p shai-core windows_bash_tests --locked
cargo test -p shai-core test_bash_tool_execution --locked
cargo test -p shai-core test_timeout_keeps_partial_stdout --locked
cargo test -p shai-core test_windows_paths_with_drive_space_and_unicode --locked
cargo test -p shai-core test_basic_file_operations_workflow --locked
```

Первые Windows запуски без повышенного доступа завершились ошибкой MSYS `NtCreateDirectoryObject ... 0xC0000022`; повторный запуск с тем же Git Bash под разрешённым elevated process прошёл. В тесте Git Bash отмена и timeout проверяют завершение потомков в Job Object, а suspended-start test проверяет отсутствие выполнения до назначения. Это фактические результаты для данного хоста, не гарантия для иной политики Job Objects или файловой системы.

### Dependency graph и review заметки

`cargo tree -p shai --target x86_64-pc-windows-msvc -i openssl-sys --locked` не нашёл `openssl-sys`; `cargo tree -p shai --target x86_64-pc-windows-msvc -i schannel --locked` подтвердил Schannel. В Linux WSL2 `cargo tree -e features --locked -i openssl-sys` подтвердил `openssl-sys` и feature `vendored` через `native-tls`.

- **Fixture cleanup — GO по доступным regression tests.** Новый корень создаётся эксклюзивно, проверяется канонический cwd внутри него; тесты покрывают существующий output directory, внешний cwd, symlink и cleanup. При ошибке harness оставляет fixture. Это не sandbox для доверенных shell setup-команд; тесты ограничены Unix.
- **Line endings — GO.** Проверены CRLF, LF, смешанные окончания, вставка, замена и отсутствие завершающего newline. Изменение относится к hash-anchored edits; обычная файловая запись остаётся текущей.
- **Written-file verification — GO.** Успешная запись добавляет файл для проверки, неуспешная запись не добавляет, повторная запись повторно ставит его в очередь. Дедупликация использует исходную строку пути, не canonical file identity.
- **Fetch response limit — GO.** Loopback тесты проверили `Content-Length`, chunked body, точный лимит, UTF-8, разбитый между чанками multibyte символ и объявленный Windows-1252 charset. Внешние URL и LLM providers не использовались. Отдельный timeout regression test для fetch в этом прогоне не запускался.

Atomic replacement не реализовывался. Предварительное исследование: Rust `std::fs::rename` на Linux соответствует `rename(2)`; атомарная замена требует того же filesystem. Замещается directory entry: symlink назначения заменяется как ссылка, а hard links и уже открытые handles к старому inode продолжают видеть старый файл. Метаданные temp-файла (mode, owner, ACL/xattrs) не следует считать автоматически унаследованными от старого файла; для crash durability отдельно нужны sync temp-файла и родительского каталога. В Windows `std::fs::rename` использует `MoveFileExW` с fallback; замена существующего файла зависит от версии Windows и поддержки `FileRenameInfoEx` файловой системой, а открытые назначения могут блокировать операцию. Win32 `ReplaceFile` имеет отдельную семантику сохранения ACL и атрибутов. Перед реализацией нужны конкретные тесты на NTFS и Linux для permissions/ownership/ACL, symlink, hardlink, open handles и отказов записи; общей транзакционной абстракции не добавлять. См. [Rust `fs::rename`](https://doc.rust-lang.org/std/fs/fn.rename.html) и [Microsoft: Moving and Replacing Files](https://learn.microsoft.com/en-us/windows/win32/fileio/moving-and-replacing-files).

Четыре новых production/test contributions не имеют `Signed-off-by` trailer в соответствующих исходных commits (`573f78d`, `287a578`, `3676184`, `5a95cfc`). Перед upstream submission требуется DCO подтверждение авторов; историю опубликованных веток не переписывали. Red/green прогоны этих четырёх веток против исходного unpatched `main` отдельно не запускались в этой валидации. macOS не проверялся.

## Phase II: независимая финальная проверка

Проверка начата 11 декабря 2026 г. Четыре ветки проверялись в отдельных worktrees `.phase2-worktrees/<branch>` с независимым `CARGO_TARGET_DIR` в WSL2, чтобы исключить повторное использование бинарников тестов из другого checkout. SHA remote refs: `fix/benchmark-fixture-cleanup` `299f62a75e837e366380dc4e6c9a49234b49b436`, `fix/edit-line-endings` `287a5786c85d23660706b754594e60445bae2662`, `fix/verify-written-files` `7066212aa21b1972b8ad7b1c551928f310cf3842`, `fix/fetch-response-limit` `5a95cfcc547f4cd424c7fb9fcf492ed6527170fa`; upstream `main` `ba31c76b072fd41d6eb519d8a2b73395c197f25b`. Все четыре tips — предки интеграционного `learn` `3c682777ff4ae362496a4020236eeaec418aa0c1`. Ранее сохранённые незакоммиченные rustfmt-only изменения и отчёт на `learn` не трогались.

Команды каждого focused прогона выполнялись из соответствующего worktree:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked
cargo test -p shai-core <contribution filter> --locked
```

Фактические общие проверки веток завершились так: `cargo check --workspace --locked` — exit 0 на всех четырёх ветках; `cargo clippy --workspace --all-targets --locked` — exit 0 на всех четырёх. Clippy в каждом случае сообщил одно существующее предупреждение `ratatui::Buffer::get` в `shai-cli/src/tui/auth/config_list.rs:583`. `cargo fmt --all -- --check` завершился exit 1 на всех четырёх ветках из-за форматирования изменённых contribution-файлов; тот же WSL2 formatter на чистом `origin/main` завершился exit 0. Повторный `cargo fmt` как мутация веток не выполнялся. На Windows точный `cargo fmt --all -- --check` после удаления тестовых изменений дал exit 1 для fixture, edit и verify; fetch проверялся на Windows до удаления временных кейсов и завершился exit 1, а его committed форматирующее отличие дополнительно подтверждено clean WSL2 check.

Точные focused команды, выполненные из соответствующих worktrees (для каждой ветки задан отдельный `CARGO_TARGET_DIR`):

```bash
# fix/benchmark-fixture-cleanup
CARGO_TARGET_DIR=/tmp/shai-benchmark-fixture-target cargo test -p shai-core --example measurement_harness fixture_tests --locked -- --nocapture
# fix/edit-line-endings
CARGO_TARGET_DIR=/tmp/shai-edit-line-endings-target cargo test -p shai-core tools::fs::edit::tests --locked
# fix/verify-written-files
CARGO_TARGET_DIR=/tmp/shai-verify-written-files-target cargo test -p shai-core tools::fs::write::tests --locked
# fix/fetch-response-limit
CARGO_TARGET_DIR=/tmp/shai-fetch-response-limit-target cargo test -p shai-core tools::fetch --locked -- --nocapture
```

`fix/fetch-response-limit`: focused suite с тремя временными дополнительными кейсами прошёл, 9 passed, 0 failed (exit 0); исходные branch tests составляют 6/6. Временная loopback red test в upstream `main` (`ba31c76...`) провалила assertion ограничения 1 MiB (exit 101), потому что старый `Response::text()` вернул тело длиной 1 MiB + 1; исправленная ветка отбрасывает тело сверх лимита. Loopback тесты охватили точный лимит, +1 байт в chunked body, таймаут чтения тела, объявленную windows-1252, split UTF-8, некорректный UTF-8 с replacement character и UTF-8 BOM. После удаления временных кейсов повторный clean focused build завершился `No space left on device` до запуска тестов (exit 101). MIME charset сохраняет прежний выбор кодировки; обычный HTTP status проверяется после чтения тела, но oversized body возвращает ошибку без status metadata. Лимит 1 MiB меняет поведение, отклоняя большие легитимные ответы; конфигурации лимита нет. Отдельный loopback test на status metadata не добавлялся.

`fix/edit-line-endings`: clean upstream `main` провалил временный тест точных CRLF байтов (exit 101); исправленная ветка прошла unique focused filter: 26 passed, 0 failed (exit 0), включая 2 временных byte/EOF кейса; исходные branch tests составляют 24/24. Покрыты пустая замена, вставка в EOF, многострочная замена и отсутствие завершающего newline; существующие тесты включают LF, CRLF и смешанные разделители. После удаления временных кейсов clean focused build завершился `No space left on device` до запуска тестов (exit 101).

`fix/verify-written-files`: focused suite с двумя временными кейсами прошёл, 10 passed, 0 failed (exit 0); исходные branch tests составляют 8/8. Подтверждены доставка успешной записи verifier consumer-у, повторный overwrite, отсутствие постановки после failed write, preview без записи/очереди и дедупликация одинаковых текстовых путей. Временный consumer test на clean upstream `main` провалился (0 passed, 1 failed, exit 101): запись не передавалась verifier-у. Verification-disabled путь по-прежнему коротко завершается на `!config.enabled` в неизменённом `run_verification`; отдельный тест этого пути в текущем аудите не исполнялся. После удаления временных кейсов clean focused build завершился `No space left on device` до запуска тестов (exit 101). Тестовые изменения не включены в ветки.

`fix/benchmark-fixture-cleanup`: focused suite с двумя временными кейсами завершился exit 101: 6 passed, 1 failed; исходные branch tests составляют 5/5. Тест в `TempDir` подтвердил дефект: после rename корня fixture и подмены его другой ordinary directory `cleanup_fixture` вернул успех и удалил подмену; symlink подмена отклоняется. На clean upstream `main` assertion безопасного отказа для существующей папки провалился (0 passed, 1 failed, exit 101); прежний `--clean` сценарий принимает её и может удалить данные. Это подтверждённый дефект владения корнем, поэтому решение по ветке **NO-GO** до исправления. Clean focused rerun после удаления временного теста завершился `No space left on device` до запуска тестов (exit 101). Cleanup не является sandbox для setup shell-команд. `benchmark_runner` создаёт `benchmarks-<UTC timestamp seconds>/<task>`: повтор в ту же секунду может столкнуться с уже существующей task папкой и получить отказ вместо переиспользования.

Все baseline reproduction-изменения были временными, выполнялись только в чистом `main` worktree и были восстановлены; они не коммитились. После завершённых focused runs все четыре clean focused retries завершились ошибкой компиляции `No space left on device` (exit 101), до начала исполнения тестов; test counts для них не применимы. Остальные focused results приведены выше и были собраны в отдельных target dirs. DCO `Signed-off-by` отсутствует у production commits `573f78d`, `287a578`, `3676184`, `5a95cfc`; sign-offs не подделывались. Решение для edit, verify и fetch: исправления функционально подтверждены **GO**, но upstream submission **NO-GO** до форматирования contributions и получения авторских DCO sign-offs. Fixture cleanup — **NO-GO** по подтверждённому риску удаления подменённого каталога. Worktrees чисты; refs `learn` и `main`, опубликованные PRs и remote contribution branches не изменялись. На `learn` сохранены исходные незакоммиченные rustfmt-only изменения, а валидационный отчёт обновлён.

## Финализация remediation — 11 декабря 2026 г.

Исправлена подтверждённая ошибка владения fixture на `fix/benchmark-fixture-cleanup`: Unix fixture теперь удерживает открытый handle каталога и перед принятием результата setup и перед cleanup сверяет тип каталога, device и inode. Исчезнувший путь, symlink и заменённый каталог отклоняются. На не-Unix автоматический cleanup консервативно возвращает ошибку; сравнение канонических путей не используется как доказательство identity.

Красный reproduction выполнялся в отдельном временном worktree на предыдущем implementation commit `299f62a75e837e366380dc4e6c9a49234b49b436`. Команда `cargo test -p shai-core --example measurement_harness temporary_replacement_directory_regression --locked` завершилась `0 passed, 1 failed`, exit 101: старый cleanup принял заменённый ordinary directory и удалил его содержимое. После исправления `cargo test -p shai-core --example measurement_harness fixture_tests --locked` прошёл: **6 passed, 0 failed**, exit 0. Покрыты обычный cleanup, существующая output directory, вложенный working directory, выход через каталог и symlink, symlink replacement и replacement directory. Все пользовательские данные для сценариев находились в `TempDir`.

На четырёх независимых fix worktrees `cargo fmt --all` выполнен; `cargo fmt --all -- --check` завершился exit 0 для каждого. WSL2 использовал отдельный target `/home/cybou/.cache/shai-phase2-target` и параметры `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`. `df -h /tmp /` показывал 7.7 GiB свободно на `/tmp` и 794 GiB на WSL filesystem. Первичная сборка в target под `/mnt/c` была остановлена до старта тестов из-за медленной компиляции vendored OpenSSL на Windows-mounted filesystem; сборка была повторена в dedicated WSL filesystem target. User directories и прежние build targets не удалялись.

Финальные focused проверки WSL2, команды выполнялись в независимом worktree соответствующей ветки:

```bash
CARGO_TARGET_DIR=/home/cybou/.cache/shai-phase2-target \
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
cargo test -p shai-core --example measurement_harness fixture_tests --locked
# benchmark-fixture-cleanup: 6 passed, exit 0

CARGO_TARGET_DIR=/home/cybou/.cache/shai-phase2-target \
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
cargo test -p shai-core tools::fs::edit::tests --locked
# edit-line-endings: 25 passed, exit 0

CARGO_TARGET_DIR=/home/cybou/.cache/shai-phase2-target \
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
cargo test -p shai-core tools::fs::write::tests --locked
# verify-written-files: 10 passed, exit 0

CARGO_TARGET_DIR=/home/cybou/.cache/shai-phase2-target \
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
cargo test -p shai-core tools::fetch --locked
# fetch-response-limit: 10 passed, exit 0

CARGO_TARGET_DIR=/home/cybou/.cache/shai-phase2-target \
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
cargo clippy -p shai-core --all-targets --locked
# each of the four branches: exit 0
```

Fetch tests exercise the exact 1 MiB chunked-body boundary and 1 MiB + 1 rejection, a timeout while streaming, invalid UTF-8 replacement, UTF-8 BOM, declared Windows-1252 decoding, split UTF-8, and a loopback HTTP 404 with status/method/content-length/response-header metadata. The fixed 1 MiB limit is an observable compatibility restriction: a legitimate larger response is rejected; the limit is not configurable. An over-limit response still fails before normal status metadata is returned. Existing status and charset behavior for in-limit bodies remains tested.

Earlier audit red/green evidence is retained for the other three production fixes: the exact-byte line-ending reproduction failed on clean upstream `main` (0 passed, 1 failed, exit 101) and passed on the corrected branch; the written-file verifier consumer reproduction failed on clean upstream `main` (0 passed, 1 failed, exit 101) and now passes on the corrected branch; the >1 MiB Fetch reproduction failed on clean upstream `main` (0 passed, 1 failed, exit 101) and now passes with the bounded reader. These previous baseline runs were not repeated because only regression tests were finalized in this remediation.

The Unix handle check and recursive path removal are not atomic as a pair; a concurrent filesystem mutation between the check and removal can still race. The implementation does not claim sandbox guarantees. On Windows and other non-Unix systems fixture cleanup deliberately refuses automatic deletion. The benchmark harness still invokes `sh` for setup/verification; this remediation does not make that harness native to Windows.

Updated branch commits:

| Branch | Local SHA до DCO finalization | Focused tests | Decision |
|---|---|---:|---|
| `fix/benchmark-fixture-cleanup` | `bff85fbf3399dd05e04916e6289a0f06a6523e89` | 6 passed; replacement red on prior SHA | **GO**, with non-Unix cleanup disabled and Unix TOCTOU limit documented |
| `fix/edit-line-endings` | `5987cba873eaafcae2e6ac2f984fd652ea82d773` | 25 passed | **GO** |
| `fix/verify-written-files` | `340aaec269557a9cf4b7a061c376edd57abaf713` | 10 passed | **GO** |
| `fix/fetch-response-limit` | `2569a0ab0fa05890d1a194c96b073e306241dd6f` | 10 passed | **GO**, with fixed 1 MiB limit documented |

На момент записи предыдущего раздела новые remediation commits оставались без `Signed-off-by`; авторское подтверждение ещё не было получено. Windows Clippy на независимых branches, основанных непосредственно на `main`, не является валидным cross-platform check: эта база не содержит интегрированного Windows manifest fix и MSVC показывает отсутствующие зависимости, находящиеся под `cfg(unix)` в upstream manifest. Валидация integrated `learn` на MSVC записана выше. `main`, опубликованные PR #165–#173 и посторонние contribution refs не изменялись; PR не создавался.

После переноса интегрированная `learn` достигла локального SHA `09f8bedb70590db8608f12a614e05ddb0363e756`. В Windows 11 x64/MSVC `cargo check --workspace --locked`, `cargo test -p shai-core --no-run --locked`, `cargo check -p shai-core --example measurement_harness --locked` и `cargo clippy --workspace --all-targets --locked` завершились exit 0. В `--no-run` собран один `shai-core` test executable; тесты provider-контакта не исполнялись. Windows focused filters прошли: edit 25, write 9 (Unix verifier-consumer test неприменим), Fetch 10; Unix-only fixture tests на Windows не запускались.

В WSL2 интегрированная ветка прошла `cargo check --workspace --locked` (exit 0) и четыре явных focused filters: fixture 6, edit 25, write 10, Fetch 10 — всего **51 passed, 0 failed**. Все команды использовали `--locked`; `Cargo.lock` не менялся. Workspace tests целиком не запускались. Исправленные ветки после remediation прошли `cargo fmt --all -- --check` и `cargo clippy -p shai-core --all-targets --locked` (каждая exit 0); интегрированная `learn` прошла Windows workspace Clippy (exit 0, только существующие warnings). На Windows-windows-only проверка fixture ограничена компиляцией fallback: автоматическое удаление намеренно отключено на non-Unix.

До DCO finalization remediation и merge commits были только локальными. `main` остался `ba31c76b072fd41d6eb519d8a2b73395c197f25b`; published PR #165–#173 и unrelated contribution refs не менялись. Полная provider-contacting или workspace test suite не запускалась.

## DCO finalization — 11 декабря 2026 г.

Автор подтвердил право внести все четыре Phase II фикса в SHAI под Apache 2.0. Использована Git identity `Stanislav Saveliev <ioustamora@gmail.com>`, совпадающая с предыдущими подписанными contributions. Перед переписыванием branch refs были получены командой `git fetch origin`; все исходные fix branches были чистыми. Их pre-signing tree IDs были записаны и после добавления trailers совпали побайтно на уровне Git tree. Ни код, ни файлы документации в этих branch trees не менялись при DCO rebase; сохранены исходные subject и body сообщений. Каждый commit после `origin/main` теперь содержит ровно соответствующий `Signed-off-by` trailer.

| Branch | Remote tip до публикации | Signed final SHA | Signed commits | Source tree до/после |
|---|---|---|---:|---|
| `fix/benchmark-fixture-cleanup` | `299f62a75e837e366380dc4e6c9a49234b49b436` | `5e3ecc807f74f8f6bf44f4eff8ce2ec17d3d6eea` | 3 | `3f1475d691e21d218cca7b3a5ce86caad65ba7a1` |
| `fix/edit-line-endings` | `287a5786c85d23660706b754594e60445bae2662` | `387059636907de2aabf4e704f64b0a122dabb9ec` | 2 | `13e75167c71bba1b704e15b31771ffc31ff8ce8e` |
| `fix/verify-written-files` | `7066212aa21b1972b8ad7b1c551928f310cf3842` | `17020f17a14ca6d24ffe4f025854827f357c2f8e` | 3 | `fc8f01c9e55168f0d34a7545d55ff5e1d80d3e48` |
| `fix/fetch-response-limit` | `5a95cfcc547f4cd424c7fb9fcf492ed6527170fa` | `4a3d1ff159f55254690ff96eecf2e2e53367f4d3` | 2 | `51e562ad1b2b3a6d2e015b41edbaea20e1bbd9dd` |

For each branch, `git merge-base --is-ancestor origin/main <branch>` returned 0 before signing and again after rebase. `cargo fmt --all -- --check` returned 0 on all four final signed branches. Regressions were not rerun because the branch tree IDs are identical to the already validated source trees. The four signed histories were recorded in local `learn` using `ours` merges; the merge trees match `learn` at `2cd090c47a096087cc1dfa24f9318c9462a22986` (`7fabd1aaa0df51e893c38f5c43ed0852bb25e92f`), so these metadata-only merges did not alter validated code or Russian educational documentation. The learn commit before this report update is `120aa4a56fbbf62e009413ff87290c4b99936cd9`.

Remote branch refs still point to the unsigned tips in the table. Replacing those commit IDs requires a non-fast-forward update. No force-push was performed because explicit force-push authorization was not given. The signed branch histories and learn integration are ready locally for publication. Technical submission decision: **GO** for all four contributions. Remote publication remains pending the required branch-ref update. Existing limitations remain: fixture cleanup is deliberately unsupported on non-Unix and Unix identity-check/removal is not atomic; Fetch rejects responses over 1 MiB.
