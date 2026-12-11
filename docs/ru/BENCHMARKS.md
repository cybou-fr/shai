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
# Benchmark: измерение качества агента

[Оглавление](README.md) · [Исходная документация](../benchmarks.md) · [Отчёт валидации](VALIDATION.md)

## Два уровня

[measurement_harness.rs](../../shai-core/examples/measurement_harness.rs) выполняет сценарий через агента, собирает AgentEvent, статистику токенов, время, результаты инструментов и проверок. [benchmark_runner.rs](../../shai-core/examples/benchmark_runner.rs) запускает harness по сценариям и агрегирует отчёты.

Сценарий JSON содержит goal, name, category, difficulty, prompts, setup и verify. setup/verify — исполняемые команды. Изучите их до запуска. Используйте изолированный временный каталог, доверенные сценарии и явно выбранный локальный или mock-провайдер. Новая реализация требует свежий --output-dir, проверяет канонический рабочий путь и удаляет только созданный корень fixture. Это не песочница: запускайте исключительно доверенные setup/verify. Изменения ещё требуют локальной регрессионной проверки.

## Категории результата

| Категория | Значение |
|---|---|
| PASS | Отчёт получен, все предоставленные проверки прошли |
| FAIL | Отчёт получен, хотя бы одна проверка не прошла |
| NO VERIFY | Отчёт получен, проверок нет |
| ERROR | Ошибка запуска, завершения или разбора отчёта |

Инвариант при корректном учёте: attempted = passed + failed + no_verify + errors. Токены и время суммируются только по валидным отчётам. Отсутствие отчёта — не нулевое потребление. Exit code runner сам по себе не отражает все FAIL/ERROR.

Пример: 10 попыток, 6 PASS, 1 FAIL, 1 NO VERIFY, 2 ERROR. Успешность по всем попыткам — 60%, а среди семи проверенных отчётов — 6/7. Эти знаменатели отвечают на разные вопросы.

## Метрики и ограничения

- total_input/output/cached — суммы событий по сохранённым ходам; cached не следует повторно добавлять к input.
- cache_hit_rate = cached / input при ненулевом input.
- compaction_ratio = compacted_bytes / original_bytes; это отношение объёма результатов инструментов, не числа токенов.
- total_duration_ms — интервал, определённый harness; не чистая latency модели.
- Число завершённых tool calls не равно числу успешных вызовов.

HARNESS_TURN_TIMEOUT_MS по умолчанию равен 120000. Timeout ожидания может не отменять сам шаг; запоздалые события способны искажать метрики. Нет общего дедлайна сценария.

## Воспроизводимый локальный эксперимент

Сначала тестируйте runner без моделей:

```bash
cargo test -p shai-core --example benchmark_runner --locked
```

В learn восемь тестов runner прошли по историческому отчёту. Для настоящего сравнения Balanced и Verbose фиксируйте модель, квантизацию, backend, контекст, температуру, набор инструментов, commit SHAI, сценарии и окружение. Повторяйте каждый сценарий, сохраняйте сырые отчёты и отдельно учитывайте все ошибки. Сравнение скорости имеет смысл только при сопоставимой успешности задач.

Реальные команды запуска и формат сценариев см. в [оригинальном руководстве](../benchmarks.md). Не запускайте их автоматически: они могут отправить запросы внешнему провайдеру или выполнять shell-команды. Настоящие результаты TwIL-8B в SHAI пока не подтверждены.
