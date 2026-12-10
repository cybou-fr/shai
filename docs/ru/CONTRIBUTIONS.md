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
# Десять исправлений: инженерная практика

[Оглавление](README.md) · [Отчёт валидации](VALIDATION.md) · [Правила upstream](../../CONTRIBUTING.md)

База: ba31c76b072fd41d6eb519d8a2b73395c197f25b. Каждая fix-ветка независима. В learn исправления объединены с русскими пояснениями. Не переносите учебные комментарии в upstream PR.

| Ветка | Инвариант и регрессия | Тестов по отчёту |
|---|---|---:|
| fix/pty-cstring | Путь slave остаётся CString до libc::open, включая NUL; AArch64 cross-check | 6 |
| fix/pty-fd-lifecycle | Закрытый fd инвалидирован; повторно занятый номер не закрывается при Drop | 7 |
| fix/empty-llm-choices | Непотоковый ответ без choices отклоняется до использования; mock HTTP | 2 |
| fix/session-registry-lock | Глобальный Mutex не удерживается до Ack cancellation | 2 |
| fix/anthropic-retry | Постоянные HTTP-ошибки типизированы; Retry-After сохранён | 10 |
| fix/unicode-completion | Индексы обнаружения, удаления и курсора — символы, не байты | 9 |
| fix/auth-backtab | Переход через индекс 0 без unsigned underflow | 2 |
| fix/verification-timeout | Timeout останавливает непосредственный verifier | 7 |
| fix/benchmark-reporting | Ошибки harness учитываются даже без корректных отчётов | 5 |
| fix/benchmark-utf8 | Срез не разрывает UTF-8; границы 0–3 обработаны | 3 |

53 успешных исполнения в отдельных ветках, 47 разных тестов после исключения повторных шести PTY-тестов. Это не число вновь написанных тестов. Итоговая learn: 7 PTY + 8 benchmark-тестов повторно прошли согласно VALIDATION.md. Здесь не воспроизводятся результаты как новые измерения.

## Безопасная валидация

В WSL2:

```bash
cargo check --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked
cargo test --workspace --no-run --locked
cargo test -p shai-llm completion_validation_tests --locked
cargo test -p shai-http session::manager::tests --locked
cargo test -p shai-core --example benchmark_runner --locked
```

Остальные узкие фильтры — в VALIDATION.md. Не запускайте весь workspace test без изоляции: некоторые тесты вызывают реальные LLM. Разные checkout/worktree не должны конкурировать за общий target-dir при проверке разных версий одноимённых бинарников. --no-run компилирует тесты, но не выполняет их. Clippy с кодом 0 может содержать предупреждения.

## Что не исправлено

PTY сохраняет ручное владение RawFd и гонки сигналов/фонового ввода. Verification не гарантирует завершение всего дерева процессов. Unicode scalar value не равен grapheme cluster или терминальной колонке. Benchmark runner показывает ошибки, но не меняет exit status при каждом FAIL/ERROR. Нативный Windows-порт интегрирован отдельно от десяти исходных исправлений; его независимая ветка прошла проверки, но совместная валидация learn ещё предстоит. См. [WINDOWS.md](WINDOWS.md).

## Подготовка upstream PR

Проверьте текущий upstream, открытые PR и аналогичные fixes перед отправкой. Один PR — один логический дефект; описание включает причину, минимальный diff, регрессионный тест, результаты и ограничения. Upstream требует Apache-2.0, документирование, unit-тесты и DCO sign-off. Sign-off добавляет сам автор своим реальным именем и адресом только если может подтвердить условия DCO. Наличие ветки не означает созданный или принятый PR.
