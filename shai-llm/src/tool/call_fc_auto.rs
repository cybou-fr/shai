//! # Урок 136. Нативный Function Calling Auto
//!
//! FunctionCallingAutoBuilder расширяет внешний тип
//! ChatCompletionParametersBuilder. &mut self позволяет менять
//! его поля, возвращаемый &mut Self поддерживает цепочку методов.
//! with_function_calling_auto получает &ToolBox — заимствование
//! списка описаний, а не передача владения реализациями.
//!
//! Если toolbox пуст, функция возвращает self без добавления
//! tools и tool_choice. Это не очищает уже существующие поля
//! builder, но в текущем вызывающем коде builder новый.
//! Для непустого списка iter().map преобразует каждое описание
//! в ChatCompletionTool. r#type — raw identifier для слова type,
//! зарезервированного в Rust. ChatCompletionToolType::Function
//! сериализуется в тип функции внешнего протокола.
//! ChatCompletionFunction содержит name, Some(description)
//! и parameters, то есть JSON Schema аргументов.
//! collect::<Vec<_>>() собирает итератор в вектор с типом элементов,
//! выводимым компилятором. to_string на уже владеющих String
//! создаёт лишнюю копию; это возможная оптимизация, не ошибка.
//!
//! tool_choice=Auto позволяет модели либо ответить текстом,
//! либо предложить вызов. Даже наличие tools не гарантирует
//! их выбор, правильность параметров или исполнение.
//! Инструмент возвращается как данные для управляющего слоя.
//!
//! ## Выполнение запроса
//!
//! ToolCallFunctionCallingAuto — асинхронный extension trait.
//! chat_with_tools_fc_auto строит новый request из model и
//! копии messages, добавляет tools и фиксирует temperature=0.3.
//! Это не дополнение исходного запроса на месте:
//! исходные temperature, max_tokens, max_completion_tokens,
//! response_format, stream и другие настройки не переносятся.
//! Следовательно, даже если CoderBrain передал context.temperature,
//! на этом пути фактически используется 0.3.
//!
//! build() возвращает Result. map_err превращает ошибку в строку
//! и затем в общий LlmError. self.chat(request.clone()).await
//! использует общий retry и нормализацию клиента.
//! Затем ошибка ещё раз преобразуется в строковый LlmError:
//! типизированные сведения об ошибке могут потеряться для
//! вызывающего уровня, хотя внутри chat они использовались.
//!
//! Полученный ответ возвращается без локальной проверки choices,
//! названия инструмента или аргументов по JSON Schema.
//! Данный метод не вызывает инструмент, а только получает
//! решение LLM. Реальная авторизация и проверка параметров
//! выполняются за пределами этого адаптера.
//! Код сохранён; реальные запросы не выполнялись.

use async_trait::async_trait;
use std::sync::Arc;

use openai_dive::v1::resources::chat::{
    ChatCompletionFunction, ChatCompletionParameters, ChatCompletionParametersBuilder,
    ChatCompletionResponse, ChatCompletionTool, ChatCompletionToolChoice, ChatCompletionToolType,
    ChatMessage,
};

use crate::{provider::LlmError, tool::ToolBox, LlmClient, ToolDescription};

pub trait FunctionCallingAutoBuilder {
    fn with_function_calling_auto(&mut self, tools: &ToolBox) -> &mut Self;
}

impl FunctionCallingAutoBuilder for ChatCompletionParametersBuilder {
    fn with_function_calling_auto(&mut self, tools: &ToolBox) -> &mut Self {
        // Не добавляем tool_choice при пустом списке.
        if tools.is_empty() {
            return self; // No tools to register — don't set tool_choice either
        }
        self.tools(
            tools
                .iter()
                // Переводим описание Rust-инструмента в структуру API.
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
        // Модель может выбрать обычный ответ без инструмента.
        .tool_choice(ChatCompletionToolChoice::Auto)
    }
}

#[async_trait]
pub trait ToolCallFunctionCallingAuto {
    async fn chat_with_tools_fc_auto(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
    ) -> Result<ChatCompletionResponse, LlmError>;
}

#[async_trait]
impl ToolCallFunctionCallingAuto for LlmClient {
    async fn chat_with_tools_fc_auto(
        &self,
        request: ChatCompletionParameters,
        tools: &ToolBox,
    ) -> Result<ChatCompletionResponse, LlmError> {
        // Новый builder не сохраняет все параметры исходного запроса.
        let request = ChatCompletionParametersBuilder::default()
            .model(&request.model)
            .messages(request.messages.clone())
            .with_function_calling_auto(tools)
            // Фиксированная температура заменяет исходное значение.
            .temperature(0.3f32)
            .build()
            .map_err(|e| LlmError::from(e.to_string()))?;

        let response = self
            .chat(request.clone())
            .await
            .map_err(|e| LlmError::from(e.to_string()))?;

        // Возвращаем решение модели, не выполняя инструменты.
        Ok(response)
    }
}
