//! Сценарий: картинка в Meshy (раздел «Изображение», Nano Banana Pro, 9 кредитов за штуку).
//!
//!   webctl meshy-image <выход.png> <текст.txt> <формат 1:1|16:9|9:16|4:3|3:4> [образцы…]
//!
//! Текст — до 800 знаков. Скачивается оригинал PNG (Meshy отдаёт 1K: 1376×768 и т. п.).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;

use crate::{Bidi, Res, click, fetch, wait};

const PAGE: &str = "https://www.meshy.ai/ru/workspace?sidebar=image";
// Готовые картинки — выходы задач (/tasks/…/output/); образцы лежат в /uploads/.
const RESULT: &str = r"[...document.querySelectorAll('img')].filter(i => /api\.meshy\.ai\/misc\/cdn-images\/.*\/tasks\/.*\/output\//.test(i.src))";

pub fn image(b: &mut Bidi, out: &str, prompt_file: &str, aspect: &str, refs: &[String]) -> Res<String> {
    let text = std::fs::read_to_string(prompt_file).map_err(|e| format!("{prompt_file}: {e}"))?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > 800 {
        return Err(format!("текст длиннее 800 знаков ({})", text.chars().count()));
    }
    b.cmd("browsingContext.navigate", json!({"context": b.tab, "url": PAGE, "wait": "complete"}))?;
    wait(b, "document.querySelector('textarea') && document.querySelector('button[type=submit]')", 30)?;
    std::thread::sleep(Duration::from_secs(2));
    // Всплывающие окна (уведомления, акции) перекрывают кнопку — закрываем.
    b.eval("document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}))")?;

    // Текст — через родной сеттер, иначе React не заметит.
    b.eval(&format!(
        "(() => {{ const t = document.querySelector('textarea'); \
         Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(t, {}); \
         t.dispatchEvent(new Event('input', {{bubbles: true}})); return t.value.length }})()",
        json!(text)
    ))?;
    // Формат и «1 картинка» — радиокнопки с точным текстом.
    for label in [aspect, "1"] {
        let ok = b.eval(&format!(
            "(() => {{ const r = [...document.querySelectorAll('button[role=radio]')].find(b => b.innerText.trim() === {}); \
             if (!r) return false; r.click(); return true }})()",
            json!(label)
        ))?;
        if ok != "true" {
            return Err(format!("нет кнопки «{label}»"));
        }
    }
    for r in refs {
        let file = std::fs::canonicalize(r).map_err(|e| format!("{r}: {e}"))?;
        let el = b.element("input[type=file]")?;
        b.cmd("input.setFiles", json!({"context": b.tab, "element": el, "files": [file]}))?;
        std::thread::sleep(Duration::from_secs(2));
    }
    std::thread::sleep(Duration::from_millis(800));
    let before: usize = b.eval(&format!("{RESULT}.length"))?.parse().unwrap_or(0);
    click(b, "button[type=submit]")?;
    let src = wait(
        b,
        &format!("(() => {{ const r = {RESULT}; return r.length > {before} ? r[0].src : null }})()"),
        300,
    )?;
    let src: String = serde_json::from_str(&src).map_err(|e| e.to_string())?;
    // Превью сжато (w=…&q=…&f=webp) — без этих параметров отдаётся оригинал.
    let original = src.split("&w=").next().unwrap_or(&src).to_string();
    let out = PathBuf::from(out);
    fetch(b, &original, Path::new(&out))
}
