//! # Урок 67. OAuth 2.0: Authorization Code, PKCE и локальный callback
//!
//! OAuth делегирует доступ приложению через токен. Роли: пользователь,
//! клиент SHAI, сервер авторизации и сервер защищённого ресурса MCP.
//! Authorization Code flow получает короткоживущий код через браузер
//! и затем обменивает его на access token. PKCE связывает обмен
//! с секретным verifier, который создал клиент; challenge передаётся
//! при запросе авторизации. State защищает связывание callback
//! с инициированным сеансом. PKCE и state имеют разные назначения.
//! Этот файл реализует конкретный поток проекта, а не полный
//! универсальный OAuth-клиент для всех возможных серверов.
//!
//! ## Обнаружение и регистрация клиента
//!
//! ClientRegistrationRequest и Response используют serde для JSON.
//! Первый тип только Serialize, второй только Deserialize: направление
//! преобразования соответствует отправке и получению.
//! Vec<String> хранит список URI и типов разрешения/ответа.
//! Option<String> представляет необязательное имя/секрет клиента.
//! signin_oauth возвращает anyhow::Result<OAuthToken>: anyhow
//! позволяет объединять ошибки различных библиотек.
//!
//! Url::parse разбирает адрес. Из схемы и host_str собирается root_url,
//! затем адрес .well-known/oauth-authorization-server. Это упрощённый
//! способ discovery: он не сохраняет явный порт и путь исходного URL.
//! reqwest::Client выполняет запрос и десериализацию метаданных.
//! Поля authorization_endpoint, token_endpoint, registration_endpoint
//! извлекаются из динамического JSON; as_str даёт Option<&str>,
//! ok_or_else создаёт ошибку только при отсутствии строки.
//! Явной проверки HTTP-статуса через error_for_status здесь нет.
//! Доверенность discovery и согласованность адресов с ожидаемым
//! сервером авторизации необходимо проверять отдельно.
//!
//! TcpListener::bind с 127.0.0.1:0 просит ОС выбрать свободный порт
//! на loopback. local_addr извлекает фактический порт; drop освобождает
//! слушатель. Позднее Warp привязывается к тому же порту.
//! Между освобождением и повторным bind нет гарантии резервирования.
//! Динамическая регистрация передаёт callback URI серверу и получает
//! client_id и необязательный client_secret. BasicClient формируется
//! из адресов и идентификаторов; AuthType::RequestBody выбирает способ
//! передачи клиентских учётных данных при обмене.
//!
//! ## Авторизация пользователя
//!
//! PkceCodeChallenge::new_random_sha256 создаёт согласованную пару
//! challenge/verifier. CsrfToken::new_random генерирует state.
//! Библиотека oauth2 формирует URL авторизации. Запрашивается scope
//! "all": значение зависит от сервера, а принцип минимальных полномочий
//! требует проверять необходимость такого объёма доступа.
//! webbrowser::open открывает браузер; при ошибке печатается URL.
//!
//! Arc<Mutex<Option<AuthorizationCode>>> разделяет полученный код
//! между HTTP-обработчиком и ожидающей задачей. Здесь Mutex из std,
//! поскольку операции под блокировкой краткие и синхронные.
//! None::<AuthorizationCode> — явная подсказка типа для компилятора.
//! Warp Filter строит обработчик GET /callback, извлекает параметры
//! query в HashMap и передаёт общий Arc. move замыкание владеет
//! захваченными значениями, Arc::clone делит владение без копии кода.
//!
//! if let (Some(code), Some(state)) разбирает сразу два Option.
//! Сравнение state с сохранённым значением проверяет принадлежность
//! ответа текущему сеансу. При совпадении код помещается в Mutex.
//! Ошибочный callback формирует сообщение, но не завершает ожидание.
//! HTML формируется через format! из сырой строки; двойные фигурные
//! скобки представляют литеральные скобки CSS. Данные ошибки,
//! полученные извне, должны безопасно экранироваться при отображении
//! в HTML; отдельного экранирования здесь нет.
//!
//! ## Ожидание и обмен кода
//!
//! bind_with_graceful_shutdown создаёт локальный сервер, shutdown
//! Future периодически проверяет наличие кода. tokio::spawn запускает
//! сервер отдельно, основной цикл тоже проверяет код каждые 100 ms.
//! sleep уступает управление runtime. loop — выражение: break code
//! возвращает найденное значение. В этой реализации нет общего дедлайна
//! ожидания браузера, поэтому отказ пользователя может оставить
//! ожидание незавершённым. abort запрашивает остановку задачи сервера;
//! это не то же самое, что дождаться корректного завершения ответа.
//!
//! exchange_code(...).set_pkce_verifier(...) передаёт код и verifier
//! в токеновый запрос. .await? возвращает ошибку обмена вызывающему.
//! expires_in — необязательная длительность, из неё вычисляется
//! абсолютный срок в секундах Unix. В OAuthToken сохраняется access_token
//! и срок, но не refresh token. Секреты не следует выводить в логи.
//!
//! Важные темы защитного аудита: доверие к метаданным и endpoint,
//! минимальные scope, хранение токена, ограничение времени callback,
//! непрерывное резервирование loopback-порта, обработка ошибок и
//! безопасный HTML. Комментарии описывают текущее состояние,
//! не меняя реализацию или настройки OAuth.

use super::mcp_config::OAuthToken;
use oauth2::{
    basic::BasicClient, reqwest::async_http_client, url::Url, AuthType, AuthUrl, AuthorizationCode,
    ClientId, ClientSecret, CsrfToken, PkceCodeChallenge, RedirectUrl, Scope, TokenResponse,
    TokenUrl,
};
use reqwest;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use warp::Filter;

#[derive(Serialize)]
// Поля исходящего JSON динамической регистрации.
struct ClientRegistrationRequest {
    redirect_uris: Vec<String>,
    client_name: Option<String>,
    grant_types: Vec<String>,
    response_types: Vec<String>,
}

#[derive(Deserialize)]
// Тип для десериализации ответа сервера регистрации.
struct ClientRegistrationResponse {
    client_id: String,
    client_secret: Option<String>,
}

pub async fn signin_oauth(base_url: &str) -> anyhow::Result<OAuthToken> {
    // Extract the root domain for .well-known endpoint (OAuth standard)
    // Синтаксический разбор URL; не проверка доверия серверу.
    let url = Url::parse(base_url)?;
    let root_url = format!("{}://{}", url.scheme(), url.host_str().unwrap_or(""));
    let well_known_url = format!("{}/.well-known/oauth-authorization-server", root_url);

    let client = reqwest::Client::new();
    // Динамический JSON метаданных; обязательные поля проверяются ниже.
    let oauth_metadata: serde_json::Value =
        client.get(&well_known_url).send().await?.json().await?;

    let auth_endpoint = oauth_metadata["authorization_endpoint"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("No authorization_endpoint in OAuth metadata"))?;

    let token_endpoint = oauth_metadata["token_endpoint"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("No token_endpoint in OAuth metadata"))?;

    let registration_endpoint = oauth_metadata["registration_endpoint"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("No registration_endpoint in OAuth metadata"))?;

    // Нулевой порт позволяет ОС выбрать свободный loopback-порт.
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    // Освобождаем ресурс; порт больше не зарезервирован этим listener.
    drop(listener);

    let callback_url = format!("http://127.0.0.1:{}/callback", port);

    // Подготавливаем описание клиента и разрешённый redirect URI.
    let registration_request = ClientRegistrationRequest {
        redirect_uris: vec![callback_url.clone()],
        client_name: Some("Shai MCP Client".to_string()),
        grant_types: vec!["authorization_code".to_string()],
        response_types: vec!["code".to_string()],
    };

    let reg_response: ClientRegistrationResponse = client
        .post(registration_endpoint)
        .json(&registration_request)
        .send()
        .await?
        .json()
        .await?;

    let client_id = ClientId::new(reg_response.client_id);
    let client_secret = reg_response.client_secret.map(ClientSecret::new);

    let oauth_client = BasicClient::new(
        client_id,
        client_secret,
        AuthUrl::new(auth_endpoint.to_string())?,
        Some(TokenUrl::new(token_endpoint.to_string())?),
    )
    .set_redirect_uri(RedirectUrl::new(callback_url)?)
    .set_auth_type(AuthType::RequestBody);

    // Связанная пара PKCE; verifier понадобится при обмене кода.
    let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
    // Библиотека формирует URL и случайный state данного сеанса.
    let (auth_url, csrf_token) = oauth_client
        .authorize_url(CsrfToken::new_random)
        .set_pkce_challenge(pkce_challenge)
        .add_scope(Scope::new("all".to_string()))
        .url();

    if webbrowser::open(auth_url.as_str()).is_err() {
        println!("Please open this URL in your browser: {}", auth_url);
    }

    // Общее хранилище кода до получения callback.
    let code_store = Arc::new(Mutex::new(None::<AuthorizationCode>));
    let csrf_store = csrf_token.secret().to_string();

    // Замыкание клонирует Arc, сохраняя общее состояние.
    let code_store_filter = warp::any().map({
        let code_store = Arc::clone(&code_store);
        move || Arc::clone(&code_store)
    });

    // Композиция фильтров: HTTP-метод, путь, query и состояние.
    let routes = warp::get()
        .and(warp::path("callback"))
        .and(warp::query::<std::collections::HashMap<String, String>>())
        .and(code_store_filter)
        .map({
            let csrf_store = csrf_store.clone();
            move |query: std::collections::HashMap<String, String>, code_store: Arc<Mutex<_>>| {
                let response = if let (Some(code), Some(state)) = (query.get("code"), query.get("state")) {
                    // Проверяем связь callback с начатым запросом авторизации.
                    if state == &csrf_store {
                        let mut lock = code_store.lock().unwrap();
                        *lock = Some(AuthorizationCode::new(code.to_string()));
                        "✅ Authorization successful! You can close this tab now.".to_string()
                    } else {
                        "❌ Invalid state parameter. Authorization failed.".to_string()
                    }
                } else if let Some(error) = query.get("error") {
                    format!("❌ Authorization failed: {}", error)
                } else {
                    "❌ Missing required parameters.".to_string()
                };

                // Представление результата в браузере; входные строки требуют экранирования.
                warp::reply::html(format!(
                    r#"<!DOCTYPE html>
                    <html>
                    <head>
                        <title>SHAI</title>
                        <style>
                            * {{ margin: 0; padding: 0; box-sizing: border-box; }}
                            body {{ 
                                background: linear-gradient(135deg, #667eea 0%, #f093fb 100%);
                                font-family: 'Monaco', 'Menlo', 'Consolas', monospace;
                                height: 100vh;
                                display: flex;
                                align-items: center;
                                justify-content: center;
                                padding: 20px;
                            }}
                            .terminal {{ 
                                background: #1a1a1a;
                                border: 2px solid #444;
                                border-radius: 8px;
                                padding: 30px;
                                box-shadow: 0 8px 32px rgba(0,0,0,0.3);
                                max-width: 600px;
                            }}
                            .logo {{ 
                                color: #f9e79f;
                                font-size: 0.8rem;
                                line-height: 1;
                                white-space: pre;
                                margin-bottom: 20px;
                                margin-left: -10px;
                                font-family: 'SF Mono', 'Monaco', 'Inconsolata', 'Roboto Mono', 'Source Code Pro', 'Menlo', 'Consolas', monospace;
                            }}
                            .command {{ 
                                color: #ecf0f1;
                                font-size: 0.9rem;
                                margin-top: 10px;
                                margin-left: 10px;
                            }}
                            .prompt {{ color: #f9e79f; }}
                            .divider {{
                                color: #d946ef;
                                font-size: 0.8rem;
                                margin: 15px 0;
                                opacity: 0.7;
                            }}
                        </style>
                    </head>
                    <body>
                        <div class="terminal">
                            <div class="divider">/////////////////////////////////////////////////////</div>
                            <div class="logo">  
  ███╗      ███████╗██╗  ██╗ █████╗ ██╗
  ╚═███╗    ██╔════╝██║  ██║██╔══██╗██║
     ╚═███  ███████╗███████║███████║██║
    ███╔═╝  ╚════██║██╔══██║██╔══██║██║
  ███╔═╝    ███████║██║  ██║██║  ██║██║
  ╚══╝      ╚══════╝╚═╝  ╚═╝╚═╝  ╚═╝╚═╝
                            </div>
                            <div class="divider">/////////////////////////////////////////////////////</div>
                            <div class="command"><span class="prompt">></span> {}</div>
                        </div>
                    </body>
                    </html>"#,
                    response.replace("✅ ", "").replace("❌ ", "")
                ))
            }
        });

    // Первое значение кортежа отбрасывается, Future сервера сохраняется.
    let (_, server) = warp::serve(routes).bind_with_graceful_shutdown(([127, 0, 0, 1], port), {
        let code_store = Arc::clone(&code_store);
        async move {
            loop {
                if code_store.lock().unwrap().is_some() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        }
    });

    // Запускаем обработку callback отдельно от основного ожидания.
    let server_handle = tokio::spawn(server);

    // break со значением превращает loop в выражение с итоговым кодом.
    let auth_code = loop {
        if let Some(code) = code_store.lock().unwrap().clone() {
            break code;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    };

    // Запрос остановки задачи, без отдельного ожидания её завершения.
    server_handle.abort();

    // Обмен кода с использованием исходного PKCE verifier.
    let token_response = oauth_client
        .exchange_code(auth_code)
        .set_pkce_verifier(pkce_verifier)
        .request_async(async_http_client)
        .await?;

    // Calculate expiration time
    // Преобразуем относительную длительность в абсолютный timestamp.
    let expires_at = token_response.expires_in().map(|duration| {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        now + duration.as_secs() as i64
    });

    // Возвращаем токен вызывающему, не выводя его в ответ браузера.
    Ok(OAuthToken {
        access_token: token_response.access_token().secret().to_string(),
        expires_at,
    })
}
