//! Сценарии Gemini: ролик бойца (Veo) и картинка по образцам (Nano Banana), а также правка
//! последней картинки в том же чате.
//!
//! Ролик: заготовка art/2d/<боец>/video/ref.png, текст — из tools/sprites/video_prompts.json
//! (шаблон клипа + общий хвост); ложится в art/2d/<боец>/video/<клип>.mp4, прежний — в <клип>_prev.mp4.
//! Картинка: 9:16, текст из файла, образцы — файлы; сохраняется полный размер (2K).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::{Bidi, Res, click, download, type_text, wait};

const PROMPTS: &str = "tools/sprites/video_prompts.json";

pub fn video(b: &mut Bidi, unit: &str, clip: &str) -> Res<String> {
    let dir = Path::new("art/2d").join(unit).join("video");
    let reference = dir.join("ref.png");
    if !reference.exists() {
        return Err(format!("нет {}: python3 tools/sprites/video_ref.py {unit}", reference.display()));
    }
    let text = prompt(unit, clip)?;
    new_request(b, "Create video", &[reference], &text, 600)?;
    let out = dir.join(format!("{clip}.mp4"));
    if out.exists() {
        std::fs::rename(&out, dir.join(format!("{clip}_prev.mp4"))).map_err(|e| e.to_string())?;
    }
    download(b, "text:Download video", &out)
}

/// `gemini-image <выход.png> <файл с текстом> [образцы…]` — новый чат.
pub fn image(b: &mut Bidi, out: &str, prompt_file: &str, refs: &[String]) -> Res<String> {
    let text = read_prompt(prompt_file)?;
    let refs: Vec<PathBuf> = refs.iter().map(PathBuf::from).collect();
    new_request(b, "Create image", &refs, &text, 300)?;
    download(b, "text:Download full size image", Path::new(out))
}

/// `gemini-edit <выход.png> <файл с текстом>` — правка в открытом чате (образцы уже в нём).
pub fn edit(b: &mut Bidi, out: &str, prompt_file: &str) -> Res<String> {
    let text = read_prompt(prompt_file)?;
    send_and_wait(b, &text, 300)?;
    download(b, "text:Download full size image", Path::new(out))
}

fn read_prompt(file: &str) -> Res<String> {
    let t = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    // Перевод строки — это Enter, он отправил бы сообщение раньше времени.
    Ok(t.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Новый чат: инструмент, формат 9:16, образцы, текст, ожидание ответа.
fn new_request(b: &mut Bidi, tool: &str, refs: &[PathBuf], text: &str, secs: u64) -> Res<()> {
    b.cmd("browsingContext.navigate", json!({"context": b.tab, "url": "https://gemini.google.com/app", "wait": "complete"}))?;
    wait(b, "document.querySelector('.ql-editor')", 30)?;

    // Инструмент неактивен — значит, исчерпан лимит.
    open_tools(b)?;
    let state = b.eval(&format!(
        "(() => {{ const e = [...document.querySelectorAll('gem-menu-item')].find(e => e.innerText.trim() === {}); \
         return e ? (e.getAttribute('aria-disabled') === 'true' || !e.classList.contains('lm-enabled') ? 'off' : 'on') : 'none' }})()",
        json!(tool)
    ))?;
    match state.as_str() {
        "\"on\"" => {}
        "\"off\"" => return Err(format!("ЛИМИТ: {tool} неактивна, ждём сброса")),
        _ => return Err(format!("в меню нет {tool} — Gemini поменял интерфейс")),
    }
    click(b, &format!("text:{tool}"))?;
    settle();
    // Лимит бывает и таким: пункт меню активен, но в режиме инструмента ввод отключён.
    std::thread::sleep(Duration::from_millis(1200));
    if b.eval("!!document.querySelector('button[aria-label=\"Upload & tools\"]')?.disabled")? == "true" {
        return Err(format!("ЛИМИТ: {tool} — ввод отключён, ждём сброса"));
    }
    let ratio = "document.querySelector('[aria-label^=\"Aspect ratio\"]')";
    wait(b, ratio, 15)?;
    if !b.eval(&format!("{ratio}.ariaLabel"))?.contains("9:16") {
        click(b, "[aria-label^=\"Aspect ratio\"]")?;
        wait(b, "[...document.querySelectorAll('gem-menu-item, [role=menuitem], [role=menuitemradio]')].some(e => e.innerText.includes('9:16'))", 10)?;
        settle();
        click(b, "text:9:16")?;
        settle();
        if !b.eval(&format!("{ratio}.ariaLabel"))?.contains("9:16") {
            return Err("не переключился формат 9:16".into());
        }
    }

    // Файловые поля есть только при открытом меню; после загрузки меню закрывается.
    for (n, r) in refs.iter().enumerate() {
        open_tools(b)?;
        let el = b.element("input[type=file][accept^=\"image/\"]")?;
        let file = std::fs::canonicalize(r).map_err(|e| format!("{}: {e}", r.display()))?;
        b.cmd("input.setFiles", json!({"context": b.tab, "element": el, "files": [file]}))?;
        wait(b, &format!("[...document.querySelectorAll('img')].filter(i => i.src.startsWith('blob:') && i.offsetParent).length >= {}", n + 1), 30)?;
    }
    send_and_wait(b, text, secs)
}

/// Отправить текст и дождаться нового ответа: картинка, ролик или отказ (лимит, нагрузка, правила).
fn send_and_wait(b: &mut Bidi, text: &str, secs: u64) -> Res<()> {
    let before: usize = b.eval("document.querySelectorAll('model-response').length")?.parse().unwrap_or(0);
    click(b, ".ql-editor")?;
    type_text(b, text)?;
    click(b, "button[aria-label=\"Send message\"]")?;
    let done = wait(
        b,
        &format!(
            "(() => {{ const rs = document.querySelectorAll('model-response'); if (rs.length <= {before}) return null; \
             const r = rs[rs.length - 1]; const v = r.querySelector('video'); if (v && v.src) return 'ok'; \
             if ([...r.querySelectorAll('img')].some(i => i.naturalWidth > 300)) return 'ok'; \
             const t = r.innerText.replace(/\\s+/g, ' ').trim(); \
             return /sorry|try again|capacity|limit|unable|can.t|hard time|something else|не могу|попробуйте/i.test(t) ? 'ОТКАЗ: ' + t.slice(0, 200) : null }})()"
        ),
        secs,
    )?;
    if done != "\"ok\"" {
        return Err(done);
    }
    std::thread::sleep(Duration::from_secs(1));
    Ok(())
}

/// Меню «Upload & tools»; сразу после загрузки страницы кнопка может ещё не отвечать — повторяем.
fn open_tools(b: &mut Bidi) -> Res<()> {
    let open = "!!(document.querySelector('input[type=file]') && document.querySelector('gem-menu-item'))";
    for _ in 0..4 {
        if b.eval(open)? != "true" {
            click(b, "text:Upload & tools")?;
        }
        if wait(b, open, 3).is_ok() {
            settle();
            return Ok(());
        }
    }
    Err("не открылось меню Upload & tools".into())
}

/// Меню Gemini раскрываются с анимацией: клик в это время теряется.
fn settle() {
    std::thread::sleep(Duration::from_millis(600));
}

/// Шаблон клипа + хвост, `{поле}` — из записи бойца.
fn prompt(unit: &str, clip: &str) -> Res<String> {
    let src = std::fs::read_to_string(PROMPTS).map_err(|e| format!("{PROMPTS}: {e}"))?;
    let all: Value = serde_json::from_str(&src).map_err(|e| e.to_string())?;
    let fields = all[unit].as_object().ok_or_else(|| format!("нет бойца {unit} в {PROMPTS}"))?;
    // Свой текст клипа (`<клип>_full`) и хвост (`tail`) — для существ, у которых нет ног и поз.
    let tpl = fields
        .get(&format!("{clip}_full"))
        .or_else(|| all["_clips"].get(clip))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("нет клипа {clip} в {PROMPTS}"))?;
    let tail = fields.get("tail").or_else(|| all.get("_tail")).and_then(Value::as_str).unwrap_or("");
    let mut text = format!("{tpl} {tail}");
    for (k, v) in fields {
        text = text.replace(&format!("{{{k}}}"), v.as_str().unwrap_or(""));
    }
    if let Some(left) = text.find('{').map(|i| &text[i..]) {
        return Err(format!("у {unit} не заполнено поле {}", &left[..left.find('}').map_or(left.len(), |j| j + 1)]));
    }
    // «… sprite. the huge man …» → с заглавной после точки.
    let mut out = String::with_capacity(text.len());
    let mut cap = true;
    for ch in text.chars() {
        if cap && ch.is_alphabetic() {
            out.extend(ch.to_uppercase());
            cap = false;
        } else {
            out.push(ch);
            if ch == '.' {
                cap = true;
            } else if !ch.is_whitespace() {
                cap = false;
            }
        }
    }
    Ok(out)
}
