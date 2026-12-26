//! Сценарии Gemini: ролик бойца (Veo) и картинка по образцам (Nano Banana), а также правка
//! последней картинки в том же чате.
//!
//! Ролик: заготовка art/2d/<боец>/video/ref.png, текст — из tools/sprites/video_prompts.json
//! (шаблон клипа + общий хвост); ложится в art/2d/<боец>/video/<клип>.mp4, прежний — в <клип>_prev.mp4.
//! Картинка: 9:16 (другой формат — GEMINI_RATIO=1:1), текст из файла, образцы — файлы; сохраняется полный размер (2K).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::{Bidi, Res, click, download, type_text, wait};

const PROMPTS: &str = "tools/sprites/video_prompts.json";

pub fn video(b: &mut Bidi, unit: &str, clip: &str) -> Res<String> {
    let dir = Path::new("art/2d").join(unit).join("video");
    // Свой фон у клипа (`<клип>_bg`): яркие эффекты одного цвета с фоном при вырезке становятся дырами.
    let reference = match clip_bg(unit, clip)? {
        Some(bg) => dir.join(format!("ref_{bg}.png")),
        None => dir.join("ref.png"),
    };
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
    download_last_image(b, Path::new(out))
}

/// Скачать картинку из последнего ответа: кнопка «Download full size» теперь есть и у загруженного
/// образца, поиск по подписи брал его. Помечаем кнопку скачивания внутри последнего ответа.
fn download_last_image(b: &mut Bidi, out: &Path) -> Res<String> {
    let mark = "(() => { document.querySelectorAll('[data-webctl-dl]').forEach(e => e.removeAttribute('data-webctl-dl')); \
                const rs = document.querySelectorAll('model-response'); const r = rs[rs.length - 1]; if (!r) return null; \
                const bs = [...r.querySelectorAll('button')].filter(e => /download/i.test((e.getAttribute('aria-label') || '') + ' ' + e.innerText)); \
                const e = bs.pop(); if (!e) return null; e.setAttribute('data-webctl-dl', '1'); return true })()";
    wait(b, mark, 30)?;
    download(b, "[data-webctl-dl]", out)
}

/// `gemini-edit <выход.png> <файл с текстом>` — правка в открытом чате (образцы уже в нём).
pub fn edit(b: &mut Bidi, out: &str, prompt_file: &str) -> Res<String> {
    let text = read_prompt(prompt_file)?;
    send_and_wait(b, &text, 300)?;
    download_last_image(b, Path::new(out))
}

fn read_prompt(file: &str) -> Res<String> {
    let t = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    // Перевод строки — это Enter, он отправил бы сообщение раньше времени.
    Ok(t.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Новый чат: инструмент, формат 9:16, образцы, текст, ожидание ответа.
fn new_request(b: &mut Bidi, tool: &str, refs: &[PathBuf], text: &str, secs: u64) -> Res<()> {
    // Высокая страница: меню формата раскрывается вниз и в маленьком окне уходило за край.
    b.cmd("browsingContext.setViewport", json!({"context": b.tab, "viewport": {"width": 1100, "height": 1500}}))?;
    // Второй вошедший аккаунт Google (свои лимиты): GEMINI_USER=1 → gemini.google.com/u/1/app.
    let url = match std::env::var("GEMINI_USER") {
        Ok(n) if !n.is_empty() => format!("https://gemini.google.com/u/{n}/app?hl=en"),
        _ => "https://gemini.google.com/app?hl=en".to_string(),
    };
    b.cmd("browsingContext.navigate", json!({"context": b.tab, "url": url, "wait": "complete"}))?;
    wait(b, "document.querySelector('.ql-editor')", 30)?;
    // Всплывающие предложения (геолокация, «Animate your photos») перекрывают кнопки — отказываемся.
    std::thread::sleep(Duration::from_millis(1500));
    b.eval(
        "[...document.querySelectorAll('button')].filter(e => e.offsetParent && ['Dismiss', 'Not now'].includes(e.innerText.trim())).forEach(e => e.click())",
    )?;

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
    // Кнопка формата: до выбора — текст «Aspect ratio», после — подпись «Aspect ratio, 9:16».
    let ratio = "[...document.querySelectorAll('button')].find(e => e.offsetParent && \
                 ((e.getAttribute('aria-label') || '').startsWith('Aspect ratio') || e.innerText.trim().startsWith('Aspect ratio')))";
    let want = std::env::var("GEMINI_RATIO").unwrap_or("9:16".into());
    let is_set = format!("(({ratio})?.getAttribute('aria-label') || '').includes('{want}')");
    wait(b, ratio, 15)?;
    if b.eval(&is_set)? != "true" {
        click(b, "text:Aspect ratio")?;
        let item = "[...document.querySelectorAll('input-companion-item, gem-menu-item, [role=menuitem], [role=menuitemradio], [role=option]')]";
        // У картинок пункт «9:16», у видео — «Portrait (9:16)».
        wait(b, &format!("{item}.some(e => e.offsetParent && e.innerText.includes('{want}'))"), 10)?;
        settle();
        click(b, &format!("text:{want}"))?;
        settle();
        if b.eval(&is_set)? != "true" {
            return Err(format!("не переключился формат {want}"));
        }
    }

    // Образцы — перетаскиванием в поле ввода: поле выбора файла Gemini теперь создаёт только
    // по пункту «Files», и тот открывает системное окно.
    for (n, r) in refs.iter().enumerate() {
        drop_file(b, r)?;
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
             return /sorry|try again|capacity|limit|unable|can.t|hard time|not able|something else|не могу|попробуйте/i.test(t) ? 'ОТКАЗ: ' + t.slice(0, 200) : null }})()"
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
    let open = "!!document.querySelector('gem-menu-item')";
    // Сразу после загрузки страницы кнопка «+» какое-то время неактивна.
    wait(b, "(() => { const e = document.querySelector('button[aria-label=\"Upload & tools\"]'); return e && !e.disabled && e.offsetParent ? true : null })()", 20)?;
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

/// Перетащить файл в поле ввода (dragenter → dragover → drop), как мышью из файлового менеджера.
fn drop_file(b: &mut Bidi, path: &Path) -> Res<()> {
    use base64::Engine;
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("ref.png");
    let mime = if name.ends_with(".jpg") || name.ends_with(".jpeg") { "image/jpeg" } else { "image/png" };
    let js = "(data, name, mime) => { const bin = atob(data); const u = new Uint8Array(bin.length); \
              for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i); \
              const dt = new DataTransfer(); dt.items.add(new File([u], name, {type: mime})); \
              const ed = document.querySelector('.ql-editor'); const r = ed.getBoundingClientRect(); \
              const o = {dataTransfer: dt, bubbles: true, cancelable: true, clientX: r.left + 20, clientY: r.top + 10}; \
              const el = document.elementFromPoint(o.clientX, o.clientY) || ed; \
              for (const t of ['dragenter', 'dragover', 'drop']) el.dispatchEvent(new DragEvent(t, o)); return true }";
    let r = b.cmd(
        "script.callFunction",
        json!({"functionDeclaration": js,
               "arguments": [{"type": "string", "value": data}, {"type": "string", "value": name}, {"type": "string", "value": mime}],
               "target": {"context": b.tab}, "awaitPromise": false}),
    )?;
    if r["type"] == "exception" {
        return Err(format!("перетаскивание {name}: {}", r["exceptionDetails"]["text"]));
    }
    Ok(())
}

/// Меню Gemini раскрываются с анимацией: клик в это время теряется.
fn settle() {
    std::thread::sleep(Duration::from_millis(600));
}

fn prompts() -> Res<Value> {
    let src = std::fs::read_to_string(PROMPTS).map_err(|e| format!("{PROMPTS}: {e}"))?;
    serde_json::from_str(&src).map_err(|e| e.to_string())
}

/// Фон клипа, если он не общий для бойца.
fn clip_bg(unit: &str, clip: &str) -> Res<Option<String>> {
    Ok(prompts()?[unit][format!("{clip}_bg")].as_str().map(str::to_string))
}

/// Шаблон клипа + хвост, `{поле}` — из записи бойца.
fn prompt(unit: &str, clip: &str) -> Res<String> {
    let all = prompts()?;
    let mut fields = all[unit].as_object().ok_or_else(|| format!("нет бойца {unit} в {PROMPTS}"))?.clone();
    if let Some(bg) = clip_bg(unit, clip)? {
        fields.insert("bg".into(), Value::String(bg));
    }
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
