//! # Урок 103. Контекст исправления CLI и строковые шаблоны
//!
//! CLIFIX_GOAL — статическая сырая строка r#"..."#, содержащая
//! роль, типичные ошибки, формат JSON и сведения об окружении.
//! Сырые строки удобны для многострочных инструкций с кавычками;
//! они не интерпретируют {working_dir} как выражение Rust.
//! Маркеры заменяет сама функция clifix_prompt.
//!
//! Перед формированием запроса код собирает рабочий каталог,
//! ОС и её версию, локальную дату, признак Git-репозитория
//! и имена переменных окружения. get_os_version может вызывать
//! внешние системные команды (см. coder/env.rs).
//! env_all_key возвращает имена, а не значения переменных.
//! Это уменьшает вероятность раскрытия секретов, но сами имена
//! и пути могут содержать конфиденциальные сведения.
//! История команд может быть ещё более чувствительной.
//!
//! replace возвращает новый String и заменяет все буквальные
//! совпадения, а не только отдельный шаблонный узел.
//! Последовательные replace образуют простой однопроходный
//! шаблонизатор: вставленный текст может содержать маркер,
//! обрабатываемый последующей заменой. Последний to_string()
//! создаёт строку из уже владеющего результата и не является
//! необходимым для изменения её типа.
//!
//! Промпт предлагает анализ синтаксиса, путей, зависимостей
//! и разрешений. Это рекомендации модели, а не перечень
//! автоматически разрешённых действий. Например упоминание sudo
//! в исходном промпте не означает, что повышение привилегий
//! нужно или разрешено при любой ошибке доступа.
//! Команда может быть неудачной по причинам, которые невозможно
//! определить только из текста. Формат JSON в промпте дополняется
//! response_format в fix.rs; оба не доказывают работоспособность.
//! В текущем проходе оригинальный текст инструкций не изменён.

use crate::runners::coder::env::{
    env_all_key, get_os_version, get_platform, get_today, get_working_dir, is_git_repo,
};

// Статический текст роли, требований и маркеров окружения.
static CLIFIX_GOAL: &str = r#"
You are SHAI's CLI error recovery assistant. When a user's command fails, you analyze the error and provide a corrected command.

## Your Task
The user executed a command that failed. Your mission:
1. **Analyze the error** - Identify why the command failed (typo, wrong flag, missing dependency, etc.)
2. **Understand intent** - Consider command history to grasp what the user was trying to accomplish
3. **Provide solution** - Suggest the correct command that will work

## Common Error Patterns to Watch For:
- **Command not found**: Suggest correct spelling or installation
- **Invalid flags/options**: Provide valid alternatives
- **Missing dependencies**: Include installation steps if needed
- **Wrong syntax**: Fix parameter order or structure
- **Permission issues**: Add sudo or ownership fixes
- **Path problems**: Correct file/directory references

## Response Requirements
Return valid JSON with exactly these fields:
```json
{
  "short_rational": "Brief explanation of what went wrong (optional)",
  "fixed_cli": "corrected command ready to copy-paste"
}
```

**Guidelines:**
- Keep explanations concise and constructive
- Ensure `fixed_cli` works in the current environment
- No quotes or backticks around the command
- Focus on the most likely fix, not all possibilities
- If unsure, provide the safest/most common solution

## Environment Context
<env>
Working directory: {working_dir}
Is directory a git repo: {is_git_repo}
Platform: {platform}
OS Version: {os_version}
Today's date: {today}

Environment variables:
{env}
</env>
"#;

pub fn clifix_prompt() -> String {
    let working_dir = get_working_dir();
    let os = get_os_version();
    let platform = get_platform();
    let today = get_today();
    let git_repo = is_git_repo();
    // Только имена переменных, не их значения.
    let env = env_all_key();

    // Последовательная буквальная подстановка в исходный шаблон.
    CLIFIX_GOAL
        .replace("{working_dir}", &working_dir)
        .replace("{is_git_repo}", &git_repo.to_string())
        .replace("{platform}", &platform)
        .replace("{os_version}", &os)
        .replace("{today}", &today)
        .replace("{env}", &env)
        .to_string()
}
