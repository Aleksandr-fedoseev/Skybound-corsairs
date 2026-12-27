//! webctl — управление Firefox через WebDriver BiDi, без расширений и MCP.
//!
//!   cargo run -p webctl --release -- start [--headless] [адрес]   # Firefox со своим профилем
//!   webctl login                     # тот же профиль без управления — войти в Google (иначе не пускает)
//!   webctl open <адрес>              webctl eval '<выражение JS>'
//!   webctl click <цель>              webctl type '<текст>'
//!   webctl upload <цель> <файл>      webctl wait '<выражение JS>' [секунд]
//!   webctl fetch <адрес> <файл>      webctl shot <файл.png>
//!   webctl download <цель> <файл>    # нажать кнопку скачивания и забрать файл
//!   webctl gemini-video <боец> <клип> # ролик бойца из Gemini → art/2d/<боец>/video/<клип>.mp4
//!   webctl gemini-image <выход.png> <текст.txt> [образцы…]   # картинка 9:16 в полном размере
//!   webctl gemini-edit <выход.png> <текст.txt>                # правка последней картинки в том же чате
//!   webctl gemini-save <выход>                                # забрать последнюю картинку открытого чата
//!   webctl meshy-image <выход.png> <текст.txt> <формат> [образцы…] # картинка в Meshy (9 кредитов)
//!
//! <цель> — CSS-селектор или `text:Подпись` (последняя кнопка/ссылка с таким текстом или aria-label).
//! Работает с первой вкладкой. Ответ — короткая строка: так расходуется минимум контекста.

mod gemini;
mod meshy;

use std::io::Write as _;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::{Value, json};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

const PORT: u16 = 9222;

type Res<T> = Result<T, String>;

struct Bidi {
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
    next_id: u64,
    tab: String,
}

impl Bidi {
    fn connect() -> Res<Self> {
        let (ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{PORT}/session"))
            .map_err(|e| format!("Firefox не отвечает на порту {PORT} ({e}). Запустите: webctl start"))?;
        let mut b = Bidi { ws, next_id: 1, tab: String::new() };
        b.cmd("session.new", json!({"capabilities": {}}))?;
        let tree = b.cmd("browsingContext.getTree", json!({"maxDepth": 0}))?;
        b.tab = tree["contexts"][0]["context"].as_str().ok_or("нет открытых вкладок")?.to_string();
        Ok(b)
    }

    fn cmd(&mut self, method: &str, params: Value) -> Res<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({"id": id, "method": method, "params": params}).to_string();
        self.ws.send(Message::Text(msg.into())).map_err(|e| e.to_string())?;
        loop {
            let Message::Text(t) = self.ws.read().map_err(|e| e.to_string())? else { continue };
            let v: Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
            if v["id"] != id {
                continue; // события не нужны
            }
            if v["type"] == "error" {
                return Err(format!("{method}: {} — {}", v["error"], v["message"]));
            }
            return Ok(v["result"].clone());
        }
    }

    /// Выражение JS в странице (можно с await); результат — JSON-строка.
    fn eval(&mut self, expr: &str) -> Res<String> {
        // Элемент страницы не превращается в JSON — для ожиданий достаточно «есть».
        let code = format!("(async () => {{ const v = await ({expr}); return JSON.stringify(v instanceof Node ? true : v) }})()");
        let r = self.cmd(
            "script.evaluate",
            json!({"expression": code, "target": {"context": self.tab},
                   "awaitPromise": true, "resultOwnership": "none"}),
        )?;
        if r["type"] == "exception" {
            return Err(format!("JS: {}", r["exceptionDetails"]["text"].as_str().unwrap_or("?")));
        }
        Ok(r["result"]["value"].as_str().unwrap_or("undefined").to_string())
    }

    /// Ссылка на элемент страницы для команд input.*.
    fn element(&mut self, target: &str) -> Res<Value> {
        let r = self.cmd(
            "script.callFunction",
            json!({"functionDeclaration": FIND_JS, "arguments": [{"type": "string", "value": target}],
                   "target": {"context": self.tab}, "awaitPromise": false, "resultOwnership": "root"}),
        )?;
        let id = r["result"]["sharedId"].as_str().ok_or_else(|| format!("не нашёл: {target}"))?;
        Ok(json!({"sharedId": id}))
    }

    fn actions(&mut self, source: Value) -> Res<()> {
        self.cmd("input.performActions", json!({"context": self.tab, "actions": [source]}))?;
        Ok(())
    }
}

/// Firefox держит одну сессию и сам её не закрывает — закрываем после каждой команды.
impl Drop for Bidi {
    fn drop(&mut self) {
        let _ = self.cmd("session.end", json!({}));
    }
}

/// Поиск цели: CSS-селектор или `text:…` среди видимых кнопок и ссылок.
const FIND_JS: &str = r#"(t) => {
  const label = e => ((e.getAttribute('aria-label') || '') + ' ' + e.innerText).trim().toLowerCase();
  const find = () => {
    if (!t.startsWith('text:')) return document.querySelector(t);
    const want = t.slice(5).trim().toLowerCase();
    const all = [...document.querySelectorAll('button, a, [role=button], [role=menuitem], [role=option], [role=tab], label')]
      .filter(e => e.offsetParent !== null && !e.disabled);
    // последнее совпадение: свежий ответ на странице — ниже прежних
    return all.findLast(e => label(e) === want) || all.findLast(e => label(e).includes(want))
      // свои элементы сайта (gem-menu-item и т.п.): самый глубокий видимый с таким текстом
      || [...document.querySelectorAll('body *')].filter(e => e.offsetParent !== null && label(e) === want).pop()
      || [...document.querySelectorAll('body *')].filter(e => e.offsetParent !== null && e.children.length === 0 && label(e).includes(want)).pop()
      || null;
  };
  const e = find();
  // клик мышью возможен только в видимой части окна
  if (e && !(e instanceof HTMLInputElement && e.type === 'file')) e.scrollIntoView({block: 'center', inline: 'center'});
  return e;
}"#;

fn start(args: &[String], remote: bool) -> Res<String> {
    let headless = args.iter().any(|a| a == "--headless");
    let url = args.iter().find(|a| !a.starts_with("--")).cloned().unwrap_or("about:blank".into());
    let profile = profile_dir();
    std::fs::create_dir_all(&profile).map_err(|e| e.to_string())?;
    let mut c = Command::new("firefox");
    c.args(["--new-instance", "--profile"]).arg(&profile);
    if !remote {
        c.arg("https://accounts.google.com").stdout(Stdio::null()).stderr(Stdio::null());
        c.spawn().map_err(|e| format!("firefox: {e}"))?;
        return Ok("войдите в Google, закройте окно и запустите webctl start".into());
    }
    c.args(["--remote-debugging-port", &PORT.to_string()]);
    if headless {
        c.arg("--headless");
    }
    c.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c.spawn().map_err(|e| format!("firefox: {e}"))?;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(500));
        if TcpStream::connect(("127.0.0.1", PORT)).is_ok() {
            return Ok(format!("Firefox готов, профиль {}", profile.display()));
        }
    }
    Err("Firefox не открыл порт за 30 с".into())
}

fn profile_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    Path::new(&home).join(".config/skybound-corsairs/firefox")
}

fn type_text(b: &mut Bidi, text: &str) -> Res<()> {
    let mut acts = Vec::new();
    for ch in text.chars() {
        let v = if ch == '\n' { "\u{E007}".to_string() } else { ch.to_string() };
        acts.push(json!({"type": "keyDown", "value": v}));
        acts.push(json!({"type": "keyUp", "value": v}));
    }
    b.actions(json!({"type": "key", "id": "kb", "actions": acts}))
}

/// Клик мышью. Страница могла прокрутиться или перерисовать элемент — ищем его заново и повторяем.
fn click(b: &mut Bidi, target: &str) -> Res<()> {
    let mut result = click_once(b, target);
    for _ in 0..4 {
        match &result {
            Err(e) if e.contains("out of bounds") || e.contains("not displayed") || e.contains("stale") => {}
            _ => break,
        }
        std::thread::sleep(Duration::from_millis(800));
        result = click_once(b, target);
    }
    result.map_err(|e| format!("клик «{target}»: {e}"))
}

fn click_once(b: &mut Bidi, target: &str) -> Res<()> {
    let el = b.element(target)?;
    // Меню и шторки выезжают с анимацией: ждём, пока элемент встанет в видимой части окна.
    let mut last = Value::Null;
    for _ in 0..30 {
        let r = b.cmd(
            "script.callFunction",
            json!({"functionDeclaration": "(e) => { let r = e.getBoundingClientRect(); \
                     if (r.top < 0 || r.bottom > innerHeight) { e.scrollIntoView({block: 'center'}); r = e.getBoundingClientRect(); } \
                     return r.top >= 0 && r.bottom <= innerHeight ? Math.round(r.top) + ',' + Math.round(r.left) : 'out' }",
                   "arguments": [el.clone()], "target": {"context": b.tab}, "awaitPromise": false}),
        )?;
        let pos = r["result"]["value"].clone();
        if pos != "out" && pos == last {
            break;
        }
        last = pos;
        std::thread::sleep(Duration::from_millis(100));
    }
    b.actions(json!({"type": "pointer", "id": "mouse", "actions": [
        {"type": "pointerMove", "x": 0, "y": 0, "origin": {"type": "element", "element": el}},
        {"type": "pointerDown", "button": 0},
        {"type": "pointerUp", "button": 0},
    ]}))
}

fn wait(b: &mut Bidi, expr: &str, secs: u64) -> Res<String> {
    let t0 = Instant::now();
    loop {
        let v = b.eval(expr)?;
        if !matches!(v.as_str(), "false" | "null" | "undefined" | "\"\"" | "0") {
            return Ok(v);
        }
        if t0.elapsed().as_secs() >= secs {
            return Err(format!("не дождался за {secs} с: {expr}"));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Скачать адрес (в т.ч. blob:) с куками страницы.
fn fetch(b: &mut Bidi, url: &str, out: &Path) -> Res<String> {
    let expr = format!(
        "fetch({}).then(r => r.blob()).then(b => new Promise(ok => {{ const f = new FileReader(); \
         f.onload = () => ok(f.result.split(',')[1]); f.readAsDataURL(b); }}))",
        json!(url)
    );
    let b64: String = serde_json::from_str(&b.eval(&expr)?).map_err(|e| e.to_string())?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    write_file(out, &bytes)?;
    Ok(format!("{} ({} КБ)", out.display(), bytes.len() / 1024))
}

/// Нажать цель, которая скачивает файл, и переложить скачанное в `out`.
const NOT_STARTED: &str = "загрузка не началась";

fn download(b: &mut Bidi, target: &str, out: &Path) -> Res<String> {
    let dir = std::env::temp_dir().join(format!("webctl-dl-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    b.cmd(
        "browser.setDownloadBehavior",
        json!({"downloadBehavior": {"type": "allowed", "destinationFolder": dir}}),
    )?;
    click(b, target)?;
    let t0 = Instant::now();
    let mut last = (PathBuf::new(), 0);
    while t0.elapsed().as_secs() < 300 {
        std::thread::sleep(Duration::from_secs(1));
        // Клик иногда теряется: загрузка не началась — вызывающий нажмёт ещё раз.
        if t0.elapsed().as_secs() > 25 && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_none()) {
            return Err(NOT_STARTED.into());
        }
        let done = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| {
            p.extension().is_none_or(|x| x != "part") && !dir.join(format!("{}.part", p.display())).exists()
        });
        let Some(file) = done else { continue };
        let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        if size > 0 && last == (file.clone(), size) {
            if let Some(d) = out.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            std::fs::copy(&file, out).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_dir_all(&dir);
            return Ok(format!("{} ({} КБ)", out.display(), size / 1024));
        }
        last = (file, size);
    }
    Err("файл не скачался за 300 с".into())
}

fn write_file(out: &Path, bytes: &[u8]) -> Res<()> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::File::create(out).and_then(|mut f| f.write_all(bytes)).map_err(|e| e.to_string())
}

fn run(args: &[String]) -> Res<String> {
    let arg = |i: usize| args.get(i).map(String::as_str).ok_or("не хватает аргументов (см. начало main.rs)");
    let cmd = arg(0)?;
    if cmd == "start" || cmd == "login" {
        return start(&args[1..], cmd == "start");
    }
    let mut b = Bidi::connect()?;
    match cmd {
        "open" => {
            b.cmd("browsingContext.navigate", json!({"context": b.tab, "url": arg(1)?, "wait": "complete"}))?;
            b.eval("location.href")
        }
        "eval" => b.eval(arg(1)?),
        "click" => click(&mut b, arg(1)?).map(|_| "ok".into()),
        "type" => type_text(&mut b, arg(1)?).map(|_| "ok".into()),
        "upload" => {
            let el = b.element(arg(1)?)?;
            let file = std::fs::canonicalize(arg(2)?).map_err(|e| format!("{}: {e}", arg(2).unwrap()))?;
            b.cmd("input.setFiles", json!({"context": b.tab, "element": el, "files": [file]}))?;
            Ok("ok".into())
        }
        "wait" => {
            let secs = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60);
            wait(&mut b, arg(1)?, secs)
        }
        "gemini-video" => gemini::video(&mut b, arg(1)?, arg(2)?),
        "gemini-image" => gemini::image(&mut b, arg(1)?, arg(2)?, &args[3..]),
        "gemini-edit" => gemini::edit(&mut b, arg(1)?, arg(2)?),
        "gemini-save" => gemini::save(&mut b, arg(1)?),
        "meshy-image" => meshy::image(&mut b, arg(1)?, arg(2)?, arg(3)?, &args[4..]),
        "download" => download(&mut b, arg(1)?, Path::new(arg(2)?)),
        "fetch" => fetch(&mut b, arg(1)?, Path::new(arg(2)?)),
        "shot" => {
            let r = b.cmd("browsingContext.captureScreenshot", json!({"context": b.tab}))?;
            let png = base64::engine::general_purpose::STANDARD
                .decode(r["data"].as_str().unwrap_or(""))
                .map_err(|e| e.to_string())?;
            write_file(Path::new(arg(1)?), &png)?;
            Ok(arg(1)?.to_string())
        }
        _ => Err(format!("неизвестная команда: {cmd}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(s) => {
            println!("{s}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
