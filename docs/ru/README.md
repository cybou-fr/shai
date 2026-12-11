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
# SHAI: изучаем Rust на реальном AI-агенте

Цель — научиться читать, объяснять и изменять реальную систему, а не просто изучить синтаксис. Основной язык объяснений — русский; имена типов, функций и команды остаются оригинальными.

## Инженерные исправления в learn
### Вторая фаза: целостность данных и ресурсы

Четыре независимых кандидата интегрированы в учебную ветку:

| Ветка | Изменение | Статус |
|---|---|---|
| [fix/benchmark-fixture-cleanup](https://github.com/cybou-fr/shai/tree/fix/benchmark-fixture-cleanup) | Владение новым каталогом fixture и ограниченная очистка | Требуется прогон |
| [fix/edit-line-endings](https://github.com/cybou-fr/shai/tree/fix/edit-line-endings) | Сохранение LF, CRLF и окончания файла при hash-правке | Требуется прогон |
| [fix/verify-written-files](https://github.com/cybou-fr/shai/tree/fix/verify-written-files) | Write добавляет путь в очередь проверки без повторов | Требуется прогон |
| [fix/fetch-response-limit](https://github.com/cybou-fr/shai/tree/fix/fetch-response-limit) | Лимит ответа 1 МиБ, сохранение charset/BOM | Требуется прогон |

Новые изменения проверены по исходникам, но ещё не собраны и не протестированы. Исторические результаты VALIDATION.md не относятся автоматически к этим коммитам. Атомарная замена файлов отложена до анализа прав, ACL, symlink и hardlink на Linux и Windows.


После завершения первого учебного прохода в эту ветку интегрированы десять независимых исправлений от базового upstream-коммита. Русские объяснения в затронутых файлах актуализированы. Первоначальные замечания о сохранении исходной логики ниже относятся к первому документирующему проходу, а не к последующей интеграции.

| Ветка | Изменение |
|---|---|
| `fix/pty-cstring` | CString и NUL-терминатор при открытии PTY |
| `fix/pty-fd-lifecycle` | Инвалидирование дескрипторов перед close |
| `fix/empty-llm-choices` | Отклонение пустого непотокового ответа |
| `fix/session-registry-lock` | Освобождение глобального Mutex до ожидания отмены |
| `fix/anthropic-retry` | Повторное использование классификации HTTP-ошибок |
| `fix/unicode-completion` | Символьные индексы автодополнения |
| `fix/auth-backtab` | Циклическая навигация без underflow |
| `fix/verification-timeout` | Tokio kill_on_drop для дочернего процесса |
| `fix/benchmark-reporting` | Учёт ошибок harness в итогах |
| `fix/benchmark-utf8` | Безопасное сокращение UTF-8 |

По [отчёту валидации от 10 декабря 2026 года](VALIDATION.md) все десять независимых веток прошли cargo check, rustfmt и Clippy в WSL2. В отдельных ветках выполнены 53 успешных тестовых запуска (шесть исходных PTY-тестов повторялись): 47 различных тестов. В итоговой learn повторно прошли 7 PTY-тестов и 8 тестов benchmark runner; workspace test targets собраны с --no-run. Полный набор workspace-тестов не подтверждён: некоторые тесты вызывают реальные LLM. На момент этого исторического аудита нативная Windows-сборка не проходила. Затем [fix/windows-native](https://github.com/cybou-fr/shai/tree/fix/windows-native) (`8f03f01`) прошла нативную сборку MSVC, TUI, headless с loopback mock, проверку запуска HTTP listener, файловые и Bash-тесты. Эта ветка интегрирована в learn; позднейшая совместная проверка от 10 декабря описана в WINDOWS.md. См. [Windows: интеграция и проверки](WINDOWS.md). Main остаётся исходной базой OVH.

## Практические руководства

- [Запуск и CLI](CLI.md)
- [Конфигурация, LM Studio и Skills](CONFIGURATION.md)
- [Архитектура и асинхронность](ARCHITECTURE.md)
- [Исправления и тестирование](CONTRIBUTIONS.md)
- [Benchmark и методика измерений](BENCHMARKS.md)
- [Исторический отчёт валидации](VALIDATION.md)
- [Windows: интеграция и проверки](WINDOWS.md)

Далее приведён исходный маршрут из 234 уроков. Формулировки «в этом проходе тесты не запускались» и «исходная логика сохранена» в завершениях глав описывают первый, исключительно документирующий проход, а не текущую интеграцию. Для итогов после исправлений используйте VALIDATION.md.

## Как читать

1. [Cargo workspace](../../Cargo.toml).
2. [Корень shai-core](../../shai-core/src/lib.rs), [shai-llm](../../shai-llm/src/lib.rs), [shai-http](../../shai-http/src/lib.rs).
3. [Модуль агента](../../shai-core/src/agent/mod.rs).
4. [Машина состояний](../../shai-core/src/agent/states/mod.rs): [типы](../../shai-core/src/agent/states/states.rs), [инициализация](../../shai-core/src/agent/states/starting.rs), [Running](../../shai-core/src/agent/states/running.rs), [Paused](../../shai-core/src/agent/states/pause.rs), [Processing](../../shai-core/src/agent/states/processing.rs), [терминальный этап](../../shai-core/src/agent/states/terminal.rs).

Далее: протокол и события агента, цикл, разрешения, процедурный макрос, клиенты моделей, инструменты, CLI/TUI, HTTP, тесты. Порядок ориентирован на зависимости понятий, не на алфавит.

## Часть II. Связь между компонентами и шаг агента

13. [Протокол управления](../../shai-core/src/agent/protocol.rs): mpsc, oneshot, Result, тайм-ауты.
14. [События](../../shai-core/src/agent/events.rs): enum, serde, callbacks, Arc, Send/Sync, Future.
15. [Brain](../../shai-core/src/agent/brain.rs): trait, контекст, бюджет, Copy, владение.
16. [Ошибки](../../shai-core/src/agent/error.rs): thiserror, Display, From, оператор ?.
17. [Действия](../../shai-core/src/agent/actions/mod.rs): граница между выбором и исполнением.
18. [Шаг агента](../../shai-core/src/agent/actions/brain.rs): tokio::spawn, select!, отмена, обработка ответов и бюджет.
19. [Вывод событий](../../shai-core/src/agent/output/mod.rs): структура модулей вывода.

Учебная цепочка: контроллер отправляет SentCommand через mpsc → агент отвечает через oneshot → Brain принимает решение → внутреннее событие BrainResult возвращает решение в машину состояний → публичные события уведомляют интерфейс. Не путать тайм-аут ожидания ответа с отменой вычисления.

## Часть III. Ядро, сборка, разрешения и генерация кода

20. [AgentCore](../../shai-core/src/agent/agent.rs): владение, каналы, кэши, бюджет, главный цикл и диспетчеризация команд.
21. [AgentBuilder](../../shai-core/src/agent/builder.rs): Builder, внедрение зависимостей, конфигурация, MCP и OAuth.
22. [ClaimManager](../../shai-core/src/agent/claims.rs): авторизация, сравнение JSON, регулярные выражения, хранение и тесты.
23. [Процедурный макрос tool](../../shai-macros/src/lib.rs): TokenStream, AST, syn, quote, генерация traits и схем параметров.

Практика чтения: проследить SendUserInput от контроллера до Running, найти создание контекста Brain, затем определить, где регистрация инструмента отличается от выдачи разрешения. Отдельно сопоставить реализацию #[tool] с её сгенерированным интерфейсом. Наблюдения о возможных дефектах в комментариях не являются исправлениями.

## Часть IV. Инструменты и системное программирование

24. [Tool и AnyTool](../../shai-core/src/tools/types.rs): ассоциированные типы, blanket impl, trait objects, JSON, схемы.
25. [Реестр инструментов](../../shai-core/src/tools/mod.rs): фабрика, константы, повторные экспорты.
26. [Исполнение инструментов](../../shai-core/src/agent/actions/tools.rs): конкурентные задачи, кэш, разрешения, события.
27. [Модуль Bash](../../shai-core/src/tools/bash/mod.rs): организация реализации и тестов.
28. [Параметры Bash](../../shai-core/src/tools/bash/structs.rs): serde, Option, настройки тайм-аутов.
29. [Дочерние процессы](../../shai-core/src/tools/bash/bash.rs): Tokio, pipe, Mutex, UTF-8, FFI, отмена и диагностика.
30. [Тесты Bash](../../shai-core/src/tools/bash/tests.rs): временные каталоги, таймеры, метаданные, ограничение буферов.

Практика: проследить безвредный вызов от JSON до ToolResult и соответствующего события. Сопоставить типизированные параметры со сгенерированной схемой. Различать capability, фактическое разрешение и изоляцию ОС. Проверить тестами инварианты отмены и ограничения ресурсов; документационный проход не изменяет исполняемый код.

## Часть V. Файловая система: чтение, запись и журнал

31. [Структура fs](../../shai-core/src/tools/fs/mod.rs): назначение подсистем.
32. [Хеширование строк](../../shai-core/src/tools/fs/hash.rs): FNV-1a, XOR, переполнение, hex, коллизии.
33. [Журнал операций](../../shai-core/src/tools/fs/operation_log.rs): HashSet, RwLock, guards, mem::take.
34. [Модуль чтения](../../shai-core/src/tools/fs/read/mod.rs).
35. [Контракт Read](../../shai-core/src/tools/fs/read/structs.rs): Option, serde, пагинация.
36. [Чтение файлов](../../shai-core/src/tools/fs/read/read.rs): Path, BufReader, UTF-8, outline, ошибки пакета.
37. [Тесты Read](../../shai-core/src/tools/fs/read/tests.rs): временные каталоги и диапазоны.
38. [Модуль записи](../../shai-core/src/tools/fs/write/mod.rs).
39. [Контракт Write](../../shai-core/src/tools/fs/write/structs.rs): String, Vec, владение.
40. [Запись файлов](../../shai-core/src/tools/fs/write/write.rs): создание каталогов, preview, перезапись, частичный отказ.
41. [Тесты Write](../../shai-core/src/tools/fs/write/tests.rs): проверка реального содержимого.

Практика: создать временный учебный файл, прочитать несколько строк, сравнить идентификаторы строк после изменения текста, изучить записи журнала и различие между предварительным просмотром и исполнением. Отдельно проверить, что лимит отображения не равен лимиту памяти, а последовательность проверок не является транзакцией. Наблюдения об ограничениях предназначены для будущих тестов; логика исходников не изменена.

## Часть VI. Редактирование, поиск и обход каталогов

42. [Модуль Edit](../../shai-core/src/tools/fs/edit/mod.rs).
43. [Контракт правок: serde, Option и режимы](../../shai-core/src/tools/fs/edit/structs.rs).
44. [Редактор: diff, хеш-якоря, staging и запись](../../shai-core/src/tools/fs/edit/edit.rs).
45. [Тесты Edit: preview, ошибки и пакетная подготовка](../../shai-core/src/tools/fs/edit/tests.rs).
46. [Модуль Find](../../shai-core/src/tools/fs/find/mod.rs).
47. [Контракт поиска: enum и JSON](../../shai-core/src/tools/fs/find/structs.rs).
48. [Поиск: regex, обход, фильтры, контекст](../../shai-core/src/tools/fs/find/find.rs).
49. [Тесты Find: режимы, фильтры и ошибки regex](../../shai-core/src/tools/fs/find/tests.rs).
50. [Модуль Ls](../../shai-core/src/tools/fs/ls/mod.rs).
51. [Контракт обхода и метаданные](../../shai-core/src/tools/fs/ls/structs.rs).
52. [Обход дерева: рекурсия, права Unix, ограничения](../../shai-core/src/tools/fs/ls/ls.rs).
53. [Тесты Ls: глубина, лимиты и скрытые записи](../../shai-core/src/tools/fs/ls/tests.rs).

Практика: на временном дереве файлов сопоставить обычную замену и замену по хешу, проверить preview, сравнить diff с фактическим содержимым. Затем проследить regex-поиск и рекурсивное перечисление. Различать предварительную валидацию и атомарную запись, ограничения вывода и ограничения ресурсов, текстовые Unix-права и фактическую авторизацию. Наблюдения о расхождениях контракта с реализацией требуют отдельных тестов; исполняемый код сохранён.

## Часть VII. Tree-sitter, подсветка и верификация

54. [Структурный анализ: CST, AST и семантика](../../shai-core/src/tools/fs/symbol/mod.rs).
55. [Реестр языковых грамматик и запросы tags](../../shai-core/src/tools/fs/symbol/registry.rs).
56. [Извлечение символов, UTF-8 и координаты](../../shai-core/src/tools/fs/symbol/outline.rs).
57. [Реестр подсветки и lifetime](../../shai-core/src/tools/fs/symbol/highlight_registry.rs).
58. [Подсветка: Parser, QueryCursor, ANSI](../../shai-core/src/tools/highlight.rs).
59. [Проверка изменений внешними командами](../../shai-core/src/tools/fs/verification.rs).
60. [Интеграционные тесты файловых инструментов](../../shai-core/src/tools/fs/tests.rs).

Практика: сравнить полный Read с outline одного учебного Rust-файла, проследить грамматику, query и захваты, затем сопоставить байтовые координаты с номерами строк. Различать CST и семантический анализ компилятора. Изучить автоматическую проверку изменений и причины, по которым отсутствие диагностик не равно доказанному успешному запуску. Отдельно рассмотреть интеграционные тесты и границы их покрытия.

## Часть VIII. MCP, сетевые протоколы и OAuth

61. [MCP: протокол и транспорт](../../shai-core/src/tools/mcp/mod.rs).
62. [McpClient, адаптер и общее владение](../../shai-core/src/tools/mcp/mcp.rs).
63. [Конфигурация и срок действия токена](../../shai-core/src/tools/mcp/mcp_config.rs).
64. [Streamable HTTP и RPC](../../shai-core/src/tools/mcp/mcp_http.rs).
65. [SSE и поток событий](../../shai-core/src/tools/mcp/mcp_sse.rs).
66. [Stdio и дочерние процессы](../../shai-core/src/tools/mcp/mcp_stdio.rs).
67. [OAuth 2.0, PKCE, state и callback](../../shai-core/src/tools/mcp/mcp_oauth.rs).
68. [Интеграционные тесты MCP](../../shai-core/src/tools/mcp/tests.rs).

Практика: проследить, как фабрика McpConfig создаёт McpClient, как обнаруженные описания становятся AnyTool и как ответ внешнего сервера превращается в ToolResult. Сравнить три транспорта и их границы доверия. Различать RPC-успех, успех удалённой операции, локальное разрешение агента и OAuth-авторизацию. Для OAuth изучить роли, authorization code, PKCE, state, loopback callback и сроки действия токена. Отдельно проверить, что интеграционный тест с ранним return не подтверждает успешность соединения. Исполняемый код не изменён.

## Часть IX. HTTP, состояние задач и долговременная память

69. [Fetch: назначение сетевого инструмента](../../shai-core/src/tools/fetch/mod.rs).
70. [HTTP-параметры и методы](../../shai-core/src/tools/fetch/structs.rs).
71. [HTTP-клиент, ответы и границы доверия](../../shai-core/src/tools/fetch/fetch.rs).
72. [Тесты Fetch](../../shai-core/src/tools/fetch/tests.rs).
73. [Frontmatter и строковый парсер](../../shai-core/src/tools/frontmatter.rs).
74. [Todo: рабочий список](../../shai-core/src/tools/todo/mod.rs).
75. [TodoStorage, RwLock и статусы](../../shai-core/src/tools/todo/structs.rs).
76. [TodoRead/Write, From, UUID и замена списка](../../shai-core/src/tools/todo/todo.rs).
77. [Тесты общего состояния](../../shai-core/src/tools/todo/tests.rs).
78. [Долговременная память: структура модуля](../../shai-core/src/tools/memory/mod.rs).
79. [MemoryScope, enum и Display](../../shai-core/src/tools/memory/structs.rs).
80. [Файловый индекс, нормализация, контекст и атомарная замена](../../shai-core/src/tools/memory/memory.rs).
81. [Тесты памяти, RAII и переменные окружения](../../shai-core/src/tools/memory/tests.rs).

Практика: сравнить сетевой запрос с вызовом MCP, изучить преобразование HTTP-статуса в ToolResult; проследить, как общий TodoStorage хранит рабочий план, а MEMORY.md сохраняет факты между сессиями. Различать лимит контекста, размер файла и токены модели; рассмотреть область доверия для текста, попадающего в промпт. Следующие главы разберут Skills и обнаружение промптов. Наблюдения об ограничениях предназначены для будущих тестов; исполняемый код сохранён.

## Часть X. Skills, промпты и интеграция с LLM

82. [Пользовательские промпты: назначение](../../shai-core/src/tools/prompts/mod.rs).
83. [Обнаружение промптов, приоритеты и сохранение выбора](../../shai-core/src/tools/prompts/discovery.rs).
84. [Skills и двухступенчатая загрузка контекста](../../shai-core/src/tools/skills/mod.rs).
85. [Встроенные ресурсы: include_str!, static lifetime](../../shai-core/src/tools/skills/builtin.rs).
86. [Обнаружение и объединение навыков](../../shai-core/src/tools/skills/discovery.rs).
87. [Загрузка SKILL.md, схема и ToolResult](../../shai-core/src/tools/skills/skill_tool.rs).
88. [Интеграционные тесты с LLM и tool calling](../../shai-core/src/tools/tests_llm.rs).

Практика: создать учебный Markdown-документ с name и description, проследить его обнаружение и загрузку. Сопоставить каталог навыков с полной инструкцией, разобрать приоритет project > global > built-in, сравнить include_str! и чтение файла во время выполнения. Затем проследить запрос к модели со схемой инструмента и отличить выбор tool call от его реального исполнения. Первый учебный проход каталога shai-core/src/tools/ завершён. Исполняемый код сохранён; тесты не запускались.

## Часть XI. CoderBrain и формирование системного контекста

89. [Runners: стратегии и тестовая инфраструктура](../../shai-core/src/runners/mod.rs).
90. [Coder: структура модуля](../../shai-core/src/runners/coder/mod.rs).
91. [CoderBrain: контекст, бюджет и следующее решение](../../shai-core/src/runners/coder/coder.rs).
92. [Окружение, Git и платформенные команды](../../shai-core/src/runners/coder/env.rs).
93. [Системный промпт, шаблоны, память и Plan Mode](../../shai-core/src/runners/coder/prompt.rs).
94. [Интеграционные тесты CoderBrain и агента](../../shai-core/src/runners/coder/tests.rs).

Практика: проследить один вызов Brain::next_step от ThinkerContext до ThinkerDecision. Разделить базовый кэш промпта и динамические дополнения; сопоставить мягкий бюджет с технической проверкой лимита вызовов, решение модели — с исполнением инструментов. Изучить источники окружения и проектного контекста, ограничения сокращения AGENTS.md, а также изоляцию интеграционных тестов. Все исходные строки промптов и исполняемый код сохранены.

## Часть XII. Compacter и управление размером контекста

95. [Compacter: локальное сжатие контекста с потерями](../../shai-core/src/runners/compacter/mod.rs).
96. [ANSI, Unicode и Peekable](../../shai-core/src/runners/compacter/ansi.rs).
97. [Специализированное сжатие логов Cargo, pytest и поиска](../../shai-core/src/runners/compacter/bash_aware.rs).
98. [Общий алгоритм: дедупликация, head/tail и бюджет диагностики](../../shai-core/src/runners/compacter/generic.rs).
99. [Конвейер сокращения результата инструмента](../../shai-core/src/runners/compacter/compact.rs).
100. [История агента: progressive, greedy и сохранение tool_call_id](../../shai-core/src/runners/compacter/trace.rs).

Практика: сравнить исходный лог с результатом каждого прохода; рассчитать бюджет начала, конца и сохранённых ошибок; проверить различие байтов UTF-8, символов и токенов. Проследить старые Tool-сообщения через progressive и priority-based compaction, сохраняя tool_call_id. Отдельно проанализировать сценарий, когда последние 100 сообщений уже превышают лимит. Сжатие с потерями не гарантирует сохранение смысла или достижение контекстного окна. Исполняемый код сохранён; тесты не запускались.

## Часть XIII. Специализированные LLM runners

101. [CliFixer: специализированное предложение исправления](../../shai-core/src/runners/clifixer/mod.rs).
102. [Structured output, JSON Schema и десериализация](../../shai-core/src/runners/clifixer/fix.rs).
103. [Промпт исправления команды и окружение](../../shai-core/src/runners/clifixer/prompt.rs).
104. [Gerund: короткий статус интерфейса](../../shai-core/src/runners/gerund/mod.rs).
105. [Минимальный запрос к LLM и роли сообщений](../../shai-core/src/runners/gerund/gerund.rs).
106. [Prompt engineering для микрокопии](../../shai-core/src/runners/gerund/prompt.rs).
107. [Тестирование генеративного формата](../../shai-core/src/runners/gerund/tests.rs).
108. [Searcher: исследователь кода](../../shai-core/src/runners/searcher/mod.rs).
109. [SearcherBrain: агентный цикл и ограничения инструментов](../../shai-core/src/runners/searcher/searcher.rs).
110. [Промпт исследователя, ссылки и Git](../../shai-core/src/runners/searcher/prompt.rs).
111. [Интеграционные тесты анализа кода](../../shai-core/src/runners/searcher/tests.rs).

Практика: сравнить CliFixer с CoderBrain и SearcherBrain; отделить структурированный ответ от проверки безопасности команды. Изучить Gerund как генерацию UX-текста, а не реальный статус исполнения. Сопоставить ограничения Searcher с фактическим toolbox и сравнить производственную фабрику с тестовой. Все 23 Rust-файла каталога shai-core/src/runners/ прошли первый учебный проход. Исходные промпты, тестовые fixture и исполняемая логика сохранены. Тесты и запросы к LLM не выполнялись.

## Часть XIV. Универсальный клиент LLM и транспорт

112. [Cargo.toml: зависимости LLM-библиотеки](../../shai-llm/Cargo.toml).
113. [LlmProvider: интерфейс и Stream](../../shai-llm/src/provider.rs).
114. [Ошибки, Retry-After и контекстное окно](../../shai-llm/src/error.rs).
115. [Логи запросов и конфиденциальность](../../shai-llm/src/logging.rs).
116. [Архитектура адаптеров провайдеров](../../shai-llm/src/providers/mod.rs).
117. [Совместимый каталог моделей и JSON](../../shai-llm/src/providers/models.rs).
118. [LlmClient: фабрика, retry, нормализация](../../shai-llm/src/client.rs).
119. [ChatClient: HTTP, JSON hooks и SSE](../../shai-llm/src/chat.rs).

Практика: проследить выбор провайдера от конфигурации до Box<dyn LlmProvider>, различать полный ответ и Stream<Item = Result<...>>, сравнить внешний retry и ошибки отдельных SSE-фрагментов. Рассчитать задержки backoff, разобрать Retry-After, нормализацию JSON и диагностику переполнения контекста. Отдельно изучить конфиденциальность логов и отличие синтетических сообщений от реальных разрешений пользователя. Настройки Cargo, исполняемая логика и исходные строки сохранены. Сборка и тесты не запускались.

## Часть XV. OpenAI-совместимые провайдеры

120. [OpenAIProvider: адаптер SDK](../../shai-llm/src/providers/openai.rs).
121. [OpenAI-compatible: конфигурация endpoint](../../shai-llm/src/providers/openai_compatible.rs).
122. [OVHcloud: адаптация лимита генерации](../../shai-llm/src/providers/ovhcloud.rs).
123. [Ollama: локальная модель, авторизация и mock-тесты](../../shai-llm/src/providers/ollama.rs).
124. [Mistral: JSON hooks и каталог возможностей](../../shai-llm/src/providers/mistral.rs).
125. [OpenRouter: структура адаптера агрегатора](../../shai-llm/src/providers/openrouter/mod.rs).
126. [DTO OpenRouter: цены, контекст и преобразование](../../shai-llm/src/providers/openrouter/api.rs).
127. [OpenRouterProvider: нативный каталог и общий chat](../../shai-llm/src/providers/openrouter/openrouter.rs).

Практика: сравнить конструкторы и переменные окружения, общий SDK и ChatClient с JSON hooks; проследить преобразование max_completion_tokens и tool_choice, отличить каталог моделей от фактических возможностей. Проверить, какие метаданные теряются при переходе от нативного DTO к Model. Отдельно изучить ошибки потока, доверенность endpoint и различие между mock-тестом и реальным запуском модели. Все исходные адреса, настройки и исполняемая логика сохранены. Сборка, тесты и обращения к провайдерам не выполнялись.

## Часть XVI. Anthropic и тестирование провайдеров

128. [Anthropic: структура нативного адаптера](../../shai-llm/src/providers/anthropic/mod.rs).
129. [Типизированные события SSE и delta](../../shai-llm/src/providers/anthropic/api.rs).
130. [Messages API: конвертация запросов, ответов и потоков](../../shai-llm/src/providers/anthropic/anthropic.rs).
131. [Локальные тесты преобразования формата](../../shai-llm/src/providers/anthropic/tests.rs).
132. [Общие тесты провайдеров, macro_rules! и contract testing](../../shai-llm/src/providers/tests.rs).

Практика: проследить преобразование System/User/Assistant/Tool в Messages API, затем text/tool_use обратно в общий ответ. Нарисовать состояние SSE-парсера для события, разделённого между двумя сетевыми блоками; отличить partial_json от полного объекта аргументов. Сравнить mock, диагностический и реальный интеграционный тест, рассчитать число функций, созданных макросом. Каталог shai-llm/src/providers/ полностью прошёл первый учебный проход. Исходная логика, настройки и тестовые данные сохранены. Сборка и тесты не запускались.

## Часть XVII. Function Calling и Structured Output

133. [Function Calling: структура подсистемы](../../shai-llm/src/tool/mod.rs).
134. [ToolDescription, ToolBox и стратегии](../../shai-llm/src/tool/tool.rs).
135. [Диспетчеризация и fallback](../../shai-llm/src/tool/call.rs).
136. [Нативный Function Calling Auto](../../shai-llm/src/tool/call_fc_auto.rs).
137. [Function Calling Required и no_op](../../shai-llm/src/tool/call_fc_required.rs).
138. [Structured Output: JSON Schema и нормализация](../../shai-llm/src/tool/call_structured_output.rs).
139. [Тестирование структурированного вывода](../../shai-llm/src/tool/test_so.rs).

Практика: проследить один запрос через три стратегии; различать ToolCallMethod::Auto и tool_choice=Auto, составить JSON Schema двух учебных инструментов и объяснить oneOf, const и required. Проверить перенос параметров, обработку no_op и соответствие фактического запроса подготовленной истории. Разделить выбор инструмента моделью, валидацию параметров, авторизацию и исполнение. Все семь Rust-файлов shai-llm/src/tool/ прошли первый учебный проход. Исходная логика сохранена. Сборка и тесты не запускались.

## Часть XVIII. Практикум shai-llm

140. [Практикум: порядок изучения и Cargo examples](../../shai-llm/src/examples/mod.rs).
141. [Первый запрос, async main и владение](../../shai-llm/src/examples/basic_query.rs).
142. [История диалога и повторная передача контекста](../../shai-llm/src/examples/query_with_history.rs).
143. [Потоковый ответ и вывод в терминал](../../shai-llm/src/examples/streaming_query.rs).
144. [Function Calling: локальный mock и обратная связь](../../shai-llm/src/examples/function_calling.rs).
145. [Потоковые tool calls: фрагменты, ограничения и сборка](../../shai-llm/src/examples/function_calling_streaming.rs).

Практика: проследить перемещения String и Vec между двумя запросами, разобрать Stream<Item = Result<...>>, сравнить текстовые delta с частями JSON-аргументов. Объяснить, почему фрагменты tool calls нужно объединять по индексам и проверять до исполнения. Сопоставить учебный mock погоды с реальным исполнительным циклом и различать успешное завершение main и полный ответ модели. Все 34 Rust-файла и Cargo.toml библиотеки shai-llm прошли первый учебный проход. Исходный код и тестовые данные сохранены. Сборка, тесты и обращения к LLM не выполнялись.

## Часть XIX. Конфигурация, диагностика и сохранение сессий

146. [Cargo.toml: зависимости ядра и целевые платформы](../../shai-core/Cargo.toml).
147. [Три уровня конфигурации](../../shai-core/src/config/mod.rs).
148. [ShaiConfig: профили провайдеров и окружение](../../shai-core/src/config/config.rs).
149. [AgentConfig: defaults, инструменты и проверки](../../shai-core/src/config/agent.rs).
150. [TuiConfig: битовые маски и миграция](../../shai-core/src/config/tui.rs).
151. [Tracing: события, spans и ротация](../../shai-core/src/logging.rs).
152. [Session: структура файлового хранилища](../../shai-core/src/session/mod.rs).
153. [SessionPersist: JSON, валидация путей и запись](../../shai-core/src/session/persist.rs).

Практика: сравнить отсутствующий объект и пустой объект JSON при serde(default), проследить приоритет нового и legacy-файла, вычислить битовую маску сочетания клавиш. Различать trace, tracing events и логи ошибок LLM. Проследить save/load сессии, объяснить разницу между лексической проверкой пути, авторизацией, атомарностью rename и долговечностью данных. Проверить область действия TOML-таблицы целевых зависимостей. Исходная логика, лицензии и настройки сохранены. Сборка и тесты не запускались.

## Часть XX. Вывод агента, тестирование и измерения

154. [FileEventLogger: файловые события и диагностика](../../shai-core/src/agent/output/log.rs).
155. [PrettyFormatter: Markdown, ANSI и представление результатов](../../shai-core/src/agent/output/pretty.rs).
156. [StdoutEventManager: адаптер вывода](../../shai-core/src/agent/output/stdout.rs).
157. [Интеграционные тесты AgentCore с тестовым Brain](../../shai-core/src/agent/tests.rs).
158. [Benchmark Runner: процессы и агрегация](../../shai-core/examples/benchmark_runner.rs).
159. [Measurement Harness: метрики, fixture и проверка](../../shai-core/examples/measurement_harness.rs).
160. [OAuth-практикум: конфиденциальность токена](../../shai-core/examples/oauth_test.rs).

Практика: отделить события от их терминального представления, сравнить stderr и stdout, проследить тестовый Brain и cancellation через controller. Рассчитать cache_hit_rate и compaction_ratio по синтетическим данным, отличать неуспешную верификацию от отсутствующего отчёта и определить границы измеряемого интервала. Разобрать риски исполняемых benchmark-сценариев и вывода OAuth-токена. Все Rust-файлы и Cargo.toml shai-core прошли первый учебный проход. Исходная логика сохранена. Сборка, тесты, benchmark и OAuth не запускались.

## Часть XXI. HTTP-сервер, SSE и жизненный цикл сессий

161. [Cargo.toml: зависимости HTTP-сервера](../../shai-http/Cargo.toml).
162. [Axum: Router, TCP и middleware](../../shai-http/src/http.rs).
163. [HTTP-ошибки и JSON extractor](../../shai-http/src/error.rs).
164. [SSE: broadcast, unfold и завершение потока](../../shai-http/src/streaming.rs).
165. [Семейства серверных API](../../shai-http/src/apis/mod.rs).
166. [Границы серверных сессий](../../shai-http/src/session/mod.rs).
167. [SessionManager: реестр, лимиты и гонки](../../shai-http/src/session/manager.rs).
168. [AgentSession: guard запроса и подписка](../../shai-http/src/session/session.rs).
169. [RequestLifecycle: RAII и асинхронная очистка](../../shai-http/src/session/lifecycle.rs).
170. [Серверные логи и ANSI](../../shai-http/src/session/logger.rs).

Практика: проследить HTTP-запрос от Router до AgentSession, объяснить разницу между Arc и Mutex, OwnedMutexGuard и клонированием контроллера. Нарисовать состояние unfold, проверить фактическую семантику stop_on_pause, сравнить завершение SSE и завершение агента. Разобрать гонки восстановления, ограничения реестра, CORS и аутентификацию, прикладной sudo и сохранение истории ephemeral-сессии. Все изменения только учебные; сервер, сборка и тесты не запускались.

## Часть XXII. Серверные API и преобразование протоколов

171. [OpenAI-совместимый сервер: два протокола](../../shai-http/src/apis/openai/mod.rs).
172. [Chat Completions: модули](../../shai-http/src/apis/openai/completion/mod.rs).
173. [Chat Completions: история, SSE и полный ответ](../../shai-http/src/apis/openai/completion/handler.rs).
174. [Chat Completion chunks и завершение потока](../../shai-http/src/apis/openai/completion/formatter.rs).
175. [Simple API: архитектура](../../shai-http/src/apis/simple/mod.rs).
176. [Simple API: DTO и Serde](../../shai-http/src/apis/simple/types.rs).
177. [Simple API: сессии и восстановление истории](../../shai-http/src/apis/simple/handler.rs).
178. [SimpleFormatter: события и преобразование аргументов](../../shai-http/src/apis/simple/formatter.rs).
179. [Responses API: архитектура](../../shai-http/src/apis/openai/response/mod.rs).
180. [Responses API: типы событий и input](../../shai-http/src/apis/openai/response/types.rs).
181. [Responses API: POST, GET и cancel](../../shai-http/src/apis/openai/response/handler.rs).
182. [ResponseFormatter: output items и состояние](../../shai-http/src/apis/openai/response/formatter.rs).

Практика: сравнить Chat Completions, Simple API и Responses по входным DTO, идентификаторам, потоковым событиям и терминальным состояниям. Проследить утрату типов аргументов при переходе к HashMap<String,String>, различить поле JSON type и SSE event, проверить обработку Paused и первый AgentEvent. Разделить отражённые параметры запроса, реальную конфигурацию агента и синтетические usage. Изучить ограничения store, GET и cancel. Все 22 Rust-файла и Cargo.toml shai-http прошли первый учебный проход. Исходная логика сохранена. Сборка, тесты и сервер не запускались.

## Часть XXIII. CLI, headless-режим и импорт инструкций

183. [Cargo.toml: исполняемый пакет и терминальный стек](../../shai-cli/Cargo.toml).
184. [main.rs: Clap, режимы CLI и точка входа](../../shai-cli/src/main.rs).
185. [Импорт инструкций в AGENTS.md](../../shai-cli/src/import.rs).
186. [Headless: структура модулей](../../shai-cli/src/headless/mod.rs).
187. [AppHeadless: запуск агента и выходные данные](../../shai-cli/src/headless/app.rs).
188. [ToolConfig: выбор инструментов и parsing](../../shai-cli/src/headless/tools.rs).

Практика: проследить выбор ветки Cli::parse для подкоманды, --prompt, piped stdin и TUI; различить compile-time cfg и runtime выбор. Объяснить приоритет --tools/--remove, разницу между полным набором и allowlist, между stdout/stderr и exit code. Разобрать конфигурацию из сети, импорт инструкций, raw mode и подтверждение предложенной команды. Исходная логика сохранена. Сборка, тесты, сеть и команды не запускались.

## Часть XXIV. Unix IPC, PTY и shell-интеграция

189. [FC: архитектура локальной истории](../../shai-cli/src/fc/mod.rs).
190. [MessagePack и framing UnixStream](../../shai-cli/src/fc/protocol.rs).
191. [Синхронный IPC-клиент](../../shai-cli/src/fc/client.rs).
192. [Ring Buffer и собственный Serde](../../shai-cli/src/fc/history.rs).
193. [UnixListener, конкуренция и статистика](../../shai-cli/src/fc/server.rs).
194. [Тестирование локального IPC](../../shai-cli/src/fc/tests.rs).
195. [Shell: архитектура PTY](../../shai-cli/src/shell/mod.rs).
196. [Termios, ioctl и RAII](../../shai-cli/src/shell/terminal.rs).
197. [PTY, fork/exec, FFI и владение дескрипторами](../../shai-cli/src/shell/pty.rs).
198. [Shell hooks, обнаружение и история](../../shai-cli/src/shell/rc.rs).

Практика: нарисовать frame с четырёхбайтовой длиной little-endian, проследить вытеснение кольцевого буфера и различать отсутствие exit code и успех. Сопоставить RawFd и OwnedFd, String и CString, Drop и асинхронную/потоковую очистку. Проследить master/slave, fork/exec, termios и SIGWINCH. Проверить границы доверия локального сокета и shell hooks. Все десять Rust-файлов fc и shell прошли первый учебный проход. Исходное поведение сохранено; сборка, тесты, shell и IPC не запускались.

## Часть XXV. Архитектура TUI, Event Loop и локальное состояние

199. [TUI: карта терминального интерфейса](../../shai-cli/src/tui/mod.rs).
200. [App: Event Loop, lifecycle и каналы](../../shai-cli/src/tui/app.rs).
201. [AgentMeta: строки и заимствование](../../shai-cli/src/tui/agent_meta.rs).
202. [AgentState: локальная проекция событий](../../shai-cli/src/tui/agent_state.rs).
203. [UiState: состояния и модальные окна](../../shai-cli/src/tui/ui_state.rs).
204. [AgentHandler: общий trait](../../shai-cli/src/tui/handler.rs).
205. [Modal: generic alternate screen](../../shai-cli/src/tui/modal.rs).
206. [McpManager: снимок статусов](../../shai-cli/src/tui/mcp_manager.rs).
207. [SessionManager: ID и последний ответ](../../shai-cli/src/tui/session_manager.rs).
208. [TokenCounter: usage и переполнение](../../shai-cli/src/tui/token_counter.rs).
209. [ToolTracker: корреляция и Instant](../../shai-cli/src/tui/tool_tracker.rs).
210. [PermissionManager: FIFO](../../shai-cli/src/tui/perm_manager.rs).
211. [RenderManager: форматирование и sticky scroll](../../shai-cli/src/tui/renderer.rs).
212. [ConversationHistory: ANSI, scrollback и wrap](../../shai-cli/src/tui/history.rs).

Практика: проследить tokio::select! между вводом, AgentEvent и таймером; объяснить Option::take, владение EventStream и работу вложенного экрана. Различать trace, scrollback и локальные проекции, FIFO разрешений и реальную авторизацию. Проверить корреляцию инструментов, потерю broadcast-событий и расчёт прокрутки при wrap. Исходная логика сохранена. Сборка, TUI и тесты не запускались.

## Часть XXVI. Ввод, автодополнение и управление агентом

213. [InputArea: редактор, Enter и история](../../shai-cli/src/tui/input.rs).
214. [Shortcuts: макросы и нормализация клавиш](../../shai-cli/src/tui/shortcuts.rs).
215. [Автодополнение файлов и команд](../../shai-cli/src/tui/suggestion.rs).
216. [HelpArea: справка из реестра](../../shai-cli/src/tui/helper.rs).
217. [CommandRegistry: slash-команды и оркестрация](../../shai-cli/src/tui/command.rs).
218. [Key handler: режимы, разрешения и layout](../../shai-cli/src/tui/key_handler.rs).

Практика: проследить KeyEvent -> UserAction -> AgentController, объяснить отложенный Enter, приоритет модальных окон и циклическую навигацию. Сравнить байтовые индексы rfind/len с Unicode char и шириной терминальных ячеек. Разобрать macro_rules! для getters и два enum клавиш. Проверить согласованность Plan/Manual/Auto, идентификаторов разрешений и восстановления сессий; различать уведомление UI и подтверждённое состояние ядра. Исходная логика сохранена. Сборка, TUI и тесты не запускались.

## Часть XXVII. Визуальные компоненты Ratatui и окна выбора

219. [Theme: RGB, ANSI и интерполяция](../../shai-cli/src/tui/theme.rs).
220. [StatusBar: метрики, throttle и компоновка](../../shai-cli/src/tui/statusbar.rs).
221. [Viewer: переносы строк и прокрутка](../../shai-cli/src/tui/viewer.rs).
222. [AgentPicker: профили и видимое окно](../../shai-cli/src/tui/agent_picker.rs).
223. [SessionPicker: snapshot и идентификаторы](../../shai-cli/src/tui/session_picker.rs).
224. [PromptPicker: множественный выбор и ListState](../../shai-cli/src/tui/prompt_picker.rs).

Практика: вычислить индекс RGB в ANSI-кубе 6×6×6, объяснить интерполяцию и отличие char от ширины ячейки. Рассчитать spacer status bar, границы логической и экранной прокрутки. Проследить выбранный индекс и offset видимого окна, сравнить стабильное имя агента с индексом snapshot сессий. Разобрать множественный выбор prompts и жизненный цикл ListState. Исходная логика и лицензионные заголовки сохранены. Сборка, TUI и тесты не запускались.

## Часть XXVIII. Разрешения и конфигурация LLM-провайдеров

225. [PermissionWidget: подтверждение, Cell и прокрутка](../../shai-cli/src/tui/perm.rs).
226. [Полноэкранный диалог разрешений](../../shai-cli/src/tui/perm_alt_screen.rs).
227. [Auth TUI: модули и геометрия ошибки](../../shai-cli/src/tui/auth/mod.rs).
228. [AppAuth: конечный автомат конфигурации](../../shai-cli/src/tui/auth/auth.rs).
229. [ModalProviders: каталог адаптеров](../../shai-cli/src/tui/auth/config_providers.rs).
230. [ModalEnvs: секреты, fetch и cancellation](../../shai-cli/src/tui/auth/config_env.rs).
231. [ModalModel: фильтрация и выбор модели](../../shai-cli/src/tui/auth/config_model.rs).
232. [ModalConfig: безопасные метки и сохранение](../../shai-cli/src/tui/auth/config_list.rs).

Практика: различить Allow, AllowAlways и Deny; проследить Cell и геометрию горизонтальной прокрутки. Нарисовать AuthState и переходы Back/Next/Done, объяснить mem::replace, JoinHandle и две ошибки Result. Проверить Shift+Tab при нулевом индексе, различие маскирования и хранения секрета, безопасное представление URL и несогласованность env/save. Все 227 Rust-файлов исходного снимка прошли первый учебный проход. Сборка, тесты, TUI и внешние API не запускались.

## Часть XXIX. Процедурные макросы и установка

233. [Cargo.toml: компиляция процедурных макросов](../../shai-macros/Cargo.toml).
234. [install.sh: установка бинарника и доверие supply chain](../../install.sh).

Практика: объяснить различие host/target при компиляции proc-macro, проследить преобразование TokenStream -> AST -> TokenStream. Разобрать shell quoting, subshell, коды возврата, проверку HTTP и безопасное владение временным файлом. Установщик не запускать для изучения: он скачивает upstream-бинарник и изменяет PATH. Первый учебный проход по всей исходной инвентаризации завершён.

## Модель мышления

Состояние отвечает на вопрос «на каком этапе агент?», событие — «что произошло?», обработчик — «что сделать в ответ?». Например, Starting + AgentInitialized приводит к Running, если последнее сообщение пользовательское, иначе к Paused. Running + ThinkingStart инициирует следующий шаг. Processing + ToolsCompleted возвращает к Running или Paused в зависимости от отказа. Это лишь изученные переходы, а не полная схема агента.

## Правила документирования

- Объяснять назначение каждого файла, его место в архитектуре, входы, выходы, зависимости, владение и ошибки.
- Разбирать даже базовый Rust: use, mod, pub, impl, enum, match, ссылки, Option, Result, async/await, traits и макросы; при необходимости добавлять локальные комментарии.
- Отделять факты из кода от предположений. Не обещать безопасность только по названию функции.
- Не менять исполняемый код в документационных коммитах, не удалять оригинальные пояснения и лицензию.
- Проверять исходники и сборку; не помечать непроверенные файлы как готовые.
- Отметка [x] означает первый содержательный учебный проход, а не окончательную проверку компилятором. Дополнительный разбор может понадобиться.

## Покрытие

Снимок исходного дерева: `ba31c76b072fd41d6eb519d8a2b73395c197f25b`. Rust: 227; учебный проход Rust: 227. Все 234 позиции исходной инвентаризации отмечены: 227 Rust-файлов, 6 Cargo.toml и install.sh. Это покрытие первого учебного прохода, не подтверждение rustdoc или полного анализа безопасности. Сборка и регрессионные проверки позднее выполнялись в отдельном проходе; см. [VALIDATION.md](VALIDATION.md).

- [x] [`Cargo.toml`](../../Cargo.toml)
- [x] [`install.sh`](../../install.sh)
- [x] [`shai-cli/Cargo.toml`](../../shai-cli/Cargo.toml)
- [x] [`shai-cli/src/fc/client.rs`](../../shai-cli/src/fc/client.rs)
- [x] [`shai-cli/src/fc/history.rs`](../../shai-cli/src/fc/history.rs)
- [x] [`shai-cli/src/fc/mod.rs`](../../shai-cli/src/fc/mod.rs)
- [x] [`shai-cli/src/fc/protocol.rs`](../../shai-cli/src/fc/protocol.rs)
- [x] [`shai-cli/src/fc/server.rs`](../../shai-cli/src/fc/server.rs)
- [x] [`shai-cli/src/fc/tests.rs`](../../shai-cli/src/fc/tests.rs)
- [x] [`shai-cli/src/headless/app.rs`](../../shai-cli/src/headless/app.rs)
- [x] [`shai-cli/src/headless/mod.rs`](../../shai-cli/src/headless/mod.rs)
- [x] [`shai-cli/src/headless/tools.rs`](../../shai-cli/src/headless/tools.rs)
- [x] [`shai-cli/src/import.rs`](../../shai-cli/src/import.rs)
- [x] [`shai-cli/src/main.rs`](../../shai-cli/src/main.rs)
- [x] [`shai-cli/src/shell/mod.rs`](../../shai-cli/src/shell/mod.rs)
- [x] [`shai-cli/src/shell/pty.rs`](../../shai-cli/src/shell/pty.rs)
- [x] [`shai-cli/src/shell/rc.rs`](../../shai-cli/src/shell/rc.rs)
- [x] [`shai-cli/src/shell/terminal.rs`](../../shai-cli/src/shell/terminal.rs)
- [x] [`shai-cli/src/tui/agent_meta.rs`](../../shai-cli/src/tui/agent_meta.rs)
- [x] [`shai-cli/src/tui/agent_picker.rs`](../../shai-cli/src/tui/agent_picker.rs)
- [x] [`shai-cli/src/tui/agent_state.rs`](../../shai-cli/src/tui/agent_state.rs)
- [x] [`shai-cli/src/tui/app.rs`](../../shai-cli/src/tui/app.rs)
- [x] [`shai-cli/src/tui/auth/auth.rs`](../../shai-cli/src/tui/auth/auth.rs)
- [x] [`shai-cli/src/tui/auth/config_env.rs`](../../shai-cli/src/tui/auth/config_env.rs)
- [x] [`shai-cli/src/tui/auth/config_list.rs`](../../shai-cli/src/tui/auth/config_list.rs)
- [x] [`shai-cli/src/tui/auth/config_model.rs`](../../shai-cli/src/tui/auth/config_model.rs)
- [x] [`shai-cli/src/tui/auth/config_providers.rs`](../../shai-cli/src/tui/auth/config_providers.rs)
- [x] [`shai-cli/src/tui/auth/mod.rs`](../../shai-cli/src/tui/auth/mod.rs)
- [x] [`shai-cli/src/tui/command.rs`](../../shai-cli/src/tui/command.rs)
- [x] [`shai-cli/src/tui/handler.rs`](../../shai-cli/src/tui/handler.rs)
- [x] [`shai-cli/src/tui/helper.rs`](../../shai-cli/src/tui/helper.rs)
- [x] [`shai-cli/src/tui/history.rs`](../../shai-cli/src/tui/history.rs)
- [x] [`shai-cli/src/tui/input.rs`](../../shai-cli/src/tui/input.rs)
- [x] [`shai-cli/src/tui/key_handler.rs`](../../shai-cli/src/tui/key_handler.rs)
- [x] [`shai-cli/src/tui/mcp_manager.rs`](../../shai-cli/src/tui/mcp_manager.rs)
- [x] [`shai-cli/src/tui/mod.rs`](../../shai-cli/src/tui/mod.rs)
- [x] [`shai-cli/src/tui/modal.rs`](../../shai-cli/src/tui/modal.rs)
- [x] [`shai-cli/src/tui/perm.rs`](../../shai-cli/src/tui/perm.rs)
- [x] [`shai-cli/src/tui/perm_alt_screen.rs`](../../shai-cli/src/tui/perm_alt_screen.rs)
- [x] [`shai-cli/src/tui/perm_manager.rs`](../../shai-cli/src/tui/perm_manager.rs)
- [x] [`shai-cli/src/tui/prompt_picker.rs`](../../shai-cli/src/tui/prompt_picker.rs)
- [x] [`shai-cli/src/tui/renderer.rs`](../../shai-cli/src/tui/renderer.rs)
- [x] [`shai-cli/src/tui/session_manager.rs`](../../shai-cli/src/tui/session_manager.rs)
- [x] [`shai-cli/src/tui/session_picker.rs`](../../shai-cli/src/tui/session_picker.rs)
- [x] [`shai-cli/src/tui/shortcuts.rs`](../../shai-cli/src/tui/shortcuts.rs)
- [x] [`shai-cli/src/tui/statusbar.rs`](../../shai-cli/src/tui/statusbar.rs)
- [x] [`shai-cli/src/tui/suggestion.rs`](../../shai-cli/src/tui/suggestion.rs)
- [x] [`shai-cli/src/tui/theme.rs`](../../shai-cli/src/tui/theme.rs)
- [x] [`shai-cli/src/tui/token_counter.rs`](../../shai-cli/src/tui/token_counter.rs)
- [x] [`shai-cli/src/tui/tool_tracker.rs`](../../shai-cli/src/tui/tool_tracker.rs)
- [x] [`shai-cli/src/tui/ui_state.rs`](../../shai-cli/src/tui/ui_state.rs)
- [x] [`shai-cli/src/tui/viewer.rs`](../../shai-cli/src/tui/viewer.rs)
- [x] [`shai-core/Cargo.toml`](../../shai-core/Cargo.toml)
- [x] [`shai-core/examples/benchmark_runner.rs`](../../shai-core/examples/benchmark_runner.rs)
- [x] [`shai-core/examples/measurement_harness.rs`](../../shai-core/examples/measurement_harness.rs)
- [x] [`shai-core/examples/oauth_test.rs`](../../shai-core/examples/oauth_test.rs)
- [x] [`shai-core/src/agent/actions/brain.rs`](../../shai-core/src/agent/actions/brain.rs)
- [x] [`shai-core/src/agent/actions/mod.rs`](../../shai-core/src/agent/actions/mod.rs)
- [x] [`shai-core/src/agent/actions/tools.rs`](../../shai-core/src/agent/actions/tools.rs)
- [x] [`shai-core/src/agent/agent.rs`](../../shai-core/src/agent/agent.rs)
- [x] [`shai-core/src/agent/brain.rs`](../../shai-core/src/agent/brain.rs)
- [x] [`shai-core/src/agent/builder.rs`](../../shai-core/src/agent/builder.rs)
- [x] [`shai-core/src/agent/claims.rs`](../../shai-core/src/agent/claims.rs)
- [x] [`shai-core/src/agent/error.rs`](../../shai-core/src/agent/error.rs)
- [x] [`shai-core/src/agent/events.rs`](../../shai-core/src/agent/events.rs)
- [x] [`shai-core/src/agent/mod.rs`](../../shai-core/src/agent/mod.rs)
- [x] [`shai-core/src/agent/output/log.rs`](../../shai-core/src/agent/output/log.rs)
- [x] [`shai-core/src/agent/output/mod.rs`](../../shai-core/src/agent/output/mod.rs)
- [x] [`shai-core/src/agent/output/pretty.rs`](../../shai-core/src/agent/output/pretty.rs)
- [x] [`shai-core/src/agent/output/stdout.rs`](../../shai-core/src/agent/output/stdout.rs)
- [x] [`shai-core/src/agent/protocol.rs`](../../shai-core/src/agent/protocol.rs)
- [x] [`shai-core/src/agent/states/mod.rs`](../../shai-core/src/agent/states/mod.rs)
- [x] [`shai-core/src/agent/states/pause.rs`](../../shai-core/src/agent/states/pause.rs)
- [x] [`shai-core/src/agent/states/processing.rs`](../../shai-core/src/agent/states/processing.rs)
- [x] [`shai-core/src/agent/states/running.rs`](../../shai-core/src/agent/states/running.rs)
- [x] [`shai-core/src/agent/states/starting.rs`](../../shai-core/src/agent/states/starting.rs)
- [x] [`shai-core/src/agent/states/states.rs`](../../shai-core/src/agent/states/states.rs)
- [x] [`shai-core/src/agent/states/terminal.rs`](../../shai-core/src/agent/states/terminal.rs)
- [x] [`shai-core/src/agent/tests.rs`](../../shai-core/src/agent/tests.rs)
- [x] [`shai-core/src/config/agent.rs`](../../shai-core/src/config/agent.rs)
- [x] [`shai-core/src/config/config.rs`](../../shai-core/src/config/config.rs)
- [x] [`shai-core/src/config/mod.rs`](../../shai-core/src/config/mod.rs)
- [x] [`shai-core/src/config/tui.rs`](../../shai-core/src/config/tui.rs)
- [x] [`shai-core/src/lib.rs`](../../shai-core/src/lib.rs)
- [x] [`shai-core/src/logging.rs`](../../shai-core/src/logging.rs)
- [x] [`shai-core/src/runners/clifixer/fix.rs`](../../shai-core/src/runners/clifixer/fix.rs)
- [x] [`shai-core/src/runners/clifixer/mod.rs`](../../shai-core/src/runners/clifixer/mod.rs)
- [x] [`shai-core/src/runners/clifixer/prompt.rs`](../../shai-core/src/runners/clifixer/prompt.rs)
- [x] [`shai-core/src/runners/coder/coder.rs`](../../shai-core/src/runners/coder/coder.rs)
- [x] [`shai-core/src/runners/coder/env.rs`](../../shai-core/src/runners/coder/env.rs)
- [x] [`shai-core/src/runners/coder/mod.rs`](../../shai-core/src/runners/coder/mod.rs)
- [x] [`shai-core/src/runners/coder/prompt.rs`](../../shai-core/src/runners/coder/prompt.rs)
- [x] [`shai-core/src/runners/coder/tests.rs`](../../shai-core/src/runners/coder/tests.rs)
- [x] [`shai-core/src/runners/compacter/ansi.rs`](../../shai-core/src/runners/compacter/ansi.rs)
- [x] [`shai-core/src/runners/compacter/bash_aware.rs`](../../shai-core/src/runners/compacter/bash_aware.rs)
- [x] [`shai-core/src/runners/compacter/compact.rs`](../../shai-core/src/runners/compacter/compact.rs)
- [x] [`shai-core/src/runners/compacter/generic.rs`](../../shai-core/src/runners/compacter/generic.rs)
- [x] [`shai-core/src/runners/compacter/mod.rs`](../../shai-core/src/runners/compacter/mod.rs)
- [x] [`shai-core/src/runners/compacter/trace.rs`](../../shai-core/src/runners/compacter/trace.rs)
- [x] [`shai-core/src/runners/gerund/gerund.rs`](../../shai-core/src/runners/gerund/gerund.rs)
- [x] [`shai-core/src/runners/gerund/mod.rs`](../../shai-core/src/runners/gerund/mod.rs)
- [x] [`shai-core/src/runners/gerund/prompt.rs`](../../shai-core/src/runners/gerund/prompt.rs)
- [x] [`shai-core/src/runners/gerund/tests.rs`](../../shai-core/src/runners/gerund/tests.rs)
- [x] [`shai-core/src/runners/mod.rs`](../../shai-core/src/runners/mod.rs)
- [x] [`shai-core/src/runners/searcher/mod.rs`](../../shai-core/src/runners/searcher/mod.rs)
- [x] [`shai-core/src/runners/searcher/prompt.rs`](../../shai-core/src/runners/searcher/prompt.rs)
- [x] [`shai-core/src/runners/searcher/searcher.rs`](../../shai-core/src/runners/searcher/searcher.rs)
- [x] [`shai-core/src/runners/searcher/tests.rs`](../../shai-core/src/runners/searcher/tests.rs)
- [x] [`shai-core/src/session/mod.rs`](../../shai-core/src/session/mod.rs)
- [x] [`shai-core/src/session/persist.rs`](../../shai-core/src/session/persist.rs)
- [x] [`shai-core/src/tools/bash/bash.rs`](../../shai-core/src/tools/bash/bash.rs)
- [x] [`shai-core/src/tools/bash/mod.rs`](../../shai-core/src/tools/bash/mod.rs)
- [x] [`shai-core/src/tools/bash/structs.rs`](../../shai-core/src/tools/bash/structs.rs)
- [x] [`shai-core/src/tools/bash/tests.rs`](../../shai-core/src/tools/bash/tests.rs)
- [x] [`shai-core/src/tools/fetch/fetch.rs`](../../shai-core/src/tools/fetch/fetch.rs)
- [x] [`shai-core/src/tools/fetch/mod.rs`](../../shai-core/src/tools/fetch/mod.rs)
- [x] [`shai-core/src/tools/fetch/structs.rs`](../../shai-core/src/tools/fetch/structs.rs)
- [x] [`shai-core/src/tools/fetch/tests.rs`](../../shai-core/src/tools/fetch/tests.rs)
- [x] [`shai-core/src/tools/frontmatter.rs`](../../shai-core/src/tools/frontmatter.rs)
- [x] [`shai-core/src/tools/fs/edit/edit.rs`](../../shai-core/src/tools/fs/edit/edit.rs)
- [x] [`shai-core/src/tools/fs/edit/mod.rs`](../../shai-core/src/tools/fs/edit/mod.rs)
- [x] [`shai-core/src/tools/fs/edit/structs.rs`](../../shai-core/src/tools/fs/edit/structs.rs)
- [x] [`shai-core/src/tools/fs/edit/tests.rs`](../../shai-core/src/tools/fs/edit/tests.rs)
- [x] [`shai-core/src/tools/fs/find/find.rs`](../../shai-core/src/tools/fs/find/find.rs)
- [x] [`shai-core/src/tools/fs/find/mod.rs`](../../shai-core/src/tools/fs/find/mod.rs)
- [x] [`shai-core/src/tools/fs/find/structs.rs`](../../shai-core/src/tools/fs/find/structs.rs)
- [x] [`shai-core/src/tools/fs/find/tests.rs`](../../shai-core/src/tools/fs/find/tests.rs)
- [x] [`shai-core/src/tools/fs/hash.rs`](../../shai-core/src/tools/fs/hash.rs)
- [x] [`shai-core/src/tools/fs/ls/ls.rs`](../../shai-core/src/tools/fs/ls/ls.rs)
- [x] [`shai-core/src/tools/fs/ls/mod.rs`](../../shai-core/src/tools/fs/ls/mod.rs)
- [x] [`shai-core/src/tools/fs/ls/structs.rs`](../../shai-core/src/tools/fs/ls/structs.rs)
- [x] [`shai-core/src/tools/fs/ls/tests.rs`](../../shai-core/src/tools/fs/ls/tests.rs)
- [x] [`shai-core/src/tools/fs/mod.rs`](../../shai-core/src/tools/fs/mod.rs)
- [x] [`shai-core/src/tools/fs/operation_log.rs`](../../shai-core/src/tools/fs/operation_log.rs)
- [x] [`shai-core/src/tools/fs/read/mod.rs`](../../shai-core/src/tools/fs/read/mod.rs)
- [x] [`shai-core/src/tools/fs/read/read.rs`](../../shai-core/src/tools/fs/read/read.rs)
- [x] [`shai-core/src/tools/fs/read/structs.rs`](../../shai-core/src/tools/fs/read/structs.rs)
- [x] [`shai-core/src/tools/fs/read/tests.rs`](../../shai-core/src/tools/fs/read/tests.rs)
- [x] [`shai-core/src/tools/fs/symbol/highlight_registry.rs`](../../shai-core/src/tools/fs/symbol/highlight_registry.rs)
- [x] [`shai-core/src/tools/fs/symbol/mod.rs`](../../shai-core/src/tools/fs/symbol/mod.rs)
- [x] [`shai-core/src/tools/fs/symbol/outline.rs`](../../shai-core/src/tools/fs/symbol/outline.rs)
- [x] [`shai-core/src/tools/fs/symbol/registry.rs`](../../shai-core/src/tools/fs/symbol/registry.rs)
- [x] [`shai-core/src/tools/fs/tests.rs`](../../shai-core/src/tools/fs/tests.rs)
- [x] [`shai-core/src/tools/fs/verification.rs`](../../shai-core/src/tools/fs/verification.rs)
- [x] [`shai-core/src/tools/fs/write/mod.rs`](../../shai-core/src/tools/fs/write/mod.rs)
- [x] [`shai-core/src/tools/fs/write/structs.rs`](../../shai-core/src/tools/fs/write/structs.rs)
- [x] [`shai-core/src/tools/fs/write/tests.rs`](../../shai-core/src/tools/fs/write/tests.rs)
- [x] [`shai-core/src/tools/fs/write/write.rs`](../../shai-core/src/tools/fs/write/write.rs)
- [x] [`shai-core/src/tools/highlight.rs`](../../shai-core/src/tools/highlight.rs)
- [x] [`shai-core/src/tools/mcp/mcp.rs`](../../shai-core/src/tools/mcp/mcp.rs)
- [x] [`shai-core/src/tools/mcp/mcp_config.rs`](../../shai-core/src/tools/mcp/mcp_config.rs)
- [x] [`shai-core/src/tools/mcp/mcp_http.rs`](../../shai-core/src/tools/mcp/mcp_http.rs)
- [x] [`shai-core/src/tools/mcp/mcp_oauth.rs`](../../shai-core/src/tools/mcp/mcp_oauth.rs)
- [x] [`shai-core/src/tools/mcp/mcp_sse.rs`](../../shai-core/src/tools/mcp/mcp_sse.rs)
- [x] [`shai-core/src/tools/mcp/mcp_stdio.rs`](../../shai-core/src/tools/mcp/mcp_stdio.rs)
- [x] [`shai-core/src/tools/mcp/mod.rs`](../../shai-core/src/tools/mcp/mod.rs)
- [x] [`shai-core/src/tools/mcp/tests.rs`](../../shai-core/src/tools/mcp/tests.rs)
- [x] [`shai-core/src/tools/memory/memory.rs`](../../shai-core/src/tools/memory/memory.rs)
- [x] [`shai-core/src/tools/memory/mod.rs`](../../shai-core/src/tools/memory/mod.rs)
- [x] [`shai-core/src/tools/memory/structs.rs`](../../shai-core/src/tools/memory/structs.rs)
- [x] [`shai-core/src/tools/memory/tests.rs`](../../shai-core/src/tools/memory/tests.rs)
- [x] [`shai-core/src/tools/mod.rs`](../../shai-core/src/tools/mod.rs)
- [x] [`shai-core/src/tools/prompts/discovery.rs`](../../shai-core/src/tools/prompts/discovery.rs)
- [x] [`shai-core/src/tools/prompts/mod.rs`](../../shai-core/src/tools/prompts/mod.rs)
- [x] [`shai-core/src/tools/skills/builtin.rs`](../../shai-core/src/tools/skills/builtin.rs)
- [x] [`shai-core/src/tools/skills/discovery.rs`](../../shai-core/src/tools/skills/discovery.rs)
- [x] [`shai-core/src/tools/skills/mod.rs`](../../shai-core/src/tools/skills/mod.rs)
- [x] [`shai-core/src/tools/skills/skill_tool.rs`](../../shai-core/src/tools/skills/skill_tool.rs)
- [x] [`shai-core/src/tools/tests_llm.rs`](../../shai-core/src/tools/tests_llm.rs)
- [x] [`shai-core/src/tools/todo/mod.rs`](../../shai-core/src/tools/todo/mod.rs)
- [x] [`shai-core/src/tools/todo/structs.rs`](../../shai-core/src/tools/todo/structs.rs)
- [x] [`shai-core/src/tools/todo/tests.rs`](../../shai-core/src/tools/todo/tests.rs)
- [x] [`shai-core/src/tools/todo/todo.rs`](../../shai-core/src/tools/todo/todo.rs)
- [x] [`shai-core/src/tools/types.rs`](../../shai-core/src/tools/types.rs)
- [x] [`shai-http/Cargo.toml`](../../shai-http/Cargo.toml)
- [x] [`shai-http/src/apis/mod.rs`](../../shai-http/src/apis/mod.rs)
- [x] [`shai-http/src/apis/openai/completion/formatter.rs`](../../shai-http/src/apis/openai/completion/formatter.rs)
- [x] [`shai-http/src/apis/openai/completion/handler.rs`](../../shai-http/src/apis/openai/completion/handler.rs)
- [x] [`shai-http/src/apis/openai/completion/mod.rs`](../../shai-http/src/apis/openai/completion/mod.rs)
- [x] [`shai-http/src/apis/openai/mod.rs`](../../shai-http/src/apis/openai/mod.rs)
- [x] [`shai-http/src/apis/openai/response/formatter.rs`](../../shai-http/src/apis/openai/response/formatter.rs)
- [x] [`shai-http/src/apis/openai/response/handler.rs`](../../shai-http/src/apis/openai/response/handler.rs)
- [x] [`shai-http/src/apis/openai/response/mod.rs`](../../shai-http/src/apis/openai/response/mod.rs)
- [x] [`shai-http/src/apis/openai/response/types.rs`](../../shai-http/src/apis/openai/response/types.rs)
- [x] [`shai-http/src/apis/simple/formatter.rs`](../../shai-http/src/apis/simple/formatter.rs)
- [x] [`shai-http/src/apis/simple/handler.rs`](../../shai-http/src/apis/simple/handler.rs)
- [x] [`shai-http/src/apis/simple/mod.rs`](../../shai-http/src/apis/simple/mod.rs)
- [x] [`shai-http/src/apis/simple/types.rs`](../../shai-http/src/apis/simple/types.rs)
- [x] [`shai-http/src/error.rs`](../../shai-http/src/error.rs)
- [x] [`shai-http/src/http.rs`](../../shai-http/src/http.rs)
- [x] [`shai-http/src/lib.rs`](../../shai-http/src/lib.rs)
- [x] [`shai-http/src/session/lifecycle.rs`](../../shai-http/src/session/lifecycle.rs)
- [x] [`shai-http/src/session/logger.rs`](../../shai-http/src/session/logger.rs)
- [x] [`shai-http/src/session/manager.rs`](../../shai-http/src/session/manager.rs)
- [x] [`shai-http/src/session/mod.rs`](../../shai-http/src/session/mod.rs)
- [x] [`shai-http/src/session/session.rs`](../../shai-http/src/session/session.rs)
- [x] [`shai-http/src/streaming.rs`](../../shai-http/src/streaming.rs)
- [x] [`shai-llm/Cargo.toml`](../../shai-llm/Cargo.toml)
- [x] [`shai-llm/src/chat.rs`](../../shai-llm/src/chat.rs)
- [x] [`shai-llm/src/client.rs`](../../shai-llm/src/client.rs)
- [x] [`shai-llm/src/error.rs`](../../shai-llm/src/error.rs)
- [x] [`shai-llm/src/examples/basic_query.rs`](../../shai-llm/src/examples/basic_query.rs)
- [x] [`shai-llm/src/examples/function_calling.rs`](../../shai-llm/src/examples/function_calling.rs)
- [x] [`shai-llm/src/examples/function_calling_streaming.rs`](../../shai-llm/src/examples/function_calling_streaming.rs)
- [x] [`shai-llm/src/examples/mod.rs`](../../shai-llm/src/examples/mod.rs)
- [x] [`shai-llm/src/examples/query_with_history.rs`](../../shai-llm/src/examples/query_with_history.rs)
- [x] [`shai-llm/src/examples/streaming_query.rs`](../../shai-llm/src/examples/streaming_query.rs)
- [x] [`shai-llm/src/lib.rs`](../../shai-llm/src/lib.rs)
- [x] [`shai-llm/src/logging.rs`](../../shai-llm/src/logging.rs)
- [x] [`shai-llm/src/provider.rs`](../../shai-llm/src/provider.rs)
- [x] [`shai-llm/src/providers/anthropic/anthropic.rs`](../../shai-llm/src/providers/anthropic/anthropic.rs)
- [x] [`shai-llm/src/providers/anthropic/api.rs`](../../shai-llm/src/providers/anthropic/api.rs)
- [x] [`shai-llm/src/providers/anthropic/mod.rs`](../../shai-llm/src/providers/anthropic/mod.rs)
- [x] [`shai-llm/src/providers/anthropic/tests.rs`](../../shai-llm/src/providers/anthropic/tests.rs)
- [x] [`shai-llm/src/providers/mistral.rs`](../../shai-llm/src/providers/mistral.rs)
- [x] [`shai-llm/src/providers/mod.rs`](../../shai-llm/src/providers/mod.rs)
- [x] [`shai-llm/src/providers/models.rs`](../../shai-llm/src/providers/models.rs)
- [x] [`shai-llm/src/providers/ollama.rs`](../../shai-llm/src/providers/ollama.rs)
- [x] [`shai-llm/src/providers/openai.rs`](../../shai-llm/src/providers/openai.rs)
- [x] [`shai-llm/src/providers/openai_compatible.rs`](../../shai-llm/src/providers/openai_compatible.rs)
- [x] [`shai-llm/src/providers/openrouter/api.rs`](../../shai-llm/src/providers/openrouter/api.rs)
- [x] [`shai-llm/src/providers/openrouter/mod.rs`](../../shai-llm/src/providers/openrouter/mod.rs)
- [x] [`shai-llm/src/providers/openrouter/openrouter.rs`](../../shai-llm/src/providers/openrouter/openrouter.rs)
- [x] [`shai-llm/src/providers/ovhcloud.rs`](../../shai-llm/src/providers/ovhcloud.rs)
- [x] [`shai-llm/src/providers/tests.rs`](../../shai-llm/src/providers/tests.rs)
- [x] [`shai-llm/src/tool/call.rs`](../../shai-llm/src/tool/call.rs)
- [x] [`shai-llm/src/tool/call_fc_auto.rs`](../../shai-llm/src/tool/call_fc_auto.rs)
- [x] [`shai-llm/src/tool/call_fc_required.rs`](../../shai-llm/src/tool/call_fc_required.rs)
- [x] [`shai-llm/src/tool/call_structured_output.rs`](../../shai-llm/src/tool/call_structured_output.rs)
- [x] [`shai-llm/src/tool/mod.rs`](../../shai-llm/src/tool/mod.rs)
- [x] [`shai-llm/src/tool/test_so.rs`](../../shai-llm/src/tool/test_so.rs)
- [x] [`shai-llm/src/tool/tool.rs`](../../shai-llm/src/tool/tool.rs)
- [x] [`shai-macros/Cargo.toml`](../../shai-macros/Cargo.toml)
- [x] [`shai-macros/src/lib.rs`](../../shai-macros/src/lib.rs)
