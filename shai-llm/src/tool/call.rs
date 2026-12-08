//! # Урок 135. Выбор стратегии и последовательный fallback
//!
//! LlmToolCall — extension trait для LlmClient. Он добавляет
//! chat_with_tools без изменения определения самого клиента.
//! #[async_trait] преобразует async-метод для общего trait-контракта.
//! request передаётся по значению, tools — заимствованная коллекция,
//! method — значение enum. Возвращаемый Result содержит полный
//! нормализованный ChatCompletionResponse либо LlmError.
//!
//! match method исчерпывающе сопоставляет варианты ToolCallMethod.
//! FunctionCall направляет запрос к нативной стратегии Auto,
//! FunctionCallRequired — к обязательному вызову, StructuredOutput —
//! к схеме ответа. Parsing возвращает явную ошибку вместо
//! попытки несуществующей реализации. await ожидает результат
//! выбранного метода; match является выражением Rust.
//!
//! ## Автоматический выбор
//!
//! ToolCallAuto определяет отдельный helper.
//! chat_with_tools_try_all сначала пробует FC Auto на копии запроса.
//! if let Ok(result) извлекает успешное значение и немедленно
//! возвращает его. При Err ошибка отбрасывается и выполняется
//! FC Required с новой копией исходного запроса.
//! Если и этот путь возвращает Err, вызывается Structured Output
//! с оригинальным запросом, который можно переместить без clone.
//! Таким образом, стратегии выполняются последовательно,
//! не параллельно.
//!
//! Это fallback по факту Result::Err, а не согласование capabilities:
//! supports_functions и supports_structured_output не вызываются.
//! Успешный ответ без tool calls тоже останавливает цепочку.
//! Не проверяются правильность аргументов и выполнение цели.
//! Ошибка авторизации, сети или лимита может привести к смене
//! формата без устранения причины. Первые две ошибки теряются;
//! вызывающий видит только результат последней выбранной стратегии.
//!
//! Каждый вызов стратегии использует LlmClient::chat со своим
//! retry. При стандартном максимуме три retry возможны до
//! четырёх HTTP-попыток на стратегию, то есть до двенадцати
//! на один проход fallback при соответствующих ошибках.
//! Это верхняя оценка попыток данной логики, а не гарантия
//! числа сетевых запросов, стоимости или длительности.
//! Неизвестный результат предыдущей попытки может уже быть
//! обработан провайдером; смена стратегии не даёт exactly-once.
//! Ни один из этих методов сам не исполняет инструменты.
//! Исходная логика сохранена, тесты не запускались.

use async_trait::async_trait;
use std::sync::Arc;

use openai_dive::v1::resources::chat::{
    ChatCompletionFunction, ChatCompletionParameters, ChatCompletionParametersBuilder,
    ChatCompletionResponse, ChatCompletionTool, ChatCompletionToolChoice, ChatCompletionToolType,
    ChatMessage,
};

use crate::{
    provider::LlmError,
    tool::{
        call_fc_auto::ToolCallFunctionCallingAuto,
        call_fc_required::ToolCallFunctionCallingRequired,
        call_structured_output::ToolCallStructuredOutput, ToolBox,
    },
    LlmClient, ToolCallMethod, ToolDescription,
};

#[async_trait]
pub trait LlmToolCall {
    async fn chat_with_tools(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
        method: ToolCallMethod,
    ) -> Result<ChatCompletionResponse, LlmError>;
}

#[async_trait]
impl LlmToolCall for LlmClient {
    async fn chat_with_tools(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
        method: ToolCallMethod,
    ) -> Result<ChatCompletionResponse, LlmError> {
        // Явная диспетчеризация выбранной стратегии.
        match method {
            ToolCallMethod::Auto => self.chat_with_tools_try_all(request, tools).await,
            ToolCallMethod::FunctionCall => self.chat_with_tools_fc_auto(request, tools).await,
            ToolCallMethod::FunctionCallRequired => {
                self.chat_with_tools_fc_required(request, tools).await
            }
            ToolCallMethod::StructuredOutput => self.chat_with_tools_so(request, tools).await,
            ToolCallMethod::Parsing => Err(LlmError::from("method not supported")),
        }
    }
}

#[async_trait]
pub trait ToolCallAuto {
    async fn chat_with_tools_try_all(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
    ) -> Result<ChatCompletionResponse, LlmError>;
}

#[async_trait]
impl ToolCallAuto for LlmClient {
    async fn chat_with_tools_try_all(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
    ) -> Result<ChatCompletionResponse, LlmError> {
        // Любой Ok завершает fallback, даже если в ответе нет tool calls.
        // Вторая стратегия получает копию исходного запроса.
        if let Ok(result) = self.chat_with_tools_fc_auto(request.clone(), tools).await {
            return Ok(result);
        }

        if let Ok(result) = self
            .chat_with_tools_fc_required(request.clone(), tools)
            .await
        {
            return Ok(result);
        }

        // Последняя стратегия получает оригинал; предыдущие ошибки не сохранены.
        self.chat_with_tools_so(request, tools).await
    }
}
