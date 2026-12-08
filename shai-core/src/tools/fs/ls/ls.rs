//! # Урок 52. Обход каталогов, рекурсия и Unix-права
//!
//! LsTool — unit-like struct без полей. Self в new создаёт это значение.
//! Он не хранит конфигурацию между вызовами. get_file_info получает
//! &Path и вызывает fs::metadata, который следует символической ссылке.
//! metadata.len() даёт размер объекта в байтах; для каталога это
//! не суммарный размер его содержимого. modified().ok() превращает
//! Result времени в Option и отбрасывает причину ошибки.
//!
//! ## Отображение прав и размера
//!
//! #[cfg(unix)] и #[cfg(not(unix))] выбирают разные реализации при сборке.
//! PermissionsExt добавляет Unix-метод mode(). Префикс 0o задаёт
//! восьмеричную систему: маски 0o400, 0o200, 0o100 соответствуют
//! чтению, записи и выполнению владельцем. Следующие три бита
//! относятся к группе, последние — к остальным. mode & mask
//! выделяет биты, != 0 проверяет их наличие. char хранит Unicode scalar,
//! например 'r' или '-'. Итоговая строка не отображает ACL,
//! особые биты и все типы объектов; на не-Unix используется только
//! readonly, а не реальная модель ACL Windows. Это представление,
//! не проверка фактического права на конкретную операцию.
//!
//! format_size делит на степени 1024 и форматирует f64 с одним
//! знаком после точки. K/M/G здесь соответствуют двоичному масштабу.
//! Размер — информационное поле, а не ограничение чтения.
//!
//! ## Рекурсивный обход
//!
//! list_directory принимает &mut u32 общего счётчика; рекурсивные
//! вызовы изменяют одно значение. Начальная глубина равна 0,
//! при переходе в подкаталог увеличивается на 1. max_depth ограничивает
//! углубление; max_files ограничивает число добавленных записей,
//! включая каталоги. unwrap_or(200) делает None фактическим лимитом
//! 200, несмотря на описание unlimited.
//!
//! read_dir возвращает итератор Result<DirEntry>; collect::<Result<Vec<_>, _>>()
//! собирает все записи текущего каталога или возвращает ошибку.
//! sort_by_key сортирует их по имени. Обход в глубину происходит
//! сразу после добавления записи каталога. Скрытыми считаются имена
//! с начальной точкой. Ошибки метаданных и рекурсивного обхода
//! пропускаются, поэтому итог не обязательно полон.
//! Поскольку metadata следует ссылкам, рекурсия требует отдельной
//! проверки циклов и границ дерева; явного множества посещённых
//! каталогов здесь нет. Лимит результата не ограничивает память
//! на полный список записей одного каталога.
//!
//! ## Форматирование и результат
//!
//! format_output принимает &[FileInfo], то есть заимствованный срез.
//! long_format показывает права, размер, время и имя.
//! duration_since(UNIX_EPOCH) преобразует SystemTime в длительность;
//! DateTime::from_timestamp создаёт время UTC. None становится unknown;
//! при невозможном преобразовании timestamp используется Utc::now.
//! Короткий формат показывает только имена с '/' у каталогов,
//! а не полные пути: в рекурсивном выводе одинаковые имена неоднозначны.
//! Признак truncated вычисляется по достижению лимита, а не по
//! подтверждённому наличию дополнительных записей; для None он false.
//! execute добавляет JSON-метаданные и возвращает ToolResult.
//! Файловый I/O синхронный, несмотря на async-контракт.
//! Пограничные случаи стоит проверять независимо от текстового описания.

use super::structs::{FileInfo, LsToolParams};
use crate::tools::{tool, ToolResult};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

// Unit-like struct: тип без собственных полей.
pub struct LsTool;

impl Default for LsTool {
    fn default() -> Self {
        Self::new()
    }
}

impl LsTool {
    pub fn new() -> Self {
        Self
    }

    fn get_file_info(&self, path: &Path) -> Result<FileInfo, Box<dyn std::error::Error>> {
        // Системный запрос метаданных; ? распространяет io::Error.
        let metadata = fs::metadata(path)?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();

        let permissions = self.format_permissions(&metadata);

        Ok(FileInfo {
            name,
            path: path.to_string_lossy().to_string(),
            is_dir: metadata.is_dir(),
            size: metadata.len(),
            modified: metadata.modified().ok(),
            permissions,
        })
    }

    fn format_permissions(&self, metadata: &fs::Metadata) -> String {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Получаем битовое представление Unix-прав.
            let mode = metadata.permissions().mode();
            // Восьмеричная маска выделяет бит чтения владельца.
            let user = if mode & 0o400 != 0 { 'r' } else { '-' };
            let user_w = if mode & 0o200 != 0 { 'w' } else { '-' };
            let user_x = if mode & 0o100 != 0 { 'x' } else { '-' };
            let group = if mode & 0o040 != 0 { 'r' } else { '-' };
            let group_w = if mode & 0o020 != 0 { 'w' } else { '-' };
            let group_x = if mode & 0o010 != 0 { 'x' } else { '-' };
            let other = if mode & 0o004 != 0 { 'r' } else { '-' };
            let other_w = if mode & 0o002 != 0 { 'w' } else { '-' };
            let other_x = if mode & 0o001 != 0 { 'x' } else { '-' };

            let file_type = if metadata.is_dir() { 'd' } else { '-' };

            format!(
                "{}{}{}{}{}{}{}{}{}{}",
                file_type, user, user_w, user_x, group, group_w, group_x, other, other_w, other_x
            )
        }
        #[cfg(not(unix))]
        {
            if metadata.permissions().readonly() {
                "r--r--r--".to_string()
            } else {
                "rw-rw-rw-".to_string()
            }
        }
    }

    // Переводим байты в удобное текстовое представление.
    fn format_size(&self, size: u64) -> String {
        if size < 1024 {
            format!("{}B", size)
        } else if size < 1024 * 1024 {
            format!("{:.1}K", size as f64 / 1024.0)
        } else if size < 1024 * 1024 * 1024 {
            format!("{:.1}M", size as f64 / (1024.0 * 1024.0))
        } else {
            format!("{:.1}G", size as f64 / (1024.0 * 1024.0 * 1024.0))
        }
    }

    fn list_directory(
        &self,
        params: &LsToolParams,
        current_depth: u32,
        files_collected: &mut u32,
    ) -> Result<Vec<FileInfo>, Box<dyn std::error::Error>> {
        let path = Path::new(&params.directory);

        // Early return if we've hit the limit
        // None также превращается в предел 200 в текущей реализации.
        let max_files = params.max_files.unwrap_or(200);
        if *files_collected >= max_files {
            return Ok(Vec::new());
        }

        if !path.exists() {
            return Err(format!("Directory '{}' does not exist", params.directory).into());
        }

        if !path.is_dir() {
            return Err(format!("'{}' is not a directory", params.directory).into());
        }

        let mut files = Vec::new();

        // Check max depth
        if let Some(max_depth) = params.max_depth {
            if current_depth > max_depth {
                return Ok(files);
            }
        }

        // Итератор записей текущего каталога, каждая может вернуть ошибку.
        let entries = fs::read_dir(path)?;
        let mut dir_entries: Vec<_> = entries.collect::<Result<Vec<_>, _>>()?;

        // Sort entries by name
        // Сортируем имена на текущем уровне до рекурсивного обхода.
        dir_entries.sort_by_key(|a| a.file_name());

        for entry in dir_entries {
            // Check if we've reached the max files limit
            if *files_collected >= max_files {
                break;
            }

            let entry_path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();

            // Skip hidden files unless requested
            // Скрытость определяется первым символом имени.
            if !params.show_hidden && name.starts_with('.') {
                continue;
            }

            match self.get_file_info(&entry_path) {
                Ok(file_info) => {
                    files.push(file_info.clone());
                    // Изменяем общий счётчик через &mut, включая каталоги.
                    *files_collected += 1;

                    // Recurse into subdirectories if requested
                    // Рекурсивный вызов использует тот же счётчик.
                    if params.recursive && file_info.is_dir {
                        // The global counter will be checked at the start of the recursive call
                        let subdir_params = LsToolParams {
                            directory: entry_path.to_string_lossy().to_string(),
                            recursive: true,
                            show_hidden: params.show_hidden,
                            long_format: params.long_format,
                            max_depth: params.max_depth,
                            max_files: params.max_files, // Keep original params
                        };

                        match self.list_directory(
                            &subdir_params,
                            current_depth + 1,
                            files_collected,
                        ) {
                            // append перемещает записи из временного Vec.
                            Ok(mut subdirs) => files.append(&mut subdirs),
                            Err(_) => continue, // Skip inaccessible directories
                        }
                    }
                }
                Err(_) => continue, // Skip inaccessible files
            }
        }

        Ok(files)
    }

    fn format_output(&self, files: &[FileInfo], params: &LsToolParams) -> String {
        if files.is_empty() {
            return "No files found".to_string();
        }

        // Достижение лимита не доказывает, что существовали ещё записи.
        let truncated = if let Some(max_files) = params.max_files {
            files.len() >= max_files as usize
        } else {
            false
        };

        let base_output = if params.long_format {
            let mut output = Vec::new();
            for file in files {
                let size_str = self.format_size(file.size);
                let modified_str = file
                    .modified
                    // Преобразуем Option времени в Option длительности.
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| {
                        let secs = d.as_secs();
                        let dt = chrono::DateTime::from_timestamp(secs as i64, 0)
                            .unwrap_or_else(chrono::Utc::now);
                        dt.format("%Y-%m-%d %H:%M").to_string()
                    })
                    .unwrap_or_else(|| "unknown".to_string());

                let file_type = if file.is_dir { "/" } else { "" };
                output.push(format!(
                    "{} {:>8} {} {}{}",
                    file.permissions, size_str, modified_str, file.name, file_type
                ));
            }
            output.join("\n")
        } else {
            // Show one file per line for better readability
            files
                .iter()
                .map(|f| {
                    if f.is_dir {
                        format!("{}/", f.name)
                    } else {
                        f.name.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        };

        if truncated {
            format!(
                "{}\n\n... (output truncated, showing first {} files)",
                base_output,
                files.len()
            )
        } else {
            base_output
        }
    }
}

#[tool(name = "ls", description = "Provides a directory listing, showing the files and subdirectories contained within a specified location. It is your tool for exploring the file system structure.\n\n**Usage:**\n- The `directory` parameter must be an absolute path to the location you wish to inspect.\n- By default, lists files non-recursively to avoid overwhelming output.\n- Set `recursive: true` to include subdirectories (use with caution in large directories).\n- Default limit of 200 files prevents excessive output. Increase `max_files` if you need more, or set to `null` for unlimited.\n\n**Recommendations:**\n- For large directories, consider using the `find` tool instead, which offers powerful filtering and search capabilities.\n- Use `recursive: true` carefully, especially in directories like `node_modules/` which contain thousands of files.\n\n**IMPORTANT:** This is the preferred tool for listing directory contents. Do not use `bash` with `ls` or `dir` \u{2014} use this tool instead.\n\n**Examples:**\nList current directory: {}\nList a specific directory with details: {\"directory\": \"/home/user/project\", \"long_format\": true}\nRecursive listing with custom limit: {\"directory\": \".\", \"recursive\": true, \"max_files\": 500}", capabilities = [ToolCapability::Read])]
impl LsTool {
    async fn execute(&self, params: LsToolParams) -> ToolResult {
        // Один счётчик на весь вызов, а не на каждый подкаталог.
        let mut files_collected = 0;
        match self.list_directory(&params, 0, &mut files_collected) {
            Ok(files) => {
                let output = self.format_output(&files, &params);

                let mut meta = HashMap::new();
                meta.insert("directory".to_string(), json!(params.directory));
                meta.insert("file_count".to_string(), json!(files.len()));
                meta.insert("recursive".to_string(), json!(params.recursive));
                meta.insert("show_hidden".to_string(), json!(params.show_hidden));
                meta.insert("long_format".to_string(), json!(params.long_format));

                if let Some(max_depth) = params.max_depth {
                    meta.insert("max_depth".to_string(), json!(max_depth));
                }
                if let Some(max_files) = params.max_files {
                    meta.insert("max_files".to_string(), json!(max_files));
                    meta.insert(
                        "truncated".to_string(),
                        json!(files.len() >= max_files as usize),
                    );
                }

                ToolResult::Success {
                    output,
                    metadata: Some(meta),
                }
            }
            Err(e) => ToolResult::error(format!("Failed to list directory: {}", e)),
        }
    }
}
