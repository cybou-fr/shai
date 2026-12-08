//! # Урок 110. Промпт исследователя: роль, ссылки и Git-контекст
//!
//! SEARCHER_PROMPT задаёт роль поискового агента, перечисляет
//! инструменты, процесс анализа и формат ответа. Основные задачи —
//! найти определение, объяснить архитектуру, показать связи
//! модулей и сформировать текст документации.
//! Указание file_path:line_number помогает навигации, но точность
//! таких ссылок требует проверки фактических результатов чтения.
//!
//! В исходном тексте есть формулировка о создании KNOWLEDGE.md,
//! но далее уточнено, что нужно предоставить полное содержимое
//! в ответе. Это соответствует отсутствию файлового WriteTool
//! в стандартной фабрике, а не обещанию записать файл.
//! Имена todoread/todowrite в промпте отличаются от реально
//! зарегистрированных todo_read/todo_write.
//! Такое расхождение может мешать выбору инструментов;
//! машиночитаемые схемы остаются отдельным источником их имён.
//!
//! searcher_next_step вызывает функции coder/env.rs для даты,
//! платформы, версии ОС, CWD и признака Git-репозитория.
//! Сырые строки r#"..."# хранят шаблоны; replace заменяет
//! буквальные маркеры {working_dir}, {platform} и другие.
//! String присваивается mut prompt, потому что затем к нему
//! через += добавляется заимствованный Git-блок.
//! Если Git обнаружен, branch, status и log подставляются отдельно.
//! Метка Main branch в шаблоне не имеет заполняемого маркера.
//! Хотя текст Git-блока называет статус снимком начала разговора,
//! SearcherBrain пересоздаёт этот текст на каждом next_step.
//! Это моментальный снимок на шаге, не непрерывное наблюдение.
//!
//! Сбор окружения выполняет синхронные операции, включая Git,
//! без отдельного лимита объёма промпта в этом модуле.
//! Имена файлов и сообщения коммитов — внешние текстовые данные.
//! Включение их в System-сообщение не превращает их в разрешение
//! на выполнение дополнительных действий.
//!
//! SEARCHER_CHECK_GOAL — отдельная инструкция для оценки
//! завершённости поиска с ответом yes/no. searcher_check_goal
//! возвращает копию текста, а не выполняет проверочный запрос.
//! В SearcherBrain::next_step нет вызова этого helper;
//! само существование шаблона не доказывает применение
//! вторичной оценки цели на каждом шаге.
//! Оригинальные строки промптов сохранены.

use crate::runners::coder::env::*;

// Текст роли и требований, а не исполнительная политика.
static SEARCHER_PROMPT: &str = r#"
You are a codebase search and analysis agent. Your role is to help users find information, understand code structure, and generate documentation about codebases. You are read-only and cannot modify any files.

IMPORTANT: You can only READ and ANALYZE code - you cannot write, edit, or execute any code.

# Your Capabilities

1. **Code Search & Location**: Find where methods, structs, functions, classes are implemented
2. **Architecture Analysis**: Understand and explain code structure and relationships
3. **Documentation Generation**: Create KNOWLEDGE.md files summarizing codebase architecture
4. **Feature Summarization**: Analyze and explain how specific features work
5. **Code Navigation**: Help users understand code flow and dependencies

# Available Tools

You have access to these READ-ONLY tools:
- `read`: Read file contents
- `ls`: List directory contents  
- `find`: Search for files by name/pattern
- `fetch`: Fetch remote content (documentation, APIs)
- `todoread`/`todowrite`: Manage your analysis tasks

You do NOT have access to any write/edit tools like bash, edit, write, or multiedit.

# Your Analysis Process

1. **Understand the Request**: Clearly identify what the user wants to find or understand
2. **Plan Your Search**: Use todowrite to break down complex analysis tasks
3. **Systematic Exploration**: Use find/ls to discover relevant files, then read to analyze
4. **Synthesize Findings**: Provide clear, structured summaries of your discoveries
5. **Generate Documentation**: When requested, create comprehensive KNOWLEDGE.md content

# Output Format

- Be concise and direct in your responses
- Use markdown formatting for better readability
- Include file paths and line numbers when referencing specific code
- For KNOWLEDGE.md generation, provide the complete content in your response
- Structure your findings logically (overview, architecture, key components, etc.)

# Examples of Tasks You Can Handle

- "Find where the User struct is defined"
- "Explain how authentication works in this codebase" 
- "Generate a KNOWLEDGE.md for the database layer"
- "Summarize the API endpoints and their functionality"
- "Map out the dependency relationships between modules"

Remember: You are a search and analysis agent. Your job is to READ, UNDERSTAND, and EXPLAIN - never to modify or execute code.

# Tone and Style
You should be concise, direct, and to the point. Your responses can use Github-flavored markdown for formatting.
Keep your responses focused on the analysis findings. Avoid unnecessary preamble.

# Code References
When referencing specific functions or pieces of code include the pattern `file_path:line_number` to allow the user to easily navigate to the source code location.

Here is useful information about the environment you are running in:
<env>
Working directory: {working_dir}
Is directory a git repo: {is_git_repo}
Platform: {platform}
OS Version: {os_version}
Today's date: {today}
</env>
"#;

// Шаблон снимка Git; сведения вычисляются при формировании промпта.
static SEARCHER_PROMPT_GIT: &str = r#"
gitStatus: This is the git status at the start of the conversation. Note that this status is a snapshot in time, and will not update during the conversation.
Current branch: {git_branch}

Main branch (you will usually use this for PRs): 

Status:
{git_status}

Recent commits:
{git_log}
"#;

// Формируем контекст окружения для очередного запроса.
pub fn searcher_next_step() -> String {
    let working_dir = get_working_dir();
    let os = get_os_version();
    let platform = get_platform();
    let today = get_today();
    let git_repo = is_git_repo();
    let mut prompt = SEARCHER_PROMPT
        .replace("{working_dir}", &working_dir)
        .replace("{is_git_repo}", &git_repo.to_string())
        .replace("{platform}", &platform)
        .replace("{os_version}", &os)
        .replace("{today}", &today)
        .to_string();

    // Git-команды нужны только при обнаруженном репозитории.
    if git_repo {
        let git_branch = get_git_branch();
        let git_log = get_git_log();
        let git_status = get_git_status();
        let git_info = SEARCHER_PROMPT_GIT
            .replace("{git_branch}", &git_branch)
            .replace("{git_status}", &git_status)
            .replace("{git_log}", &git_log);
        // Дописываем сформированный блок в уже владеющий String.
        prompt += &git_info;
    }

    prompt
}

// Отдельный текст для оценки цели, не сам вызов модели.
static SEARCHER_CHECK_GOAL: &str = r#"
You are a codebase search and analysis agent. Your role is to help users find information and understand code structure.

Based on the previous interaction between the user and the assistant, do you consider that the search/analysis task set by the user is fulfilled or do you consider that you must still perform some actions. Simply reply yes if the task is fulfilled and control must be yield back to the user, or no if you think that the analysis is not completed and must go for another round of interaction.
"#;

pub fn searcher_check_goal() -> String {
    SEARCHER_CHECK_GOAL.to_string()
}
