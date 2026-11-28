//! Сценарий: видео бойца в Gemini (Veo) из заготовки art/2d/<боец>/video/ref.png.
//! Текст задания — из tools/sprites/video_prompts.json (шаблон клипа + общий хвост).
//! Ролик ложится в art/2d/<боец>/video/<клип>.mp4, прежний — в <клип>_prev.mp4.

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::{Bidi, Res, click, download, type_text, wait};

const PROMPTS: &str = "tools/sprites/video_prompts.json";

pub fn video(b: &mut Bidi, unit: &str, clip: &str) -> Res<String> {
    let dir = Path::new("art/2d").join(unit).join("video");
    let reference = dir.join("ref.png");
    if !reference.exists() {
        return Err(format!("нет {}: python3 tools/sprites/video_ref.py {unit}", reference.display()));
    }
    let text = prompt(unit, clip)?;

    b.cmd("browsingContext.navigate", serde_json::json!({"context": b.tab, "url": "https://gemini.google.com/app", "wait": "complete"}))?;
    wait(b, "document.querySelector('.ql-editor')", 30)?;

    // Инструмент «Create video»: неактивен — значит, исчерпан лимит роликов.
    open_tools(b)?;
    let state = b.eval(
        "(() => { const e = [...document.querySelectorAll('gem-menu-item')].find(e => e.innerText.trim() === 'Create video'); \
         return e ? (e.getAttribute('aria-disabled') === 'true' || !e.classList.contains('lm-enabled') ? 'off' : 'on') : 'none' })()",
    )?;
    match state.as_str() {
        "\"on\"" => {}
        "\"off\"" => return Err("ЛИМИТ: Create video неактивна, ждём сброса".into()),
        _ => return Err("в меню нет Create video — Gemini поменял интерфейс".into()),
    }
    click(b, "text:Create video")?;
    settle();
    wait(b, "document.querySelector('[aria-label^=\"Aspect ratio\"]')", 15)?;
    if !b.eval("document.querySelector('[aria-label^=\"Aspect ratio\"]').ariaLabel")?.contains("9:16") {
        click(b, "[aria-label^=\"Aspect ratio\"]")?;
        wait(b, "[...document.querySelectorAll('gem-menu-item, [role=menuitem], [role=menuitemradio]')].some(e => e.innerText.includes('9:16'))", 10)?;
        settle();
        click(b, "text:Portrait (9:16)")?;
        settle();
        if !b.eval("document.querySelector('[aria-label^=\"Aspect ratio\"]').ariaLabel")?.contains("9:16") {
            return Err("не переключился формат 9:16".into());
        }
    }

    // Файловые поля есть только при открытом меню.
    open_tools(b)?;
    let el = b.element("input[type=file][accept=\"image/*,video/*\"]")?;
    let file = std::fs::canonicalize(&reference).map_err(|e| e.to_string())?;
    b.cmd("input.setFiles", serde_json::json!({"context": b.tab, "element": el, "files": [file]}))?;
    wait(b, "[...document.querySelectorAll('img')].some(i => i.src.startsWith('blob:') && i.offsetParent)", 30)?;

    click(b, ".ql-editor")?;
    type_text(b, &text)?;
    click(b, "button[aria-label=\"Send message\"]")?;

    // Ролик или отказ (лимит, правила) — смотрим последний ответ.
    let done = wait(
        b,
        "(() => { const r = [...document.querySelectorAll('model-response')].pop(); if (!r) return null; \
         const v = r.querySelector('video'); if (v && v.src) return 'video'; \
         const t = r.innerText.replace(/\\s+/g, ' ').trim(); \
         return /sorry|try again|capacity|limit|unable|can.t|не могу|попробуйте/i.test(t) ? 'ОТКАЗ: ' + t.slice(0, 200) : null })()",
        600,
    )?;
    if done != "\"video\"" {
        return Err(done);
    }
    let out = dir.join(format!("{clip}.mp4"));
    if out.exists() {
        std::fs::rename(&out, dir.join(format!("{clip}_prev.mp4"))).map_err(|e| e.to_string())?;
    }
    download(b, "text:Download video", &out)
}

fn open_tools(b: &mut Bidi) -> Res<()> {
    if b.eval("!!document.querySelector('input[type=file]')")? != "true" {
        click(b, "text:Upload & tools")?;
    }
    wait(b, "document.querySelector('input[type=file]') && document.querySelector('gem-menu-item')", 10)?;
    settle();
    Ok(())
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
    let tpl = all["_clips"][clip].as_str().ok_or_else(|| format!("нет клипа {clip} в {PROMPTS}"))?;
    let mut text = format!("{tpl} {}", all["_tail"].as_str().unwrap_or(""));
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
