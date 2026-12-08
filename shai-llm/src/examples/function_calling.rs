//! # Урок 144. Function Calling: запрос модели, локальный результат и второй ход
//!
//! Это учебный пример двухфазного взаимодействия:
//! модель предлагает вызов get_weather, приложение формирует
//! результат, затем отправляет его обратно модели для ответа.
//! Настоящий метеосервис не вызывается: температура, влажность
//! и остальные значения — жёстко заданные mock-данные.
//! Не используйте результат как актуальную погоду.
//!
//! ## Выбор клиента и модели
//!
//! Комментарий говорит об OVH, но реальный конструктор —
//! LlmClient::from_env_mistral(). Следовательно, используется
//! конфигурация MISTRAL_API_KEY. Это наблюдение по реализации,
//! а не исправление кода.
//! client.provider().models().await? запрашивает каталог напрямую.
//! iter().find ищет первый id с "small" либо "tiny", затем
//! ленивые or_else ищут "nemo", "medium", "Instruct" или "Chat".
//! Сравнение подстрок регистрозависимо, а имя модели не гарантирует
//! меньший размер, цену, поддержку tools или отсутствие rate limits.
//! map клонирует id, unwrap_or_else использует fallback.
//! Последний models.data[0] может panic при пустом каталоге.
//! Сообщение предупреждения упоминает конкретное имя, которое
//! в предшествующих условиях не ищется.
//!
//! ## Схема инструмента
//!
//! Builder создаёт запрос с User-сообщением и массивом tools.
//! ChatCompletionTool содержит тип Function и описание функции.
//! r#type — raw identifier для зарезервированного слова type.
//! parameters: json!(...) формирует динамическую JSON Schema.
//! type=object задаёт форму аргументов, properties описывает поля,
//! required требует location, а unit имеет enum из двух строк.
//! Поле unit необязательное, дополнительных свойств схема
//! явно не запрещает. JSON Schema не содержит реализации функции.
//! Вызывающий код не задаёт tool_choice явно, несмотря на импорт
//! ChatCompletionToolChoice; поведение зависит от defaults и API.
//! Просьба в User-тексте сама по себе не заставляет модель
//! вызвать функцию. temperature и max_completion_tokens
//! настраивают генерацию; LlmClient и адаптер могут их нормализовать.
//! build() возвращает Result, map_err формирует диагностическую
//! строку, ? переносит ошибку в LlmError.
//!
//! ## Вызов и его параметры
//!
//! После client.chat(request).await match либо извлекает ответ,
//! либо печатает ошибку и возвращает Err.
//! request печатается через Debug, поэтому реальные истории
//! могут раскрывать чувствительные данные.
//! response.choices[0] предполагает непустой список, иначе panic.
//! Сообщение клонируется для повторного использования.
//! Шаблон Assistant { tool_calls: Some(ref tool_calls), .. }
//! заимствует список вызовов, не перемещая его из message.
//! for tool_call in tool_calls обходит предложенные действия.
//! id — корреляционный идентификатор, name — имя функции,
//! arguments — JSON-строка, а не исполняемый Rust-код.
//! Печать аргументов тоже может раскрыть данные.
//!
//! Проверка name == "get_weather" является простым dispatch:
//! неизвестные имена здесь игнорируются. Это не полноценная
//! система авторизации. serde_json::from_str разбирает arguments
//! в Value; ? завершает программу при неправильном JSON.
//! args["location"].as_str().unwrap_or("Unknown") заменяет
//! отсутствующее или неверно типизированное поле запасным текстом.
//! Схема локально не валидируется, unit не используется.
//! Mock всегда возвращает заданные значения в celsius.
//!
//! ## Возврат результата модели
//!
//! function_result — сериализованный JSON объекта результата.
//! В follow_up_request передаются исходный User, исходный
//! Assistant с tool calls и ChatMessage::Tool с результатом.
//! tool_call_id клонируется из соответствующего вызова:
//! так модель и API могут связать запрос с ответом инструмента.
//! Это принципиально важнее порядка строк в терминальном выводе.
//! Вторая генерация использует response.model, а не обязательно
//! исходный идентификатор запроса.
//!
//! В текущем коде второй запрос создаётся внутри цикла вызовов.
//! Если модель предложила несколько tools, каждый запрос получает
//! полное исходное Assistant, но только один Tool-ответ.
//! Это может нарушить контракт API, требующий ответы для всех
//! вызовов. Более полный цикл сначала собирает результаты всех
//! разрешённых действий, затем отправляет их одной историей.
//! В follow-up не передаётся список tools, а новые tool calls
//! из второго ответа не исполняются. Здесь нет универсального
//! цикла до завершения цели, ограничения итераций и cancellation.
//!
//! Если начальный Assistant не содержит Some(tool_calls),
//! код пробует вывести прямой текст. Some пустого списка
//! входит в первую ветку, но цикл ничего не делает.
//! Неподдерживаемые формы печатаются, а main возвращает Ok(()).
//! Учебная последовательность показывает протокол, а не
//! гарантию реальной работы инструмента или свежести ответа.
//! Исходные данные и код сохранены, пример не запускался.

// Function calling example using OVH provider instead of Mistral
use openai_dive::v1::resources::chat::{
    ChatCompletionFunction, ChatCompletionParameters, ChatCompletionTool, ChatCompletionToolType,
    ChatMessage, ChatMessageContent,
};
use openai_dive::v1::resources::chat::{ChatCompletionParametersBuilder, ChatCompletionToolChoice};
use serde_json::json;
use shai_llm::{client::LlmClient, provider::LlmError};

#[tokio::main]
async fn main() -> Result<(), LlmError> {
    // Initialize OVH client from environment variables (OVH_API_KEY, OVH_BASE_URL)
    // Фактический провайдер Mistral, несмотря на комментарий об OVH.
    let client = LlmClient::from_env_mistral().expect("environment variables not set");

    let models = client.provider().models().await?;
    //println!("Available models:");
    //for model in &models.data {
    //    println!("  - {}", model.id);
    //}

    // Use a smaller model to avoid rate limits
    // Эвристика выбора по имени; пустой каталог требует отдельной проверки.
    let model = models
        .data
        .iter()
        .find(|m| m.id.contains("small") || m.id.contains("tiny"))
        .or_else(|| models.data.iter().find(|m| m.id.contains("nemo")))
        .or_else(|| models.data.iter().find(|m| m.id.contains("medium")))
        .map(|m| m.id.clone())
        .unwrap_or_else(|| {
            println!("Warning: Meta-Llama-3_3-70B-Instruct not found, using first chat model");
            models
                .data
                .iter()
                .find(|m| m.id.contains("Instruct") || m.id.contains("Chat"))
                .map(|m| m.id.clone())
                .unwrap_or_else(|| models.data[0].id.clone())
        });
    println!("Using model: {}", model);

    // Create messages - be explicit about needing current weather data
    let messages = vec![ChatMessage::User {
        content: ChatMessageContent::Text("I need the current weather information for Paris, France. Please use the available weather function to get real-time data.".to_string()),
        name: None,
    }];

    // Create a request that should trigger function calling
    // Описываем tool через схему, не регистрируя исполняемый Rust-код.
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
                            "description": "The city and state, e.g. San Francisco, CA"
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
        .build()
        .map_err(|e| format!("Failed to build parameters: {:?}", e))?;

    // Send the request
    println!("Sending request with tools... \n{:?}", request);
    let response = match client.chat(request).await {
        Ok(response) => response,
        Err(e) => {
            println!("Error making chat request: {:?}", e);
            return Err(e);
        }
    };

    // Check if the model wants to call a function
    // Индекс предполагает непустой choices.
    let message = response.choices[0].message.clone();

    if let ChatMessage::Assistant {
        tool_calls: Some(ref tool_calls),
        ..
    } = message
    {
        println!("Model wants to call function(s):");

        // Каждый предложенный вызов имеет имя, аргументы и корреляционный id.
        for tool_call in tool_calls {
            let name = &tool_call.function.name;
            let arguments = &tool_call.function.arguments;

            println!("Function call ID: {}", tool_call.id);
            println!("Function name: {}", name);
            println!("Function arguments: {}", arguments);

            if name == "get_weather" {
                // Parse arguments
                // Парсим JSON, но не проверяем его по объявленной схеме.
                let args: serde_json::Value = serde_json::from_str(arguments)?;
                let location = args["location"].as_str().unwrap_or("Unknown");

                // Mock weather data
                // Синтетическая погода, а не данные реального внешнего сервиса.
                let function_result = json!({
                    "location": location,
                    "temperature": 18,
                    "unit": "celsius",
                    "condition": "Partly cloudy",
                    "humidity": 65,
                    "wind_speed": 12
                })
                .to_string();

                println!("Function result: {}", function_result);

                // Create follow-up request with function result
                // Один ответ Tool на запрос; несколько calls потребуют собрать все результаты.
                let follow_up_request = ChatCompletionParametersBuilder::default()
                    .model(response.model.clone())
                    .messages(vec![
                        ChatMessage::User {
                            content: ChatMessageContent::Text("I need the current weather information for Paris, France. Please use the available weather function to get real-time data.".to_string()),
                            name: None,
                        },
                        message.clone(),
                        ChatMessage::Tool {
                            content: ChatMessageContent::Text(function_result),
                            // Связываем результат с исходным предложением модели.
                            tool_call_id: tool_call.id.clone(),
                        }
                    ])
                    .temperature(0.1f32)
                    .max_completion_tokens(200u32)
                    .build()
                    .map_err(|e| format!("Failed to build follow-up parameters: {:?}", e))?;

                // Get final response
                let final_response = client.chat(follow_up_request).await?;

                if let Some(final_choice) = final_response.choices.first() {
                    match &final_choice.message {
                        ChatMessage::Assistant {
                            content: Some(ChatMessageContent::Text(text)),
                            ..
                        } => {
                            println!("\nFinal response: {}", text);
                        }
                        _ => println!("No text in final response"),
                    }
                }
            }
        }
    } else if let ChatMessage::Assistant {
        content: Some(ChatMessageContent::Text(text)),
        ..
    } = message
    {
        println!("Direct response (no function call): {}", text);
    } else {
        println!("Unexpected response format");
    }

    Ok(())
}
