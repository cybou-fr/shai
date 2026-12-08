//! # Урок 23. Процедурный макрос #[tool]: Rust, который генерирует Rust
//!
//! Процедурный макрос — функция компилятора, преобразующая поток токенов
//! в другой поток токенов при сборке. Он не выполняет запросы к LLM во
//! время генерации кода. Этот атрибутный макрос оборачивает impl инструмента
//! и создаёт реализации ToolDescription и Tool, сохраняя исходный impl.
//!
//! ## Синтаксическое дерево
//!
//! proc_macro::TokenStream — интерфейс компилятора; proc_macro2 даёт
//! аналогичный тип, удобный вне непосредственного вызова макроса.
//! use ... as TokenStream2 вводит локальный псевдоним имени. syn разбирает
//! токены в AST (абстрактное синтаксическое дерево), quote! строит токены
//! по шаблону. parse_macro_input!(input as ItemImpl) ожидает именно impl.
//! syn::Result<T> — Result с ошибкой syn; to_compile_error преобразует
//! диагностику в токены compile_error!, понятные компилятору.
//!
//! tool_impl преобразует аргументы в String, ищет name, description,
//! capabilities и извлекает значения ручными строковыми операциями.
//! find возвращает байтовый индекс Option<usize>; срез [a..b] использует
//! байтовые границы UTF-8. Такой разбор не равен полноценному парсеру
//! литералов Rust, поэтому важны тесты пустых и сложных аргументов.
//! ok_or_else создаёт ошибку только при None, оператор ? возвращает её.
//!
//! CARGO_PKG_NAME используется для выбора crate или ::shai_core в
//! генерируемых путях. #crate_name внутри quote! интерполирует токены,
//! а не вставляет текст в строковый литерал. Макрос находит execute
//! и execute_preview среди элементов impl. FnArg::Receiver означает
//! self, FnArg::Typed — параметр с типом; второй обычный параметр
//! интерпретируется как токен отмены по позиции, а не по проверке типа.
//!
//! ## Генерация
//!
//! capabilities превращаются в элементы ToolCapability. В текущем коде
//! неизвестное имя получает Read без фактической диагностики, несмотря
//! на английский комментарий о предупреждении. Для защитного слоя
//! предпочтительна строгая валидация вместо молчаливой подстановки.
//! #(#perm_variants),* — повторение quote!: вставить элементы через запятую.
//! Пустой список представлен &[].
//!
//! execute_impl генерирует адаптер с единым интерфейсом отмены; если
//! исходный метод не принимает токен, адаптер его не передаёт.
//! <Self>::execute вызывает собственный метод инструмента.
//! execute_preview генерируется только если найден исходный метод.
//!
//! В сгенерированном ToolDescription создаётся JSON Schema параметров
//! через schemars. fix_schema рекурсивно обрабатывает JSON-объекты,
//! удаляет метаданные и преобразует некоторые nullable-типы, вычисляя
//! required. Это не универсальный нормализатор JSON Schema: рекурсия
//! не обходит произвольные массивы, а исходные правила required могут
//! отличаться от вычисленных. Проверять совместимость на реальных типах.
//! Сгенерированный Tool задаёт ассоциированный type Params, список
//! возможностей &'static [...] и async-адаптеры.
//!
//! Проверка для обучения: изучить shai-core/src/tools/types.rs, затем
//! выбрать один builtin с #[tool] и сопоставить исходный impl с шаблоном.
//! cargo expand может показать развёртку, если установлен отдельно.
//! Макрос не является самостоятельным механизмом авторизации.

extern crate proc_macro;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{parse_macro_input, FnArg, ItemImpl, PatType};

// Компилятор вызывает эту функцию при встрече атрибута #[tool(...)].
#[proc_macro_attribute]
pub fn tool(args: TokenStream, input: TokenStream) -> TokenStream {
    // AST impl-блока либо ранняя диагностика синтаксической ошибки.
    let input = parse_macro_input!(input as ItemImpl);

    // Преобразуем аргументы в текст; результат — токены или compile_error!.
    match tool_impl(args.to_string(), input) {
        Ok(tokens) => tokens.into(),
        Err(err) => err.to_compile_error().into(),
    }
}

fn tool_impl(args: String, input: ItemImpl) -> syn::Result<TokenStream2> {
    let mut name = None;
    let mut description = None;
    let mut capabilities = None;

    // Robust parsing for name = "..." and description = "..."
    // trim возвращает срез &str, а не новую String.
    let args_clean = args.trim();

    // Handle complex descriptions with commas by finding name and description sections
    if let Some(name_start) = args_clean.find("name") {
        if let Some(name_eq) = args_clean[name_start..].find('=') {
            let after_eq = &args_clean[name_start + name_eq + 1..].trim();
            if let Some(quote_end) = after_eq[1..].find('"') {
                let name_value = &after_eq[1..quote_end + 1];
                name = Some(name_value.to_string());
            }
        }
    }

    if let Some(desc_start) = args_clean.find("description") {
        if let Some(desc_eq) = args_clean[desc_start..].find('=') {
            let after_eq = &args_clean[desc_start + desc_eq + 1..].trim();
            if let Some(quote_end) = after_eq[1..].find('"') {
                let desc_value = &after_eq[1..quote_end + 1];
                description = Some(desc_value.to_string());
            }
        }
    }

    if let Some(perm_start) = args_clean.find("capabilities") {
        if let Some(perm_eq) = args_clean[perm_start..].find('=') {
            let after_eq = &args_clean[perm_start + perm_eq + 1..].trim();
            if after_eq.starts_with('[') {
                if let Some(bracket_end) = after_eq.find(']') {
                    let perm_value = &after_eq[1..bracket_end];
                    capabilities = Some(perm_value.to_string());
                }
            }
        }
    }

    // Обязательный атрибут: None превращается в диагностическую ошибку.
    let name =
        name.ok_or_else(|| syn::Error::new_spanned(&input, "Missing required 'name' attribute"))?;

    let description = description.ok_or_else(|| {
        syn::Error::new_spanned(&input, "Missing required 'description' attribute")
    })?;

    let capabilities = capabilities.unwrap_or_else(|| "".to_string());

    // Use CARGO_PKG_NAME to detect if we're inside shai-core or external
    let pkg_name = std::env::var("CARGO_PKG_NAME").unwrap_or_default();
    let crate_name = if pkg_name == "shai-core" || pkg_name == "shai_core" {
        quote! { crate }
    } else {
        quote! { ::shai_core }
    };

    // Заимствуем AST типа, для которого будет сгенерирован impl.
    let self_ty = &input.self_ty;

    // Find the execute method and extract parameter type
    let mut execute_method = None;
    let mut execute_preview_method = None;
    let mut param_type = None;
    let mut has_cancel_token = false;

    // Обходим элементы impl по ссылкам, не уничтожая исходное дерево.
    for item in &input.items {
        if let syn::ImplItem::Fn(method) = item {
            if method.sig.ident == "execute" {
                execute_method = Some(method);

                // Extract parameter type by position: &self, params, [optional cancel_token]
                let mut param_index = 0;
                for input in &method.sig.inputs {
                    match input {
                        // Receiver — self; не считаем его пользовательским параметром.
                        FnArg::Receiver(_) => {
                            // Skip &self
                            continue;
                        }
                        FnArg::Typed(PatType { ty, .. }) => {
                            if param_index == 0 {
                                // First non-self parameter is params
                                param_type = Some(ty.as_ref());
                            // Здесь проверяется позиция, но не конкретный тип параметра.
                            } else if param_index == 1 {
                                // Second non-self parameter is cancel_token
                                has_cancel_token = true;
                            }
                            param_index += 1;
                        }
                    }
                }
            } else if method.sig.ident == "execute_preview" {
                execute_preview_method = Some(method);
            }
        }
    }

    let execute_method = execute_method
        .ok_or_else(|| syn::Error::new_spanned(&input, "Expected an 'execute' method"))?;

    let param_type = param_type.ok_or_else(|| {
        syn::Error::new_spanned(
            execute_method,
            "Expected 'execute' method to have a 'params' parameter",
        )
    })?;

    // Parse capabilities into a vector of Capability enum variants
    // Обе ветви создают TokenStream2, а не реальные значения Capability.
    let capabilities_tokens = if capabilities.is_empty() {
        quote! { &[] }
    } else {
        let perms: Vec<&str> = capabilities
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let perm_variants: Vec<_> = perms
            .iter()
            .map(|p| {
                let p_clean = p.trim();
                match p_clean {
                    "Read" => quote! { #crate_name::tools::ToolCapability::Read },
                    "Write" => quote! { #crate_name::tools::ToolCapability::Write },
                    "Network" => quote! { #crate_name::tools::ToolCapability::Network },
                    "ToolCapability::Read" => quote! { #crate_name::tools::ToolCapability::Read },
                    "ToolCapability::Write" => quote! { #crate_name::tools::ToolCapability::Write },
                    "ToolCapability::Network" => {
                        quote! { #crate_name::tools::ToolCapability::Network }
                    }
                    _ => {
                        // Default fallback, but emit warning in generated code
                        quote! { #crate_name::tools::ToolCapability::Read }
                    }
                }
            })
            .collect();
        // Повторение quote! вставляет список токенов с разделителем-запятой.
        quote! { &[#(#perm_variants),*] }
    };

    // Generate execute_preview method if user provided one
    // Условная генерация происходит при компиляции, не при вызове инструмента.
    let execute_preview_impl = if execute_preview_method.is_some() {
        quote! {
            async fn execute_preview(&self, parameters: Self::Params) -> Option<#crate_name::tools::ToolResult> {
                <Self>::execute_preview(self, parameters).await
            }
        }
    } else {
        quote! {}
    };

    // Generate the execute implementation based on whether user method has cancel_token
    // Два шаблона адаптера к одному контракту Tool.
    let execute_impl = if has_cancel_token {
        quote! {
            async fn execute(&self, parameters: Self::Params, cancel_token: Option<tokio_util::sync::CancellationToken>) -> #crate_name::tools::ToolResult {
                <Self>::execute(self, parameters, cancel_token).await
            }
        }
    } else {
        quote! {
            async fn execute(&self, parameters: Self::Params, cancel_token: Option<tokio_util::sync::CancellationToken>) -> #crate_name::tools::ToolResult {
                <Self>::execute(self, parameters).await
            }
        }
    };

    // Шаблон итогового Rust: интерполяция #input сохраняет исходный impl.
    let expanded = quote! {
        #input

        // Implement ToolDescription trait from shai-llm
        impl shai_llm::ToolDescription for #self_ty {
            fn name(&self) -> String {
                #name.to_string()
            }

            fn description(&self) -> String {
                #description.to_string()
            }

            fn group(&self) -> Option<&str> {
                Some("builtin")
            }

            fn parameters_schema(&self) -> serde_json::Value {
                use schemars::schema_for;
                let schema = schema_for!(#param_type);
                let mut schema_value = serde_json::to_value(schema).unwrap_or_default();

                // Transform schema for better OpenAI API compatibility
                // Convert "type": ["integer", "null"] to "type": "integer" and handle required fields
                // Это тело функции попадёт в сгенерированный код, а не выполнится здесь.
                fn fix_schema(schema: &mut serde_json::Value) {
                    if let serde_json::Value::Object(obj) = schema {
                        // Remove JSON Schema metadata fields that LLM APIs don't expect
                        obj.remove("$schema");
                        obj.remove("title");

                        // Handle properties object
                        if let Some(serde_json::Value::Object(properties)) = obj.get_mut("properties") {
                            let mut required_fields = Vec::new();

                            for (field_name, field_schema) in properties.iter_mut() {
                                if let serde_json::Value::Object(field_obj) = field_schema {
                                    // Check if this field has union type with null
                                    if let Some(serde_json::Value::Array(types)) = field_obj.get("type") {
                                        if types.len() == 2 {
                                            let has_null = types.iter().any(|t| t == "null");
                                            let non_null_type = types.iter().find(|t| *t != "null");

                                            if has_null && non_null_type.is_some() {
                                                // Replace union type with single type
                                                field_obj.insert("type".to_string(), non_null_type.unwrap().clone());
                                                // Don't add to required fields (it's optional)
                                            } else {
                                                // Field is required
                                                required_fields.push(serde_json::Value::String(field_name.clone()));
                                            }
                                        } else {
                                            // Single type, field is required
                                            required_fields.push(serde_json::Value::String(field_name.clone()));
                                        }
                                    } else if field_obj.get("type").is_some() {
                                        // Single type, field is required
                                        required_fields.push(serde_json::Value::String(field_name.clone()));
                                    }

                                    // Recursively handle nested objects
                                    fix_schema(field_schema);
                                }
                            }

                            // Set required fields (only non-optional ones)
                            if !required_fields.is_empty() {
                                obj.insert("required".to_string(), serde_json::Value::Array(required_fields));
                            }
                        }

                        // Recursively handle other nested objects
                        for (_, value) in obj.iter_mut() {
                            if let serde_json::Value::Object(_) = value {
                                fix_schema(value);
                            }
                        }
                    }
                }

                fix_schema(&mut schema_value);
                schema_value
            }
        }

        // Implement Tool trait from shai-core
        #[async_trait::async_trait]
        impl #crate_name::tools::Tool for #self_ty {
            // Ассоциированный тип связывает реализацию Tool с типом параметров.
            type Params = #param_type;

            fn capabilities(&self) -> &'static [#crate_name::tools::ToolCapability] {
                #capabilities_tokens
            }

            #execute_impl

            #execute_preview_impl
        }

    };

    // Возвращаем сгенерированные токены компилятору.
    Ok(expanded)
}
