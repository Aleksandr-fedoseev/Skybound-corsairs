# Промпты Gemini: иконки, умения, герои, фоны

Как пользоваться: к каждому промпту из таблицы добавить общий блок своего раздела. Готовый PNG
положить в `assets/ui_src/<имя файла>` и запустить `python3 tools/make_ui.py` — рисованная версия
заменит временную без правок кода (обрезка фона и размер — скриптом). Героев генерирует
`python3 tools/sprites/gemini_hero.py <герой> design` (описания — в `HEROES` там же), дальше
`keypose.py` и `pack_sheets.py` (см. ENV.md).

Совет: генерировать по 4 варианта, брать лучший; если стиль «уплывает», прикладывать картинкой
уже нарисованную иконку (`assets/ui_src/icon_doubloons.png`, `icon_journals.png`) со словами
«match the style of the attached icon exactly».

## 1. Иконки ресурсов и интерфейса (64–96 px)

Общий блок:

> Single 2D game icon for a mobile anime sky-pirate gacha game. Painted style: clean shapes,
> thick dark-brown outline, soft cel shading with a painterly texture, warm light from the
> top-left, a small glossy highlight. Polished brass and warm wood accents where it fits.
> One object only, centered, three-quarter view, slightly tilted, fills 80% of the frame.
> Readable at 32 px: simple silhouette, high contrast, no tiny details. No text, no letters,
> no numbers, no frame, no background scene. Plain flat magenta background (#FF00FF).

| Файл | Сейчас | Промпт |
|---|---|---|
| icon_supplies.png | мешок-капля, плохо читается | A plump canvas ration sack tied with rope at the neck, a loaf of bread and a salted fish peeking out, a small wooden barrel tag on the rope. |
| icon_silver.png | перекрашенный дублон | A single silver coin with an engraved airship silhouette and a ring of small rivets, cool blue-white shine. |
| icon_storm_cores.png | рисованная скриптом | A glowing violet storm core: a faceted crystal orb with a tiny lightning storm swirling inside, brass cage around it. |
| icon_letters.png | рисованная скриптом | A folded recruitment letter on parchment sealed with a red wax seal stamped with a skull and wings, a quill feather tucked under it. |
| icon_figureheads.png | рисованная скриптом | A small carved wooden ship figurehead of a winged maiden, gilded edges, on a brass mount. |
| icon_power.png | рисованная скриптом | Two crossed gilded cutlasses over a round brass shield with a glowing gold star — a "power" emblem. |
| icon_hold.png | рисованная скриптом | An open wooden cargo crate overflowing with coins, a rolled map and a small barrel. |
| icon_settings.png | рисованная скриптом | A brass ship's wheel with a small gear in the center. |
| icon_ladder.png | рисованная скриптом | A rope ladder with wooden rungs ending in a gold laurel crown at the top. |
| icon_energy.png | рисованная скриптом | A bright cyan lightning bolt inside a round brass gauge, glowing. |
| icon_stats.png | рисованная скриптом | A small parchment scroll with three painted bars (red, green, blue) like a battle report, brass roller ends. |
| icon_lock.png | рисованная скриптом | A heavy brass padlock with a keyhole, slightly worn. |
| icon_talk.png | рисованная скриптом | A cream speech bubble with three dots, a small rope knot hanging from its tail. |
| bond.png / bond_empty.png | рисованная скриптом | Two interlocked golden chain links (for "empty": the same links in dull dark iron). |
| star.png / star_empty.png | есть | — |

## 2. Значки целей, стихий, классов, статусов (64–96 px, круглые)

Общий блок:

> Round 2D game badge for a mobile anime sky-pirate game: a coin-like medallion with a polished
> brass rim and a dark inner disc, a bold simple symbol in the center, painted cel-shaded style,
> thick outline, readable at 24 px. No text, no letters, no numbers. Plain flat magenta
> background (#FF00FF).

| Файл | Символ в центре |
|---|---|
| element_wind.png | three swirling green wind streaks |
| element_lightning.png | a violet lightning bolt |
| element_powder.png | a black round bomb with a lit sparking fuse, orange glow |
| element_steel.png | a grey steel cog wheel |
| element_mist.png | a pale blue cloud with drifting mist lines |
| class_tank.png | a heater shield with a steel boss (без меча!) |
| class_damage.png | two crossed sabres |
| class_support.png | a green potion flask with small wings |
| goal_win.png | a red pennant flag on a short pole |
| goal_alive.png | three small green figures standing together |
| goal_squad.png | one green figure standing alone |
| goal_turns.png | a brass hourglass with golden sand |
| goal_no.png | a red prohibition ring with a diagonal slash, transparent center |
| status_burn.png | a bright orange flame |
| status_blind.png | an eye covered by a dark smoky band |
| status_mark.png | a red target reticle |
| status_knocked.png | three golden stars circling |
| status_regen.png | a green cross with a soft glow |
| status_empower.png | a sword pointing up with a golden up-arrow |
| status_fortify.png | a blue shield with a white rim |
| status_poison.png | a green poison drop with a bubble |
| status_sunder.png | a cracked grey shield |
| status_taunt.png | a red exclamation mark on a shouting mouth shape |

## 3. Значки умений и пассивок (128 px, в латунном кольце)

Общий блок:

> Circular skill icon for a mobile anime sky-pirate gacha game: a dynamic painted illustration
> inside a polished brass ring, dramatic lighting, strong silhouette, the main color is the hero's
> element color (given below), readable at 48 px. No text, no letters, no character faces close-up.
> Plain flat magenta background (#FF00FF) outside the ring.

| Файл | Цвет | Что изображено |
|---|---|---|
| skill_drake_0.png | powder orange | a short brass blunderbuss firing a big orange muzzle flash |
| skill_drake_1.png | powder orange | an iron buckler being struck by a blunderbuss stock, shockwave rings — a challenge |
| skill_drake_2.png | powder orange | a lit powder keg exploding, cracked armor plates flying |
| skill_iva_0.png | lightning violet | a small spark discharge jumping from fingertips |
| skill_iva_1.png | lightning violet | a glowing violet dome shield made of hexagons |
| skill_iva_2.png | lightning violet | a defibrillator-like lightning heart restarting with a burst of light |
| skill_vik_0.png | steel grey + poison green | a dagger dripping green poison |
| skill_vik_1.png | steel grey | a blade splitting a steel breastplate in two |
| skill_vik_2.png | poison green | a bursting green plague cloud with skull-shaped bubbles |
| skill_yuna_0.png | powder orange | a drumstick hitting a war drum, sound rings |
| skill_yuna_1.png | powder orange | a war drum with glowing energy notes flying upward |
| skill_yuna_2.png | powder orange | a marching banner with drums and charging silhouettes behind |
| skill_zara_0.png | wind green | a barbed harpoon flying with its rope uncoiling |
| skill_zara_1.png | wind green | a harpoon ripping a glowing shield into shards |
| skill_zara_2.png | wind green | a fan of glowing green harpoons in a whirlwind |
| skill_taras_0.png | lightning violet | an electrified spiked flail swinging, energy wisp flowing back |
| skill_taras_1.png | violet | an open palm pulling glowing energy out of a dark silhouette |
| skill_taras_2.png | lightning violet | a ring of lightning around a spinning flail, energy streams converging |
| passive_*.png | цвет стихии героя | символ пассивки: Дрейк — шипованный щит; Ива — щит с искрами; Вик — кинжал и капля яда; Юна — барабан с нотами; Зара — расколотый щит и гарпун; Тарас — щит-сердце с молнией |

## 4. Карточки Активностей (крупные, ~220×240, без фона)

Общий блок:

> Painted 2D illustration for an activity card in a mobile anime sky-pirate game, isolated
> object on a small floating cloud platform, same style as a fantasy airship over a sea of
> clouds, warm light, soft cel shading, no characters' faces, no text. Plain flat magenta
> background (#FF00FF).

| Файл | Что изображено |
|---|---|
| act_event.png | A festive sky-port pier with colorful flags, lanterns and a small regatta sail-boat — "weekly event" (сейчас временно стоит сундук) |
| act_boss.png | есть (Левиафан в грозе) — можно оставить |
| act_contracts.png | есть |

## 5. Фоны глав 4–5 и боёв (540×960, вертикальные)

Общий блок (без пурпурного фона):

> Vertical 9:16 painted background for a mobile anime sky-pirate game, fantasy airships above a
> sea of clouds, soft depth of field, no characters, no text, calm readable area in the middle.

| Файл | Что изображено |
|---|---|
| map chapter 4 | A chain of floating ice islands in a frozen upper sky, crystal spires, aurora — map view from above with small islands for stage markers |
| map chapter 5 | The imperial capital fleet anchored around a giant floating fortress city, searchlights through clouds |
| battle background | Two airship decks side by side from a low side view: ours on the left, the enemy's on the right, clouds below |
