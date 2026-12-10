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
# SHAI: запуск и командная строка

[Оглавление](README.md) · [Оригинальный CLI Reference](../cli-reference.md) · [Конфигурация](CONFIGURATION.md)

## Сборка учебной ветки

Workspace состоит из пяти пакетов; исполняемый пакет называется `shai`, а его каталог — `shai-cli`. Для учебной работы под Linux/WSL2:

```bash
git switch learn
cargo check --workspace --locked
cargo build --release -p shai --locked
./target/release/shai --help
```

Нативная сборка Windows снимка learn не проходит из-за проблем Cargo и OpenSSL (см. [VALIDATION.md](VALIDATION.md)). Отдельная экспериментальная [fix/windows-native](https://github.com/cybou-fr/shai/tree/fix/windows-native) развивается независимо. Установщик upstream скачивает готовый бинарник и не предназначен для проверки текущего исходного дерева.

## Режимы работы

| Команда | Назначение |
|---|---|
| `shai` | Интерактивный TUI |
| `shai auth` | Настройка провайдера и модели |
| `shai -a myagent` | Выбор именованного агента |
| `shai agent` | Диалог выбора агента |
| `shai session` | Диалог восстановления сессии |
| `shai session <id>` | Восстановление по идентификатору |
| `shai --latest` | Последняя сессия |
| `shai list agent` | Список агентов |
| `shai list session` | Список сессий |
| `shai list skills` | Список навыков |
| `shai -p "…"` | Headless: запрос без TUI |
| `shai -i` | Ввод из pipe с последующим TUI |
| `shai --list-tools` | Список инструментов |
| `shai serve --port 3000` | HTTP API, loopback по умолчанию |
| `shai on/off/status` | Unix PTY-интеграция; не Windows |

Параметры --tools и --remove изменяют набор инструментов, но не создают песочницу. --trace выводит историю headless-сессии; она может содержать конфиденциальный контекст.

## TUI

| Команда | Действие |
|---|---|
| /auth | Смена провайдера |
| /agent | Смена агента |
| /tc auto, /tc fc, /tc fc2, /tc so | Стратегия вызова инструментов |
| /temp 0.3 | Температура |
| /restore, /latest | Восстановление |
| /tokens, /tools, /skills, /mcp | Просмотр состояния |
| /theme, /regenerate, /exit | Интерфейс, повтор, выход |

Стандартные клавиши: Ctrl+T — тема, Ctrl+C — выход, Esc — отмена задачи, Ctrl+R — повтор ответа, Ctrl+O — сессии, Ctrl+P — промпты, Shift+Tab — смена режима агента. Полный список и схему настроек см. [TUI](../configurations/tui.md).

## Диагностика

Разделяйте компиляцию, конфигурацию провайдера, HTTP-соединение, JSON/SSE, выбор инструмента, разрешение и выполнение. Успешный ответ модели не означает, что инструмент был выполнен. Не открывайте сервер наружу без проверки аутентификации и изоляции.

Точки чтения: [main.rs](../../shai-cli/src/main.rs), [headless/app.rs](../../shai-cli/src/headless/app.rs), [tui/app.rs](../../shai-cli/src/tui/app.rs), [command.rs](../../shai-cli/src/tui/command.rs).
