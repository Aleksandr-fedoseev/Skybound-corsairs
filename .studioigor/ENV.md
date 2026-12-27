# Environment — Skybound Corsairs

<!-- Phase 4 (references/environment.md). Commands verified by a real run.
VERIFIED is switched only by `studio.py verify`. CAPTURE writes images to
.studioigor/captures/. -->
VERIFIED: yes

## Installed
| tool | version | why |
|---|---|---|
| rustc / cargo (rustup stable) | 1.99.1 | сборка |
| clippy | 1.99.1 | линтер |
| Bevy | 0.20.1 (зафиксирована) | движок |
| системные библиотеки: alsa, udev, wayland, x11, xkbcommon, vulkan | есть | окно, звук, ввод, рендер |
| GPU RX 570, Mesa radv, Vulkan | 26.2.5 | рендер |
| clang + lld | системные | можно ускорить линковку |
| rust-analyzer (компонент rustup) | 1.99.1 | LSP |
| bevy_brp_mcp | 0.23.0 (~/.cargo/bin) | MCP для живой игры |
| bevy_brp_extras | 0.23.0, фича dev клиента | скриншоты, клавиши, мышь через BRP |
| node / npm | системные | будущие Cloud Functions |

## Agent integrations
- Плагин ассистента rust-analyzer-lsp (scope user).
- MCP bevy-brp: `mcp add bevy-brp -- /home/nusip/.cargo/bin/bevy_brp_mcp` (local, этот проект); `mcp list` — Connected.
- Проверено curl на порт 15702: rpc.discover отдаёт методы brp_extras, screenshot сохранил PNG, send_keys и shutdown ответили success.
- Инструменты MCP появятся в новой сессии ассистента.

## Commands
RUN: cargo run -p game
RETUNE: cargo run -p game-data --example retune --release -- <старый темп> 150 > out.txt; строку RESULT в файл; python3 tools/apply_retune.py <файл>  (после смены DAMAGE_SCALE: уровни врагов под прежние пороги)
ABYSS: cargo run -p game-data --example abyss --release -- 300 80  (таблица `levels` для data/abyss.json — после правок врагов или героев)
BALANCE: cargo run -p game-data --example curve --release  (порог уровня и рекомендуемая мощь для этапов, конвоев, Бездны; `-- 60 ruins` — спуск в Руины с переносом здоровья, `-- 40 blockade` — оборона Блокады с усилениями, `-- 480 arena` — шансы против соперников Арены)
ECONOMY: python3 tools/economy.py [дней]  (модель игрока по дням; кэш Бездны target/abyss_levels.json — удалить после правок Бездны/героев)
TEST: cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings
BUILD: cargo build --release -p game --no-default-features
CAPTURE: mkdir -p .studioigor/captures/menu && SKYBOUND_SCREENSHOT=.studioigor/captures/menu/menu.png cargo run -p game
CAPTURE (бой): SKYBOUND_SCREEN=battle SKYBOUND_SCREENSHOT=.studioigor/captures/menu/battle.png cargo run -p game
CAPTURE (карта): SKYBOUND_SCREEN=map SKYBOUND_MAP_Y=<сдвиг, 0 — верх полотна> SKYBOUND_SCREENSHOT=.studioigor/captures/map/map.png cargo run -p game
EDITOR: none — у Bevy нет редактора, код в репозитории

## Pitfalls
- Отладка (фича dev): H — уровень Корпуса, E — следующий ивент недели, C — по 3 сундука каждого вида (главная), [ ] — уровень героев в бою, X — скорость боя.
- Сохранение: `~/.local/share/skybound-corsairs/save.json` (автосохранение раз в 5 с и при выходе); свой путь — `SKYBOUND_SAVE`; в режиме скриншота сохранение не читается и не пишется. Начать заново — удалить файл.
- Игра стартует в главном меню; сразу в бой — `SKYBOUND_SCREEN=battle`, на карту — `SKYBOUND_SCREEN=map`. Карта: гряды-проходы между главами — `python3 tools/sprites/map_passes.py` (рисунки Gemini art/2d/map/passes/pNN_raw.png по подсказкам prompts.py и образцам `--make-in`; пишет `passes` в data/map.json). Швы внутри фона главы (от сборки высокой карты) — `python3 tools/sprites/map_heal.py --find <фон>` и `map_heal.py <фон> <строка>[:узкая полоса]` (Gemini дорисовывает полосу по шву, исходник в art/2d/map/heal/). Кадры карты с прогрессом — копия сохранения через `SKYBOUND_SAVE` + `SKYBOUND_RECORD` (скриншот-режим сохранение не читает), медальоны — `tools/sprites/map_ui.py`, облака — `tools/sprites/map_clouds.py`. webctl: Gemini может ответить «I was not able to generate an image» / «encountered an error» — это отказ (лимит картинок), повторить позже. В меню клавиша H (dev) — следующий корабль верфи; U (dev) — открыть всё: этапы на 3 звезды, все герои и корабли, по 5 сундуков каждого вида, запас валюты.
- Кадр боя: `SKYBOUND_STAGE=1-3` — этап, `SKYBOUND_FRONT=1|2|3` — построение отряда (сколько героев во фронте). Бинарник напрямую (`./target/debug/skybound`, не `cargo run`) — только с `BEVY_ASSET_ROOT=$PWD/crates/game`, иначе картинки и шрифты не найдутся.
- Звуки и музыку синтезирует `python3 tools/make_sounds.py` (numpy + ffmpeg/libvorbis) → crates/game/assets/audio/; громкости — data/audio.json. Проверка без ушей: `parec --device=$(pactl get-default-sink).monitor` и уровень RMS.
- Арт из assets/ (исходники) готовит `python3 tools/prepare_art.py` → crates/game/assets/menu/; JPEG в Bevy включён фичей `jpeg` в корневом Cargo.toml.
- Детали интерфейса (панели, кнопки, иконки, медальоны и фигуры героев) готовит `python3 tools/make_ui.py` → crates/game/assets/ui/; рисованные версии кладутся в assets/ui_src/ (промпты — .studioigor/UI_KIT.md). Вид экранов — модуль `style.rs` (компонент `Skin(Look)`).
- Ролики бойцов на ПК с видеокартой (RTX 5050 8 ГБ, ComfyUI на 192.168.0.116:8188, Wan 2.2 I2V GGUF Q4 + Lightx2v 4 шага): `python3 tools/comfy/wan_video.py <боец> <клип> --length 49` → art/2d/<боец>/video/<клип>.mp4 (480×848, 16 кадров/с, ~5 мин); очередь — `VIDEO=wan tools/sprites/video_queue.sh`. По одной задаче; 81 кадр не влезает в память ПК. После перезагрузки ПК: `systemctl --user start comfyui` (на ПК). Настройка — tools/comfy/video_setup/README.md.
- Браузер без расширений: `cargo build -p webctl --release`, потом `target/release/webctl start` (Firefox, профиль ~/.config/skybound-corsairs/firefox, BiDi на 9222). Google не пускает управляемый браузер — вход один раз через `webctl login` (без управления), закрыть окно, `start`. Ролик бойца: `webctl gemini-video <боец> <клип>` → art/2d/<боец>/video/<клип>.mp4; «ОТКАЗ: …» / «ЛИМИТ: …» — Gemini не сделал, повторить позже. Пока команда идёт, вторая не подключится (одна сессия).
- `cargo` не в PATH шелла агента: перед командами `. ~/.cargo/env`.
- niri (тайловый Wayland) растягивал окно — теперь окно всегда 540×960 и неизменяемого размера (main.rs).
- Игру запускать через cargo run: бинарник, запущенный напрямую, ищет assets/ рядом с exe и рисует экран без текста.
- MCP-сервер не в PATH ассистента — регистрировать по абсолютному пути ~/.cargo/bin/bevy_brp_mcp.
- Не убивать cargo посреди сборки: битые .rlib («memory map must have a non-zero length»), лечится пересборкой.
- Фича dev включена по умолчанию; релиз — только с --no-default-features (BRP открывает порт 15702).
- BRP-клик: сначала brp_extras/move_mouse с position, потом click_mouse (у click_mouse нет координат). Позиции карточек — world.query ComputedNode + UiGlobalTransform.
- Под niri невидимое окно почти не получает кадров: shutdown и таймеры игры идут медленно.
- Окно игры видно пользователю, и он может в нём играть, пока агент шлёт BRP-команды: перед проверкой убедиться, что запущен один экземпляр (pgrep skybound), и не трогать окно, которое пользователь открыл для плейтеста.
- Bevy UI режет потомков по прямоугольнику, а не по скруглённым углам: заливки внутри круга торчат.
- Нет Android SDK/NDK и target aarch64-linux-android — до сборки под телефон.
- Стандартный шрифт Bevy без кириллицы — только Noto Sans из crates/game/assets/fonts.
- Исходников рисунков (art/2d, art/references) на этой машине нет — в репозиторий они не попадали. Новые позы героя: `python3 tools/sprites/gemini_hero.py <герой> [позы]` → art/2d/<герой>/, дальше keypose.py и pack_sheets.py. Бесплатный ключ Gemini — дневной лимит на картинки (2026-11-23 кончился, сброс через ~15 ч).
- Эффекты вокруг бойца в ролике (смерч, вихрь): `video_frames.py … --room-left N --room-top N --room-bottom N` (запас холста, pack_sheets выравнивает клипы по left_pad/top_pad); `--unmix` — пурпурный фон, у бойца своего пурпурного нет: сиреневый отсвет в полупрозрачном ветре вычитается как доля фона; `--like art/2d/<боец>/video/ref.png` — масштаб по заготовке (кусок ролика не с начала). Сора так: удар, умение, ульта и стойка (хвост ролика удара) из Veo.
- Плавные клипы: `pack_sheets.py <боец> ... --pages` — у каждого клипа свой лист `units/<боец>/<клип>.png` (десятки кадров на клип; Мэй так). Другой аккаунт Google в webctl: `GEMINI_USER=<n> webctl gemini-video …` (gemini.google.com/u/<n>; u/2 — Hào Villa, Pro, но без Create video). Войти в аккаунт: закрыть управляемый Firefox, `webctl login`, войти, закрыть, `webctl start`.
- Запись боя: `.studioigor/demo/rec.sh <имя> <отряд a|b|c> <с какой секунды> <секунд> [герой:клип]` → ролик кадрами и лист в `~/.cache/skybound-rec` (шаг ровно 1/30 с, окно может быть не на виду). В /tmp кадры не писать: это оперативная память, переполнится — встанут и сборки, и сам терминал агента.
- Лёгкая сборка для проверок: `cargo rustc -j 6 -p game --bin skybound -- -C strip=debuginfo -C opt-level=1 -C debuginfo=0 -C codegen-units=32`, службой `systemd-run --user -p MemoryMax=4G`. Не совмещать с Blender и чужой компиляцией: systemd-oomd убивает.
- Рисунки интерфейса боя: `art/2d/ui_battle/make_jobs.py` (подсказки) → `gem.sh` (очередь Gemini, аккаунты меняет сам) → `python3 tools/sprites/battle_hud.py`.
