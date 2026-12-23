# Assets — Skybound Corsairs

<!-- Phase 5 (references/assets.md). -->

## Inventory
<!-- one line per asset card (references/assets.md): name · category · style · budget · source · status -->
| asset | category | style | budget | source | status |
|---|---|---|---|---|---|

## Strategy by category
| category | source (pack / Blender / procedural / generation / user) | why | status |
|---|---|---|---|
| бой (прототип) | заглушки: фигуры и текст в коде | стиль ещё не выбран (решение #10) | plan |

## Conventions
Отложено до фазы 5. Шрифты: Noto Sans (OFL) в crates/game/assets/fonts.

## Requests to the user
- none

## License registry
| asset / pack | source (URL) | license | author | path | attribution |
|---|---|---|---|---|---|
| позы Мэй, Соры, Лиры (по 4 рисунка) | Gemini (nano-banana), аккаунт пользователя, по разворотам из art/references/nano-banana | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/{mei,sora,lira}, crates/game/assets/units/ | — |
| позы Каи (4 рисунка) | Gemini (nano-banana), аккаунт пользователя, по развороту из art/references/nano-banana | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/kaya, crates/game/assets/units/kaya.png | — |
| фоны боя главы 1 (1-1, 1-2, 1-3, 1-boss) | Gemini (nano-banana), аккаунт пользователя | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/bg, crates/game/assets/battle/1-*.jpg | — |
| позы врагов: морпех, стрелок, скат (по 3), левиафан (4) | Gemini (nano-banana), аккаунт пользователя, по разворотам из art/references/nano-banana/enemies | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/{imperial_marine,imperial_gunner,storm_ray,storm_leviathan}, crates/game/assets/units/ | — |
| позы героинь: ульта, победа, поражение (Кая, Мэй, Сора, Лира), новый удар Каи | Gemini (nano-banana), аккаунт пользователя, по стойке героини | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/{kaya,mei,sora,lira}, crates/game/assets/units/ | — |
| эффекты Соры: смерч, серп порыва | Gemini (nano-banana), аккаунты пользователя, рисунок на чёрном → прозрачность (tools/sprites/fx_textures.py) | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/fx, crates/game/assets/fx/{tornado,gust}.png | — |
| позы Рэна: спокойная стойка, выпад (замах и укол) | Gemini (nano-banana), аккаунт пользователя, по его прежнему рисунку | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/ren, crates/game/assets/units/ren.png | — |
| круговой удар Рэна (8 кадров оборота) | движение Double_Blade_Spin из библиотеки Meshy на его модели, кадры перерисованы в Gemini (tools/sprites/painted_frames.py) | Meshy — по подписке команды; Gemini — по условиям Google, проверить перед релизом | команда | art/meshy/ren, art/2d/ren/spin, crates/game/assets/units/ren.png | — |
| позы Рэна: ульта, удар, поражение, победа | Gemini (nano-banana), аккаунт пользователя, по развороту из art/references/nano-banana/heroes/ren.jpeg | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/ren, crates/game/assets/units/ren.png | — |
| разрез и укол клинка | свои (tools/sprites/fx_textures.py) | свои | команда | crates/game/assets/fx/{slash,thrust}.png | — |
| кольцо кругового взмаха (fx/whirl.png) | сделано нами: tools/sprites/fx_textures.py | своё | команда | crates/game/assets/fx/whirl.png | — |
| грозовая туча, свечение | свои (шум и градиент в tools/sprites/fx_textures.py) | свои | команда | crates/game/assets/fx/{storm_cloud,glow}.png | — |
| спрайт-листы Каи и Мэй | Meshy (image-to-3D, авториг, библиотека анимаций) по референсам nano-banana | по условиям подписки Meshy пользователя — проверить перед релизом | команда | crates/game/assets/units/ | — |
| корабль-разрез на главной: корпус, улучшенные таверна/пушки/трюм/ветроловы, заколоченная комната, леса | Gemini (nano-banana), аккаунт пользователя; улучшения — правки того же рисунка, вырезаны по рамкам (tools/sprites/ship_rooms.py) | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/ship, crates/game/assets/ship | — |
| пропеллер на корме корабля-разреза | Gemini (nano-banana), аккаунт пользователя | по условиям Google на сгенерированный контент — проверить перед релизом | команда | art/2d/ship/propeller.png, crates/game/assets/ship/propeller.png | — |
| комната Камбуза в разрезе «Ласточки», иконки Камбуза, Мастерской и Кают, пассивки семи прежних героев; умения и пассивки шести новых героев, стихии, цели, статусы, классы, снаряжение, сундуки, ресурсы, картинка ивента | Gemini (nano-banana), аккаунт пользователя, листами через webctl | по условиям Google на сгенерированный контент — проверить перед релизом | команда | assets/ui_src/sheets, crates/game/assets/ui | — |
| образы Дрейка, Ивы, Вика, Юны, Зары, Тараса и боссов Северина и Вейла: портреты, карточки, по 6–7 боевых поз | Gemini (nano-banana), аккаунт пользователя, через webctl; исходники art/2d/<герой>/design.png и poses.png не в git | по условиям Google на сгенерированный контент — проверить перед релизом | команда | crates/game/assets/units, crates/game/assets/ui | — |
| позы и портреты 16 врагов глав 4–6 (Штормовая гидра и её головы, Страж Сердца, гончая, угорь, огонёк, призрак, автоматон, гвардеец, дуэлянт, налётчик, пушкарь, морпех, канонир, алхимик, Искра) | Gemini (nano-banana), аккаунт пользователя, через webctl; исходники art/2d/<враг>/poses.png не в git | по условиям Google на сгенерированный контент — проверить перед релизом | команда | crates/game/assets/units, crates/game/assets/ui | — |
| карты глав 4–6 (Пиратская гавань, Гнездо бури, Сердце Бури) | Gemini (nano-banana), аккаунт пользователя, через webctl; исходники art/2d/map не в git | по условиям Google на сгенерированный контент — проверить перед релизом | команда | crates/game/assets/map/{haven,nest,heart}.jpg | — |
| небо боёв глав 2–6 (имперский город днём и в сумерках, мир под облаками, маяк глубин, гавань на закате, воронка бури, Сердце) | Gemini (nano-banana), аккаунт пользователя, через webctl; корабли — перекраска сцен главы 1 (tools/sprites/scene_variants.py) | по условиям Google на сгенерированный контент — проверить перед релизом | команда | crates/game/assets/battle/scene/{city*,under*,kraken,haven*,nest,heart*} | — |
| фоны карточек и эмблемы трёх уровней призыва в Таверне (Матросский, Корсарский, Капитанский) | Gemini (Nano Banana), через встроенный генератор изображений | по условиям Google на сгенерированный контент — проверить перед релизом | команда | assets/ui_src/tavern_card_{sailor,corsair,captain}.jpg, crates/game/assets/ui/tavern_card_{sailor,corsair,captain}.jpg, crates/game/assets/ui/emblem_{sailor,corsair,captain}.png | — |
| 6 парящих островов экрана «Активности» — Небесный архипелаг (Ивент недели, Босс недели, Бездна, Руины, Арена, Экспедиции) | Gemini (Nano Banana), через встроенный генератор изображений; вырезаны с хромакея `#FF00FF` | по условиям Google на сгенерированный контент — проверить перед релизом | команда | assets/ui_src/island_{event,boss,abyss,ruins,arena,expeditions}.jpg, crates/game/assets/ui/island_{event,boss,abyss,ruins,arena,expeditions}.png | — |
