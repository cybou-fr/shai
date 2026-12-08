//! # Урок 137. Function Calling Required и специальный no_op
//!
//! Нативный tool_choice=Required просит провайдера заставить
//! модель выбрать хотя бы один инструмент. Но агенту иногда
//! не нужно никакое действие: он должен вернуть текст или
//! передать управление пользователю. Для этого код добавляет
//! фиктивное описание NoOp с именем no_op.
//!
//! NoOp — пустая структура с фигурными скобками, реализующая
//! ToolDescription, а не исполняемый Tool. description объясняет
//! модели назначение, parameters_schema возвращает {}.
//! Пустой JSON Schema допускает произвольное JSON-значение,
//! а не обязательно объект без полей. Некоторые API могут
//! требовать более конкретную форму схемы.
//! NoOp не регистрируется здесь в исполнительном toolbox.
//!
//! with_function_calling_required клонирует исходный ToolBox:
//! Vec становится независимой коллекцией, Arc сохраняют
//! совместное владение описаниями. push добавляет новый Arc<NoOp>,
//! приведённый к Arc<dyn ToolDescription>.
//! Исходный список не меняется. Если в нём уже есть no_op,
//! здесь нет проверки конфликта имён.
//! Затем каждый элемент преобразуется в ChatCompletionTool,
//! а builder получает Required. Даже пустой исходный toolbox
//! будет содержать искусственный no_op в запросе.
//!
//! ## Обработка ответа
//!
//! chat_with_tools_fc_required создаёт новый builder на основе
//! model и messages, устанавливает temperature=0.3.
//! Как и Auto, этот путь теряет прочие настройки исходного
//! запроса, включая лимиты и температуру.
//! self.chat использует общий клиент и его retry.
//! Ошибки преобразуются в текст через to_string.
//!
//! response.choices[0] обращается к первому ответу без проверки
//! длины; пустой список может вызвать panic.
//! if let выбирает изменяемое Assistant-сообщение, Some(calls)
//! извлекает список вызовов. calls.as_slice() заимствует срез.
//! Шаблон [ToolCall { function: Function { name, .. }, .. }]
//! сопоставляется ровно с одним элементом. Вложенное .. позволяет
//! не перечислять остальные поля структуры.
//! Если его имя no_op, *tool_calls = None удаляет список.
//! Текст Assistant при этом сохраняется.
//! В управляющем слое отсутствие вызовов может означать Pause.
//!
//! Если no_op возвращён вместе с другими инструментами,
//! он не удаляется. Не проверяются его аргументы, реальный
//! конфликт имени или другие варианты choices.
//! Required — требование к API, а не независимая гарантия
//! фактического вызова; адаптеры могут преобразовывать
//! или игнорировать поле tool_choice (см. Mistral и Anthropic).
//! Успешный запрос не означает успешное исполнение функции.
//! В данном проходе изменены только комментарии.

use async_trait::async_trait;
use schemars::json_schema;
use serde_json::json;
use std::sync::Arc;

use crate::{provider::LlmError, tool::ToolBox, LlmClient, ToolDescription};
use openai_dive::v1::resources::chat::{
    ChatCompletionFunction, ChatCompletionParameters, ChatCompletionParametersBuilder,
    ChatCompletionResponse, ChatCompletionTool, ChatCompletionToolChoice, ChatCompletionToolType,
    ChatMessage, Function, ToolCall,
};

// Искусственное описание для случая, когда действие не требуется.
pub struct NoOp {}

impl ToolDescription for NoOp {
    fn name(&self) -> String {
        "no_op".to_string()
    }

    fn description(&self) -> String {
        "this tool is a no_op and does nothing. This tool must be called if you don't want to call any tool.".to_string()
    }

    fn parameters_schema(&self) -> serde_json::Value {
        serde_json::json!({})
    }
}

pub trait FunctionCallingRequiredBuilder {
    fn with_function_calling_required(&mut self, tools: &ToolBox) -> &mut Self;
}

impl FunctionCallingRequiredBuilder for ChatCompletionParametersBuilder {
    fn with_function_calling_required(&mut self, tools: &ToolBox) -> &mut Self {
        // Копируем коллекцию Arc, не сами реализации.
        let mut tools = tools.clone();
        // В исходном toolbox этот дополнительный элемент не появляется.
        tools.push(Arc::new(NoOp {}));

        self.tools(
            tools
                .iter()
                .map(|t| ChatCompletionTool {
                    r#type: ChatCompletionToolType::Function,
                    function: ChatCompletionFunction {
                        name: t.name().to_string(),
                        description: Some(t.description().to_string()),
                        parameters: t.parameters_schema(),
                    },
                })
                .collect::<Vec<_>>(),
        )
        // Запрашиваем обязательный выбор инструмента у провайдера.
        .tool_choice(ChatCompletionToolChoice::Required)
    }
}

#[async_trait]
pub trait ToolCallFunctionCallingRequired {
    async fn chat_with_tools_fc_required(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
    ) -> Result<ChatCompletionResponse, LlmError>;
}

#[async_trait]
impl ToolCallFunctionCallingRequired for LlmClient {
    async fn chat_with_tools_fc_required(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
    ) -> Result<ChatCompletionResponse, LlmError> {
        // Пересоздаём запрос с потерей не перенесённых параметров.
        let request = ChatCompletionParametersBuilder::default()
            .model(&request.model)
            .messages(request.messages.clone())
            .with_function_calling_required(tools)
            .temperature(0.3f32)
            .build()
            .map_err(|e| LlmError::from(e.to_string()))?;

        let mut response = self
            .chat(request.clone())
            .await
            .map_err(|e| LlmError::from(e.to_string()))?;

        // Индекс первого choice предполагает непустой список.
        if let ChatMessage::Assistant { tool_calls, .. } = &mut response.choices[0].message {
            if let Some(calls) = tool_calls {
                // Срезовый шаблон совпадает только с одним вызовом.
                if let [ToolCall {
                    function: Function { name, .. },
                    ..
                }] = calls.as_slice()
                {
                    if name == "no_op" {
                        // Убираем единственный no_op из решения.
                        *tool_calls = None;
                    }
                }
            }
        }

        Ok(response)
    }
}
