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
# Конфигурация, локальные модели и навыки

[Оглавление](README.md) · [Auth](../configurations/auth.md) · [Agents](../configurations/agents.md) · [TUI](../configurations/tui.md)

## Настройки

По умолчанию конфигурация находится в ~/.config/shai/; XDG_CONFIG_HOME позволяет переопределить базовый каталог. Auth хранится в auth.config.json, агенты — в agents/{name}.config.json. Старые файлы без .json читаются при отсутствии новых.

Auth: providers — массив конфигураций, selected_provider — индекс активного провайдера, mcp_configs — настройки MCP. Провайдер содержит provider, env_vars, model и tool_method. Ключи и endpoint могут храниться в файле; не коммитьте реальную конфигурацию. Unix-права 0600 не эквивалентны Windows ACL.

## LM Studio

У SHAI уже есть [OpenAICompatibleProvider](../../shai-llm/src/providers/openai_compatible.rs). Новый адаптер не нужен для первого эксперимента. Запустите локальный сервер, проверьте каталог:

```powershell
(Invoke-RestMethod http://127.0.0.1:1234/v1/models).data
```

В shai auth выберите OpenAI Compatible API, URL http://127.0.0.1:1234/v1, ключ сервера или условный непустой ключ при отключённой авторизации и точный ID модели. Пример без настоящих секретов:

```json
{
  "providers": [{
    "provider": "openai_compatible",
    "env_vars": {
      "OPENAI_COMPATIBLE_BASE_URL": "http://127.0.0.1:1234/v1",
      "OPENAI_COMPATIBLE_API_KEY": "lm-studio"
    },
    "model": "replace-with-actual-model-id",
    "tool_method": "structured_output"
  }],
  "selected_provider": 0,
  "mcp_configs": {}
}
```

Если SHAI запущен в WSL2, адрес Windows-хоста зависит от режима сети; loopback не обязательно совпадает. В learn интегрирован нативный MSVC-порт; совместная валидация ещё предстоит. См. [WINDOWS.md](WINDOWS.md). Первичная загрузка конфигурации может обращаться к upstream; локальный inference не гарантирует полностью автономное приложение.

## Tool calling

| Метод | Смысл |
|---|---|
| auto | Автоматический выбор |
| function_call (fc) | Нативные tool calls |
| function_call_required (fc2) | Обязательный function calling |
| structured_output (so) | Ответ по JSON Schema с преобразованием в tool calls |

В TUI можно попробовать /tc so. Это не гарантирует совместимость TwIL-8B Verbose: адаптер заявляет возможности без проверки конкретной модели. Structured Output должен поддерживаться сервером и моделью. В непотоковом пути клиент извлекает reasoning из известных полей и блоков think; streaming требует отдельной проверки.

Проверяйте последовательно: каталог → обычный ответ → reasoning → структурированный ответ → один разрешённый инструмент → полноценная задача.

## Настройки агента

| Поле | Роль |
|---|---|
| name, description | Идентификация |
| llm_provider | Модель и tool method |
| tools.builtin / builtin_excluded | Включение и исключение инструментов |
| tools.mcp | Подключение MCP |
| tools.bash | default_timeout_secs (300), max_timeout_secs (1800) |
| system_prompt | Инструкции |
| max_tokens | Лимит ответа, не всего контекста |
| temperature | Sampling |
| compaction | Сокращение истории и результатов |
| verification | Проверки после редактирования |

Verification по умолчанию выключена. Команда с отдельным аргументом {files} выполняется для отдельных файлов, без него — один раз для языка. Ненулевой exit status становится диагностикой даже без текста. Ошибка запуска verifier логируется; отсутствие диагностики не доказывает успех. Timeout в learn убивает непосредственный процесс при drop, но не гарантирует остановку потомков.

## Контекст, Skills и MCP

AGENTS.md задаёт контекст проекта; SHAI.md — legacy-дополнение. Skills — инструкции, загружаемые по запросу; MCP — внешние инструменты и транспорты. Приоритет навыков: проектная .shai/skills/, глобальная ~/.config/shai/skills/, встроенные.

Не переводите встроенные SKILL.md, исходные промпты или AGENTS.md в учебном коммите: это инструкции модели, изменение которых может повлиять на поведение агента. См. [Skills](../skills.md).

Исходники: [config.rs](../../shai-core/src/config/config.rs), [agent.rs](../../shai-core/src/config/agent.rs), [provider.rs](../../shai-llm/src/provider.rs), [client.rs](../../shai-llm/src/client.rs), [structured output](../../shai-llm/src/tool/call_structured_output.rs).
