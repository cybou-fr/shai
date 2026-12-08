//! # Урок 145. Потоковый Function Calling: фрагменты и сборка аргументов
//!
//! Этот пример исследует, как tool calls приходят по частям.
//! Он печатает сетевые chunks и сохраняет фрагменты, но не
//! восстанавливает законченные вызовы, не исполняет get_weather
//! и не отправляет результаты модели. Поэтому это диагностический
//! практикум, а не полноценный streaming agent loop.
//!
//! ## Диагностический curl
//!
//! print_curl_command заимствует параметры запроса, имя
//! переменной ключа и base_url. serde_json::to_string_pretty
//! сериализует весь запрос, а при ошибке подставляет "{}".
//! Это может скрыть причину ошибки формирования диагностики.
//! replace экранирует одинарные кавычки для типичного POSIX shell:
//! закрывает кавычки, добавляет экранированную кавычку и
//! возобновляет строковый литерал. Это не универсальный
//! синтаксис Windows PowerShell или cmd.exe.
//! println! печатает команду, но не запускает curl.
//! Заголовок Authorization использует имя переменной, не само
//! значение API-ключа. Однако полный JSON может содержать
//! конфиденциальную историю. Вывод не следует публиковать без проверки.
//! Показанный URL выбирается из констант по имени провайдера,
//! поэтому может отличаться от OVH_BASE_URL. Кроме того,
//! запрос сериализуется до преобразований LlmClient и провайдера:
//! напечатанный curl не гарантирует точного wire-format.
//!
//! ## Подготовка запроса
//!
//! from_env_ovhcloud().or_else(LlmClient::from_env_ovhcloud)
//! дважды пробует один и тот же конструктор при первом None,
//! а не переключается на другой провайдер.
//! expect вызывает panic, если оба результата None.
//! Каталог моделей запрашивается через provider().models().
//! find и or_else выбирают по подстрокам Llama/tiny;
//! они не проверяют фактическую поддержку tool calling.
//! Fallback models.data[0] может panic при пустом списке.
//!
//! Builder добавляет User, описание get_weather и JSON Schema:
//! location — обязательная строка, unit — необязательная строка
//! с enum. Функция здесь только описана, её реализации нет.
//! stream(true) запрашивает поток, temperature=0.1 и
//! max_completion_tokens=200 задают параметры генерации.
//! tool_choice явно не устанавливается.
//! print_curl_command выводит диагностическое представление,
//! после чего client.chat_stream(request).await? открывает Stream.
//!
//! ## Сбор фрагментов
//!
//! tool_calls_chunks и content_chunks — изменяемые Vec,
//! тип элементов выводится из последующих push/extend.
//! chunk_count увеличивается для каждого успешно полученного chunk.
//! while let Some(result) = stream.next().await читает поток.
//! При Ok выводится Debug полного фрагмента и берётся первый choice.
//! Assistant с Some(Text) печатает текст, клонирует его и
//! вызывает stdout().flush().unwrap().
//! Assistant и Untagged с Some(tool_calls) добавляют к общему
//! вектору копию элементов через extend.
//! extend добавляет последовательность элементов, а не сливает
//! их поля по смыслу. Два фрагмента одного вызова остаются
//! двумя записями. Другие delta печатаются только для первых пяти
//! chunks. Из-за порядка match Assistant с текстом и tool_calls
//! одновременно попадёт в первую ветку; вызовы из неё не сохранятся.
//! Untagged с одним лишь текстом не попадает в текстовую ветку.
//!
//! После обработки проверяется finish_reason первой альтернативы.
//! Любое Some завершает чтение, даже если позже пришли бы
//! отдельные usage-данные. Ограничение chunk_count > 100
//! срабатывает после обработки 101-го успешного chunk.
//! Оно ограничивает число элементов, не время ожидания next()
//! и не число байтов. При Err печатается ошибка и выполняется break,
//! но в конце main возвращает Ok(()), даже при частичном ответе.
//!
//! ## Как собирают полноценный потоковый вызов
//!
//! Представьте логические фрагменты аргументов:
//! первая часть {"location":, вторая "Tokyo"}, вместе —
//! корректный JSON {"location":"Tokyo"}.
//! По отдельности эти строки могут быть невалидным JSON.
//! Нельзя десериализовать или исполнять каждый фрагмент сразу.
//! Промышленный consumer должен вести накопитель по индексу
//! choice и индексу tool call, сохранять id/name и дописывать
//! части arguments в порядке получения. Несколько вызовов
//! могут чередоваться, поэтому одного String на все calls
//! недостаточно. После подтверждённого завершения следует
//! проверить полноту, разобрать JSON, сопоставить схему и
//! разрешения, только затем передать целый вызов исполнителю.
//! Это описание необходимой архитектуры, не реализованный
//! в данном примере алгоритм.
//!
//! ## Итог
//!
//! content_chunks.join("") объединяет текст без разделителя,
//! поскольку фрагменты могут разделять одно слово.
//! tool_calls_chunks выводятся по отдельности через enumerate;
//! номер i+1 — номер записи в списке, не идентификатор вызова.
//! Нет накопителя аргументов, проверки завершения каждого
//! вызова, исполнения инструмента, Tool-ответов или второй
//! генерации. Общее число chunk не является числом токенов.
//! Фраза об ожидаемом сбое в комментарии — историческая
//! диагностика, не гарантия несовместимости API.
//! Пример и все исходные строки сохранены, запросы не выполнялись.

// Function calling with streaming - expected to fail but let's see what happens!
use futures::StreamExt;
use openai_dive::v1::resources::chat::{
    ChatCompletionFunction, ChatCompletionParameters, ChatCompletionTool, ChatCompletionToolType,
    ChatMessage, ChatMessageContent,
};
use openai_dive::v1::resources::chat::{
    ChatCompletionParametersBuilder, ChatCompletionToolChoice, DeltaChatMessage,
};
use serde_json::json;
use shai_llm::{client::LlmClient, provider::LlmError};

// Печать диагностики, не запуск команды и не точная копия wire-format.
fn print_curl_command(request: &ChatCompletionParameters, api_key_var: &str, base_url: &str) {
    let json_body = serde_json::to_string_pretty(request).unwrap_or_else(|_| "{}".to_string());
    // Escape single quotes by replacing ' with '\''
    // Экранирование рассчитано на POSIX shell.
    let escaped_json = json_body.replace("'", "'\\''");

    println!("Equivalent curl command:");
    println!("=======================");
    println!("curl -X POST {}/chat/completions \\", base_url);
    println!("  -H \"Content-Type: application/json\" \\");
    println!("  -H \"Authorization: Bearer ${}\" \\", api_key_var);
    println!("  -d '{}'", escaped_json);
    println!("=======================");
    println!();
}

#[tokio::main]
async fn main() -> Result<(), LlmError> {
    // Initialize client from environment variable
    // Обе попытки используют один и тот же конструктор.
    let client = LlmClient::from_env_ovhcloud()
        .or_else(LlmClient::from_env_ovhcloud)
        .expect("environment variable not set");

    // Get available models and select one that supports function calling
    let models = client.provider().models().await?;
    // Поиск подстрок не является проверкой capabilities модели.
    let model = models
        .data
        .iter()
        .find(|m| m.id.contains("Llama-3_3") || m.id.contains("llama-3-3"))
        .or_else(|| models.data.iter().find(|m| m.id.contains("tiny")))
        .or_else(|| models.data.iter().find(|m| m.id.contains("Llama")))
        .map(|m| m.id.clone())
        .unwrap_or_else(|| models.data[0].id.clone());
    println!("Using model: {}", model);

    // Create messages
    let messages = vec![ChatMessage::User {
        content: ChatMessageContent::Text("What's the weather like in Tokyo, Japan? Please use the weather function to get real-time data.".to_string()),
        name: None,
    }];

    // Create a request that should trigger function calling
    let request = ChatCompletionParametersBuilder::default()
        .model(model)
        .messages(messages)
        .tools(vec![ChatCompletionTool {
            r#type: ChatCompletionToolType::Function,
            function: ChatCompletionFunction {
                name: "get_weather".to_string(),
                description: Some(
                    "Get current weather information for a given location".to_string(),
                ),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "location": {
                            "type": "string",
                            "description": "The city and country, e.g. Tokyo, Japan"
                        },
                        "unit": {
                            "type": "string",
                            "enum": ["celsius", "fahrenheit"],
                            "description": "The unit of temperature"
                        }
                    },
                    "required": ["location"]
                }),
            },
        }])
        .temperature(0.1f32)
        .max_completion_tokens(200u32)
        .stream(true) // Enable streaming!
        .build()
        .map_err(|e| format!("Failed to build parameters: {:?}", e))?;

    // Print equivalent curl command
    let provider_name = client.provider().name();
    let (api_key_var, base_url) = match provider_name {
        "mistral" => ("MISTRAL_API_KEY", "https://api.mistral.ai/v1"),
        "ovhcloud" => (
            "OVH_API_KEY",
            "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1",
        ),
        _ => ("API_KEY", "https://api.unknown.com/v1"),
    };
    print_curl_command(&request, api_key_var, base_url);

    // Send the streaming request
    println!("Sending streaming request with tools...");
    let mut stream = client.chat_stream(request).await?;

    println!("Streaming response:");
    println!("==================");

    // Храним отдельные фрагменты, не объединяем аргументы по index.
    let mut tool_calls_chunks = Vec::new();
    let mut content_chunks = Vec::new();
    let mut chunk_count = 0;

    // Process each chunk as it arrives
    // Читаем последовательность Result из асинхронного потока.
    while let Some(chunk_result) = stream.next().await {
        match chunk_result {
            Ok(chunk) => {
                chunk_count += 1;
                println!("Chunk {}: {:?}", chunk_count, chunk);

                // Extract content from the first choice if available
                if let Some(choice) = chunk.choices.first() {
                    match &choice.delta {
                        DeltaChatMessage::Assistant {
                            content: Some(ChatMessageContent::Text(text)),
                            ..
                        } => {
                            if !text.is_empty() {
                                print!("{}", text);
                                // Копируем текстовый delta для последующего объединения.
                                content_chunks.push(text.clone());
                                use std::io::{self, Write};
                                io::stdout().flush().unwrap();
                            }
                        }
                        DeltaChatMessage::Assistant {
                            tool_calls: Some(tool_calls),
                            ..
                        } => {
                            println!(
                                "\n🔧 Tool calls chunk received (Assistant): {:?}",
                                tool_calls
                            );
                            // extend добавляет элементы; поля одного вызова не сливаются.
                            tool_calls_chunks.extend(tool_calls.clone());
                        }
                        DeltaChatMessage::Untagged {
                            tool_calls: Some(tool_calls),
                            ..
                        } => {
                            println!(
                                "\n🔧 Tool calls chunk received (Untagged): {:?}",
                                tool_calls
                            );
                            tool_calls_chunks.extend(tool_calls.clone());
                        }
                        _ => {
                            // Other delta types
                            if chunk_count <= 5 {
                                // Only print first few chunks to avoid spam
                                println!("\nOther delta: {:?}", choice.delta);
                            }
                        }
                    }
                }

                // Check finish reason
                if let Some(choice) = chunk.choices.first() {
                    // Любая причина завершения прекращает дальнейшее чтение.
                    if let Some(finish_reason) = &choice.finish_reason {
                        println!("\nFinish reason: {:?}", finish_reason);
                        break;
                    }
                }

                // Limit chunks to prevent infinite loops
                // Условие срабатывает на 101-м chunk, не задаёт тайм-аут.
                if chunk_count > 100 {
                    println!("\nStopping after 100 chunks to prevent infinite loop");
                    break;
                }
            }
            Err(e) => {
                eprintln!("\nError processing stream chunk: {:?}", e);
                break;
            }
        }
    }

    println!("\n\n==================");
    println!("Summary:");
    println!("- Total chunks: {}", chunk_count);
    println!("- Content chunks: {}", content_chunks.len());
    println!("- Tool call chunks: {}", tool_calls_chunks.len());

    if !content_chunks.is_empty() {
        // Фрагменты могут делить слово, поэтому не добавляем пробелы.
        let full_content = content_chunks.join("");
        println!("- Full content: {}", full_content);
    }

    if !tool_calls_chunks.is_empty() {
        println!("- Tool calls received:");
        // Это порядковый номер фрагмента, не ID завершённого tool call.
        for (i, tool_call) in tool_calls_chunks.iter().enumerate() {
            println!("  {}. {:?}", i + 1, tool_call);
        }
    }

    if tool_calls_chunks.is_empty() && content_chunks.is_empty() {
        println!("- No tool calls or content received (this might be the expected failure!)");
    }

    Ok(())
}
