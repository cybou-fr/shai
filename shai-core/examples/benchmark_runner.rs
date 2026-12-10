//! # Урок 158. Benchmark Runner: запуск сценариев и агрегация результатов
//!
//! Этот пример запускает measurement_harness отдельным процессом
//! для каждого JSON-сценария. Report, ReportSummary и VerifyResult
//! выводят Deserialize, чтобы читать только необходимые поля
//! отчёта harness. Неизвестные поля JSON по умолчанию игнорируются.
//! Это агрегатор испытаний агента, а не microbenchmark Rust-функции.
//! Он не измеряет автоматически p50/p95, дисперсию или
//! достоверность сравнения разных моделей.
//!
//! ## CLI и список сценариев
//!
//! std::env::args возвращает аргументы процесса как String;
//! первый — имя программы. parse_args проверяет число аргументов,
//! при отсутствии сценария пишет usage в stderr и exit(1).
//! Срез args[1..].to_vec() копирует все остальные строки.
//! collect_scripts превращает аргументы в PathBuf.
//! Каталог читается через read_dir, filter_map пропускает
//! ошибочные записи, extension выбирает json. Список сортируется
//! внутри каждого каталога, не рекурсивно.
//! Не проверяются дубликаты и тип каждой записи с расширением json.
//! Ошибка read_dir подавляется; несуществующий аргумент,
//! не распознанный как каталог, передаётся дальше как путь.
//!
//! ## Сборка и запуск
//!
//! build_harness запускает cargo build --example measurement_harness
//! с отдельными аргументами через std::process::Command.
//! output() синхронно ждёт завершения и собирает stdout/stderr.
//! Статус проверяется; stderr преобразуется через from_utf8_lossy.
//! Нет заданного package, target-dir или тайм-аута.
//! run_benchmark предполагает бинарник по пути
//! target/debug/examples/measurement_harness относительно CWD.
//! Это зависит от текущей платформы, настроек Cargo и каталога.
//! Запускается дочерний процесс с --output-dir и путём сценария.
//! Код теперь проверяет exit status перед разбором JSON.
//! parse_harness_output ищет ASCII-маркеры HARNESS_JSON_BEGIN/END,
//! выделяет JSON по байтовым индексам и десериализует Report.
//! Ошибки запуска, статуса и JSON возвращаются как Result::Err.
//! Посторонний вывод с такими же маркерами может нарушить разбор;
//! отдельного timeout нет. Содержимое stderr не включено в отчёт.
//!
//! truncate_str теперь считает Unicode scalar values через chars().count(),
//! а префикс строит через take, не разрезая UTF-8. При лимите до трёх
//! возвращает соответствующее число точек, если строка не помещается.
//! Ширина терминальных ячеек и границы графем отдельно не учитываются.
//! format_status различает PASS, FAIL и NO VERIFY:
//! пустой список проверок не считается успешной верификацией.
//! all требует успеха каждого предоставленного элемента.
//!
//! ## Агрегирование
//!
//! main формирует каталог benchmarks-<unix timestamp> с
//! секундной точностью. Запуски в одну секунду могут совпасть.
//! Имя подкаталога берётся из file_stem: одинаковые имена
//! скриптов из разных каталогов могут использовать один output.
//! Сценарии выполняются последовательно: корректный Report добавляется
//! в reports, а ошибка исполнения или разбора — в errors.
//! FAIL означает неудачную верификацию, ERROR — сбой harness/отчёта.
//! Итоговая таблица содержит обе категории и выводится даже при всех ERROR.
//!
//! Таблица форматирует поля через ширину и выравнивание.
//! Токены вычисляются input + output без повторного добавления
//! cached, длительность миллисекунд преобразуется в секунды
//! через f64. sum агрегирует только полученные отчёты.
//! passed + failed + no_verify + errors равно числу попыток.
//! Токены и время относятся только к корректным отчётам (reported).
//! Код завершения runner по-прежнему не меняется при FAIL/ERROR.
//! Добавлены тесты обработки Output и безопасного сокращения UTF-8.
//! Нет повторных измерений, контроля конфигурации или статистики
//! разброса. Для сравнения агентов нужно фиксировать модели,
//! версии, сценарии, число запусков, ошибки и условия выполнения.
//!
//! ## Регрессия итоговой агрегации
//!
//! aggregate отделяет attempted, passed, failed, no_verify и errors.
//! Два дополнительных теста проверяют смешанные результаты и случай,
//! когда все попытки завершились ERROR: метрики не выдумываются,
//! счётчик попыток сохраняется, а reported_tokens остаётся нулём.
//! Это тесты агрегации и разбора Output, не реальные LLM-запуски.
//! По VALIDATION.md в итоговой learn прошли 8 тестов benchmark_runner;
//! реальная производительность моделей этими тестами не измерена.

use serde::Deserialize;
use std::path::PathBuf;
use std::process::{Command, Output};

/// JSON output from measurement_harness
#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct Report {
    name: String,
    category: String,
    difficulty: String,
    model: String,
    goal: String,
    summary: ReportSummary,
    verification: Vec<VerifyResult>,
    total_duration_ms: u64,
}

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct ReportSummary {
    total_input: u32,
    total_output: u32,
    total_cached: u32,
    total_tool_calls: usize,
}

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct VerifyResult {
    command: String,
    passed: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct AggregateSummary {
    attempted: usize,
    passed: usize,
    failed: usize,
    no_verify: usize,
    errors: usize,
    reported_tokens: u64,
    total_duration_ms: u64,
}

fn aggregate(reports: &[Report], errors: usize, attempted: usize) -> AggregateSummary {
    let passed = reports
        .iter()
        .filter(|report| {
            !report.verification.is_empty() && report.verification.iter().all(|v| v.passed)
        })
        .count();
    let failed = reports
        .iter()
        .filter(|report| {
            !report.verification.is_empty() && !report.verification.iter().all(|v| v.passed)
        })
        .count();
    let no_verify = reports
        .iter()
        .filter(|report| report.verification.is_empty())
        .count();
    let reported_tokens = reports
        .iter()
        .map(|report| {
            u64::from(report.summary.total_input) + u64::from(report.summary.total_output)
        })
        .sum();
    let total_duration_ms = reports.iter().map(|report| report.total_duration_ms).sum();

    AggregateSummary {
        attempted,
        passed,
        failed,
        no_verify,
        errors,
        reported_tokens,
        total_duration_ms,
    }
}

fn parse_args() -> Vec<String> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: benchmark_runner <script.json> [script.json ...] | <directory>");
        eprintln!();
        eprintln!("Run measurement_harness for each script and aggregate results.");
        eprintln!("Results are written to benchmarks-<timestamp>/<task-name>/");
        std::process::exit(1);
    }
    args[1..].to_vec()
}

fn collect_scripts(args: &[String]) -> Vec<PathBuf> {
    let mut script_paths = Vec::new();
    for arg in args {
        let path = PathBuf::from(arg);
        if path.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&path) {
                let mut json_files: Vec<_> = entries
                    .filter_map(|e| e.ok())
                    .filter(|e| e.path().extension().is_some_and(|ext| ext == "json"))
                    .map(|e| e.path())
                    .collect();
                json_files.sort();
                script_paths.extend(json_files);
            }
        } else {
            script_paths.push(path);
        }
    }
    script_paths
}

fn build_harness() -> Result<(), String> {
    eprintln!("Compiling measurement_harness...");
    // Синхронная сборка дочернего исполняемого примера.
    let output = Command::new("cargo")
        .args(["build", "--example", "measurement_harness"])
        .output()
        .map_err(|e| format!("Failed to run cargo build: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cargo build failed:\n{}", stderr));
    }
    Ok(())
}

fn run_benchmark(script_path: &PathBuf, output_dir: &str) -> Result<Report, String> {
    let harness_bin = std::env::current_dir()
        .map_err(|e| format!("Failed to resolve working directory: {}", e))?
        .join("target/debug/examples/measurement_harness");

    eprintln!("\n>>> Running {}", script_path.display());

    let output = Command::new(&harness_bin)
        .arg("--output-dir")
        .arg(output_dir)
        .arg(script_path)
        .output()
        .map_err(|e| format!("Failed to launch measurement_harness: {}", e))?;

    parse_harness_output(&output)
}

fn parse_harness_output(output: &Output) -> Result<Report, String> {
    if !output.status.success() {
        return Err(format!("measurement_harness exited with {}", output.status));
    }

    // JSON ищется в stdout без проверки статуса процесса.
    let stdout = String::from_utf8_lossy(&output.stdout);

    let begin_marker = "<<<HARNESS_JSON_BEGIN>>>\n";
    let end_marker = "<<<HARNESS_JSON_END>>>";

    let json_str = {
        if let Some(start) = stdout.find(begin_marker) {
            let after_begin = start + begin_marker.len();
            stdout[after_begin..]
                .find(end_marker)
                .map(|end| &stdout[after_begin..after_begin + end])
        } else {
            None
        }
    };

    let json = json_str.ok_or("Failed to find JSON markers in harness output")?;
    serde_json::from_str(json).map_err(|e| format!("Failed to parse JSON: {}", e))
}

fn truncate_str(s: &str, max_len: usize) -> String {
    if s.chars().count() <= max_len {
        return s.to_string();
    }

    if max_len <= 3 {
        return ".".repeat(max_len);
    }

    let prefix: String = s.chars().take(max_len - 3).collect();
    format!("{}...", prefix)
}

#[cfg(test)]
mod truncate_tests {
    use super::truncate_str;

    #[test]
    fn preserves_strings_that_fit() {
        assert_eq!(truncate_str("hello", 5), "hello");
        assert_eq!(truncate_str("résumé", 6), "résumé");
        assert_eq!(truncate_str("世界", 2), "世界");
        assert_eq!(truncate_str("", 0), "");
    }

    #[test]
    fn truncates_on_character_boundaries() {
        assert_eq!(truncate_str("abcdefgh", 5), "ab...");
        assert_eq!(truncate_str("éééééé", 4), "é...");
        assert_eq!(truncate_str("Привет", 5), "Пр...");
        assert_eq!(truncate_str("世界你好啊", 4), "世...");
        assert_eq!(truncate_str("🦀🐱🐶🐰🐮", 4), "🦀...");
    }

    #[test]
    fn handles_limits_smaller_than_ellipsis() {
        for limit in 0..=3 {
            assert_eq!(truncate_str("abcdef", limit), ".".repeat(limit));
        }
    }
}

fn format_status(report: &Report) -> &'static str {
    if report.verification.is_empty() {
        "NO VERIFY"
    } else if report.verification.iter().all(|v| v.passed) {
        "PASS"
    } else {
        "FAIL"
    }
}

fn main() {
    let args = parse_args();
    let scripts = collect_scripts(&args);

    if scripts.is_empty() {
        eprintln!("No scripts found.");
        std::process::exit(1);
    }

    // Create a parent directory for this benchmark run
    // Секундная точность допускает совпадающие имена каталогов.
    let run_id = chrono::Utc::now().timestamp();
    let run_dir = format!("benchmarks-{}", run_id);
    std::fs::create_dir_all(&run_dir).expect("Failed to create benchmark output directory");
    eprintln!("Benchmark run directory: {}", run_dir);

    build_harness().expect("Failed to compile measurement_harness");

    eprintln!("Running {} benchmark(s)...\n", scripts.len());

    let mut reports = Vec::new();
    let mut errors = Vec::new();
    for (i, script) in scripts.iter().enumerate() {
        let task_name = script
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("task-{}", i));
        let output_dir = format!("{}/{}", run_dir, task_name);

        eprintln!(
            "[{}/{}] {}",
            i + 1,
            scripts.len(),
            script.file_name().unwrap_or_default().to_string_lossy()
        );
        match run_benchmark(script, &output_dir) {
            Ok(report) => {
                let total_tokens =
                    u64::from(report.summary.total_input) + u64::from(report.summary.total_output);
                eprintln!(
                    "  {} {} | {} tokens | {:.1}s",
                    format_status(&report),
                    truncate_str(&report.name, 30),
                    total_tokens,
                    report.total_duration_ms as f64 / 1000.0,
                );
                reports.push(report);
            }
            Err(error) => {
                eprintln!("  ERROR: {}", error);
                errors.push((script, error));
            } // В агрегат попадают только сценарии с разобранным отчётом.
        }
    }

    // Final summary table
    println!(
        "\n{:<30} {:<12} {:<10} {:<8} {:>10} {:>10}",
        "Task", "Category", "Diff", "Status", "Tokens", "Duration"
    );
    println!("{}", "-".repeat(85));

    for report in &reports {
        let total_tokens =
            u64::from(report.summary.total_input) + u64::from(report.summary.total_output);

        println!(
            "{:<30} {:<12} {:<10} {:<8} {:>10} {:>9.1}s",
            truncate_str(&report.name, 30),
            report.category,
            report.difficulty,
            format_status(report),
            total_tokens,
            report.total_duration_ms as f64 / 1000.0,
        );
    }

    for (script, error) in &errors {
        println!(
            "{:<30} {:<12} {:<10} {:<8} {:>10} {:>10}",
            script.display(),
            "-",
            "-",
            "ERROR",
            "-",
            "-"
        );
        println!("  {}", error);
    }

    // Failed attempts are counted, but only valid reports contribute metrics.
    let summary = aggregate(&reports, errors.len(), scripts.len());

    println!(
        "\nTotal: {} attempted, {} passed, {} failed, {} no-verify, {} errors | reported: {} tokens | {:.1}s",
        summary.attempted,
        summary.passed,
        summary.failed,
        summary.no_verify,
        summary.errors,
        summary.reported_tokens,
        summary.total_duration_ms as f64 / 1000.0
    );

    eprintln!("\nResults written to: {}/", run_dir);
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    const VALID_REPORT: &str = r#"<<<HARNESS_JSON_BEGIN>>>
{
    "name": "task",
    "category": "bugfix",
    "difficulty": "easy",
    "model": "test-model",
    "goal": "test",
    "summary": {
        "total_input": 10,
        "total_output": 5,
        "total_cached": 0,
        "total_tool_calls": 1
    },
    "verification": [{"command": "false", "passed": false}],
    "total_duration_ms": 100
}
<<<HARNESS_JSON_END>>>"#;

    fn output(code: i32, stdout: &str) -> Output {
        Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    }

    fn report(
        verification: Vec<bool>,
        total_input: u32,
        total_output: u32,
        duration: u64,
    ) -> Report {
        Report {
            name: "task".to_string(),
            category: "bugfix".to_string(),
            difficulty: "easy".to_string(),
            model: "test-model".to_string(),
            goal: "test".to_string(),
            summary: ReportSummary {
                total_input,
                total_output,
                total_cached: 0,
                total_tool_calls: 0,
            },
            verification: verification
                .into_iter()
                .map(|passed| VerifyResult {
                    command: "test".to_string(),
                    passed,
                })
                .collect(),
            total_duration_ms: duration,
        }
    }

    #[test]
    fn successful_harness_can_report_failed_verification() {
        let report = parse_harness_output(&output(0, VALID_REPORT)).unwrap();
        assert_eq!(format_status(&report), "FAIL");
    }

    #[test]
    fn nonzero_exit_rejects_even_valid_json() {
        let error = parse_harness_output(&output(1, VALID_REPORT)).unwrap_err();
        assert!(error.contains("measurement_harness exited"));
    }

    #[test]
    fn missing_and_invalid_reports_are_errors() {
        let error = parse_harness_output(&output(0, "no report")).unwrap_err();
        assert!(error.contains("JSON markers"));

        let invalid = "<<<HARNESS_JSON_BEGIN>>>\nnot json\n<<<HARNESS_JSON_END>>>";
        let error = parse_harness_output(&output(0, invalid)).unwrap_err();
        assert!(error.contains("Failed to parse JSON"));
    }

    #[test]
    fn aggregate_counts_each_outcome_and_only_sums_valid_reports() {
        let reports = vec![
            report(vec![true], 10, 5, 100),
            report(vec![false], 20, 3, 200),
            report(vec![], 4, 1, 300),
        ];

        assert_eq!(
            aggregate(&reports, 2, 5),
            AggregateSummary {
                attempted: 5,
                passed: 1,
                failed: 1,
                no_verify: 1,
                errors: 2,
                reported_tokens: 43,
                total_duration_ms: 600,
            }
        );
    }

    #[test]
    fn aggregate_with_only_errors_does_not_invent_metrics() {
        assert_eq!(
            aggregate(&[], 3, 3),
            AggregateSummary {
                attempted: 3,
                passed: 0,
                failed: 0,
                no_verify: 0,
                errors: 3,
                reported_tokens: 0,
                total_duration_ms: 0,
            }
        );
    }
}
