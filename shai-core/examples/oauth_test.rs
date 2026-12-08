//! # Урок 160. OAuth-практикум: токен доступа и срок действия
//!
//! Этот пример вызывает signin_oauth из tools/mcp/mcp_oauth.rs.
//! #[tokio::main] создаёт runtime, match ожидает результат
//! асинхронного процесса авторизации. Конкретный URL задан
//! в исходнике; его доступность здесь не проверялась.
//! Реальный запуск может открыть браузер, обратиться к
//! внешнему сервису и запросить согласие пользователя.
//!
//! При Ok(token) программа печатает сообщение об успехе,
//! полное значение access_token и его длину.
//! Это чувствительный bearer credential: его раскрытие может
//! позволить другой стороне использовать выданные полномочия.
//! Не публикуйте вывод этого примера и не запускайте его
//! с реальной учётной записью для простого чтения учебника.
//! Для безопасной диагностики достаточно подтверждения
//! наличия токена без его значения. Здесь код не исправляется.
//! String::len() считает байты, не Unicode char.
//!
//! expires_at — Option абсолютного времени в секундах.
//! SystemTime::now().duration_since(UNIX_EPOCH).unwrap()
//! получает текущее время после эпохи, as_secs() — целые секунды,
//! as i64 приводит тип. unwrap может panic при часах до эпохи.
//! Вычитание now из expires_at даёт оставшийся интервал,
//! который может быть отрицательным для истёкшего токена.
//! Отсутствие expires_at означает неизвестный срок в данных,
//! а не доказательство бессрочной действительности ключа.
//! Функция не проверяет scope, аудиторию или отзыв токена.
//!
//! При Err печатается причина, process::exit(1) завершает
//! процесс с ненулевым кодом без обычного возврата из main.
//! Это демонстрация авторизации, не unit-test и не проверка
//! всех свойств OAuth. В данном проходе OAuth не запускался,
//! реальные токены не получались и не выводились.

use shai_core::tools::mcp::mcp_oauth::signin_oauth;

#[tokio::main]
async fn main() {
    println!("🚀 Starting OAuth flow test...");

    match signin_oauth("https://mcp.eu.ovhcloud.com/").await {
        Ok(token) => {
            println!("✅ OAuth flow completed successfully!");
            // ВНИМАНИЕ: полный секрет выводится в терминал; не публикуйте лог.
            println!("🎫 Access Token: {}", token.access_token);
            println!("🔑 Token length: {} characters", token.access_token.len());
            if let Some(expires_at) = token.expires_at {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs() as i64;
                // Отрицательное значение означает, что срок по часам уже прошёл.
                let seconds_until_expiry = expires_at - now;
                println!("⏰ Token expires in {} seconds", seconds_until_expiry);
            } else {
                println!("⏰ Token has no expiration");
            }
        }
        Err(e) => {
            println!("❌ OAuth flow failed: {}", e);
            std::process::exit(1);
        }
    }
}
