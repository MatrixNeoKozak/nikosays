pub mod text;

use freshgram::{
    Value, call, edit_media, log, map, storage_delete, storage_get, storage_keys, storage_set,
    timer_clear, timer_set,
};

const TIMER_PREFIX: &str = "nikosays:";
const DEFAULT_LIFETIME: i64 = 60 * 5;
const MAX_LIFETIME: i64 = 7 * 24 * 3600;

fn init(_info: &Value) -> i32 {
    let _ = log("nikosays ready");
    recover();
    0
}

fn now() -> i64 {
    call("time.now", None)
        .ok()
        .and_then(|value| value.as_i64())
        .unwrap_or(0)
}

/// Ищет в тексте первую конструкцию `[[a, b, c]]` и возвращает (параметры, остаток текста).
fn parse_trigger(text: &str) -> Option<(Vec<&str>, &str)> {
    let start = text.find("[[")?;
    let after = &text[start + 2..];
    let end = after.find("]]")?;
    let params: Vec<&str> = after[..end].split(',').map(str::trim).collect();
    let rest = after[end + 2..].trim_start();
    Some((params, rest))
}

fn lifetime(params: &[&str]) -> i64 {
    params
        .get(1)
        .and_then(|part| part.parse().ok())
        .unwrap_or(DEFAULT_LIFETIME)
        .clamp(0, MAX_LIFETIME)
}

/// Ставит таймер, по которому картинка заменится текстовым файлом.
fn schedule(chat: i64, message: i64, text: &str, seconds: i64) {
    let id = format!("{}{}:{}", TIMER_PREFIX, chat, message);
    let expires = now() + seconds;
    let saved = map! {
        "chat" => chat,
        "message" => message,
        "text" => text,
        "expires" => expires,
    };
    if let Err(error) = storage_set(&id, saved) {
        let _ = log(&format!("can't remember {}: {:?}", id, error.kind));
        return;
    }
    set_timer(&id, seconds * 1000);
}

fn set_timer(id: &str, delay_ms: i64) {
    // Хост принимает только повторяющийся таймер: repeat=true, снимаем его на первом срабатывании.
    if let Err(error) = timer_set(id, delay_ms.max(1000), true) {
        let _ = log(&format!("can't set timer {}: {:?}", id, error.kind));
    }
}

/// 1-байтовый заглушка: хост отвергает пустые данные, поэтому картинка заменяется
/// на файл из одного байта, а весь текст уходит в подпись (caption) — не в раздел фото,
/// не в раздел файлов как текстовый документ.
/// Заменяет картинку на 1-байтовый файл с подписью — текст без параметров.
/// Убрать медиа из сообщения Telegram не умеет, поэтому картинка превращается в
/// пустой файл с текстом в подписи — одно действие, не засоряет секцию фото.
///
const EMPTY: &[u8; 1] = b" ";

fn restore(chat: i64, message: i64, text: &str) -> Result<(), freshgram::Error> {
    edit_media(chat, message, EMPTY.to_vec(), "nikotext.txt", text, "file")
}

/// После запуска клиента таймеры потеряны: доигрываем сохранённые сроки из storage.
fn recover() {
    let current = now();
    let Ok(keys) = storage_keys(TIMER_PREFIX, 1000) else {
        return;
    };
    for key in keys {
        let Some(saved) = storage_get(&key).ok().flatten() else {
            continue;
        };
        let chat = saved.get("chat").and_then(Value::as_i64).unwrap_or(0);
        let message = saved.get("message").and_then(Value::as_i64).unwrap_or(0);
        let text = saved.get("text").and_then(Value::as_str).unwrap_or("");
        let expires = saved.get("expires").and_then(Value::as_i64).unwrap_or(0);
        if expires <= 0 {
            continue;
        }
        if current >= expires {
            let _ = storage_delete(&key);
            if let Err(error) = restore(chat, message, text) {
                let _ = log(&format!("restore failed: {:?}", error.kind));
            }
        } else {
            set_timer(&key, (expires - current) * 1000);
        }
    }
}

fn expire(event: &Value) -> i32 {
    let Some(id) = event.get("id").and_then(Value::as_str) else {
        return 0;
    };
    if !id.starts_with(TIMER_PREFIX) {
        return 0;
    }
    let _ = timer_clear(id);
    let Some(saved) = storage_get(id).ok().flatten() else {
        return 0;
    };
    let _ = storage_delete(id);
    let chat = saved.get("chat").and_then(Value::as_i64).unwrap_or(0);
    let message = saved.get("message").and_then(Value::as_i64).unwrap_or(0);
    let text = saved.get("text").and_then(Value::as_str).unwrap_or("");
    match restore(chat, message, text) {
        Ok(()) => 0,
        Err(error) => {
            let _ = log(&format!("restore failed: {:?}", error.kind));
            1
        }
    }
}

fn event(event: &Value) -> i32 {
    if event.get("type").and_then(Value::as_str) == Some("timer") {
        return expire(event);
    }

    let text = event.get("text").and_then(Value::as_str).unwrap_or("");
    let chat = event.get("chat").and_then(Value::as_i64).unwrap_or(0);
    let message = event.get("id").and_then(Value::as_i64).unwrap_or(0);
    let outgoing = event.get("out").and_then(Value::as_bool).unwrap_or(false);

    let Some((params, rest)) = parse_trigger(text) else {
        return 0;
    };

    let _ = log(&format!(
        "chat {} msg {}: params {:?}, rest {:?}",
        chat, message, params, rest
    ));

    if !outgoing {
        return 0;
    }

    // let replacement = format!("args: {}\ntext: {}", params.join(", "), rest);
    let replacement = text::render(rest, params.first().copied().unwrap_or(""));
    match edit_media(chat, message, replacement, "nikotext.png", "", "auto") {
        Ok(()) => {
            let seconds = lifetime(&params);
            if seconds > 0 {
                schedule(chat, message, rest, seconds);
            }
            0
        }
        Err(error) => {
            let _ = log(&format!("edit failed: {:?}", error.kind));
            1
        }
    }
}

freshgram::plugin!(init = init, event = event);
