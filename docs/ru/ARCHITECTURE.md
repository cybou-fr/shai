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
# Архитектура SHAI: от запроса до результата

[Оглавление](README.md) · [Оригинальная архитектура](../../shai-core/src/agent/README.md) · [Машина состояний](../../shai-core/src/agent/states/README.md)

## Границы компонентов

```mermaid
flowchart TD
    CLI[shai-cli: TUI и Headless] --> CORE[shai-core: агент]
    HTTP[shai-http: HTTP и SSE] --> CORE
    CORE --> B[Brain: решение о следующем шаге]
    B --> L[shai-llm: LlmClient и LlmProvider]
    L --> API[LLM endpoint]
    CORE --> T[Tools: исполнение и результаты]
    T --> FS[Файлы, команды, MCP]
    M[shai-macros: генерация кода] -.-> T
```

Стрелки показывают основные взаимодействия, а не порядок каждого вызова. Brain выбирает действие; инструменты выполняют его после проверок. Провайдер не исполняет shell-команды.

## Один агентный шаг

1. Controller передаёт команду через канал протокола; ответ приходит через backchannel.
2. Машина состояний принимает ввод, готовит контекст и запускает асинхронный шаг Brain.
3. Brain формирует запрос с историей, системными инструкциями, бюджетом и доступными инструментами.
4. LlmClient делегирует запрос конкретному LlmProvider.
5. Ответ преобразуется в решение; оркестратор проверяет параметры и разрешения и запускает допустимые инструменты.
6. Результаты попадают в trace; агент продолжает обработку либо возвращает управление пользователю.

Файлы: [protocol.rs](../../shai-core/src/agent/protocol.rs), [actions/brain.rs](../../shai-core/src/agent/actions/brain.rs), [actions/tools.rs](../../shai-core/src/agent/actions/tools.rs), [coder.rs](../../shai-core/src/runners/coder/coder.rs).

## Машина состояний

| Состояние | Роль |
|---|---|
| Starting | Инициализация |
| Running | Готовность к следующему шагу |
| Processing | Brain или инструменты |
| Paused | Ожидание ввода пользователя |
| Completed / Failed | Терминальные исходы |

Состояния — не потоки ОС. Tokio планирует асинхронные задачи; агент хранит своё состояние и реагирует на события. Отмена текущей задачи не всегда означает завершение всей сессии. Точные варианты и переходы — в [states.rs](../../shai-core/src/agent/states/states.rs).

## Конкурентность и владение

- Arc<T> позволяет нескольким владельцам удерживать объект; не делает произвольные изменения потокобезопасными.
- Mutex<T> защищает данные на время жизни guard. Асинхронный Mutex допускает await, но удержание блокирует другие операции.
- mpsc передаёт команды и события; oneshot возвращает единичный ответ.
- CancellationToken сообщает об отмене кооперативно. Drop future не гарантирует остановку системного процесса.
- JoinHandle представляет задачу; потеря handle сама по себе не отменяет её.

Пример из session-registry-lock: клонируем Arc сессии под блокировкой реестра, затем ждём cancel без глобального guard. Тест использует poll и Ack вместо произвольной задержки. Внутренние блокировки сессии — отдельная область анализа.

## HTTP и streaming

[http.rs](../../shai-http/src/http.rs) формирует маршруты; [session/manager.rs](../../shai-http/src/session/manager.rs) управляет реестром; [streaming.rs](../../shai-http/src/streaming.rs) адаптирует события. SSE — поток событий поверх HTTP, не гарантия доставки всех событий агента. Закрытие потока, отмена запроса и завершение агента — разные действия.

## Вопросы для собеседования

Почему Box<dyn LlmProvider> подходит для выбора провайдера во время выполнения? Чем mpsc отличается от broadcast? Как проверить освобождение Mutex до await? Чем отличаются timeout, cancellation и cleanup? Подкрепите ответы конкретными функциями, а не общими определениями.
