# Промпты Gemini: иконки, умения, герои, фоны

Как пользоваться: к каждому промпту из таблицы добавить общий блок своего раздела. Готовый PNG
положить в `assets/ui_src/<имя файла>` и запустить `python3 tools/make_ui.py` — рисованная версия
заменит временную без правок кода (обрезка фона и размер — скриптом). Героев генерирует
`python3 tools/sprites/gemini_hero.py <герой> design` (описания — в `HEROES` там же), дальше
`keypose.py` и `pack_sheets.py` (см. ENV.md).

Совет: генерировать по 4 варианта, брать лучший; если стиль «уплывает», прикладывать картинкой
уже нарисованную иконку (`assets/ui_src/icon_doubloons.png`, `icon_journals.png`) со словами
«match the style of the attached icon exactly».

**Готово 2026-12-02** (листы в `assets/ui_src/sheets/`, нарезка `python3 tools/make_ui.py sheets [лист]`):
разделы 1–4, кроме пассивок прежних героев. Цели звёзд — лист goals: медальоны в золотой рамке с розой ветров. Шесть героев (раздел 6), Северин и Вейл готовы: образ и боевые позы. Рисовать ещё: остальные враги (7–8), фоны (5). Позы просить ОДНИМ листом 16:9 без образца (семь рисунков одного героя, внешность описать подробно): с образцом Gemini отказывает, а внутри листа лицо и одежда одинаковые. Нарезка — tools/sprites/pose_sheet.py, дальше keypose.py и pack_sheets.py --center.
Листом 3×3 на сером фоне (#D0D0D0), формат 1:1 и без образца Gemini рисует надёжнее всего:
`GEMINI_RATIO=1:1 webctl gemini-image лист.png текст.txt`. Отказы случайные — повторить через полминуты.
Значки статусов в бою — около 22 px: `small_badge` в `make_ui.py` срезает кольцо и делает символ крупнее.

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
| goal_win.png | a waving gold-trimmed pirate flag with a skull, crimson enamel |
| goal_alive.png | a ruby heart between golden laurel branches, emerald enamel |
| goal_squad.png | a black tricorne hat above crossed sabres, sapphire enamel |
| goal_turns.png | an ornate golden hourglass with glowing sand, purple enamel |
| goal_no.png | a glossy red forbidden ring with a diagonal bar and golden outline |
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
| skill_zara_2.png | wind green | a harpoon punching a big hole in a wooden ship hull, planks and splinters flying, enemies staggering |
| skill_taras_0.png | lightning violet | an electrified spiked flail swinging in an arc |
| skill_taras_1.png | violet | an open palm pulling glowing energy out of a dark silhouette |
| skill_taras_2.png | lightning violet | glowing lightning shackles and chains closing around several dark silhouettes, target marks above them |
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
| map/haven.jpg (глава 4, сейчас — перекраска карты главы 1) | Pirate Haven: a lawless floating island crowded with a hundred pirate ships chained together, wooden piers and towers, colorful clan flags, a big powder warehouse, map view from above with ten small open spots for stage markers along a winding route |
| map/heart.jpg (глава 6, сейчас — перекраска карты главы 2) | The Heart of the Storm: a dark empty sky below the storm nest with a giant glowing heart-shaped crystal engine of the old world in the centre, the imperial flagship and fleet anchored around it, map view from above with ten spots for stage markers |
| map/nest.jpg (глава 5, сейчас — перекраска карты главы 3) | The Storm Nest: islands circling inside a giant violet thunderstorm vortex, lightning between rocks, a glowing heart of light far below, map view from above with ten spots for stage markers spiralling inward |
| battle background | Two airship decks side by side from a low side view: ours on the left, the enemy's on the right, clouds below |

## 6. Арты героев (полный рост, для карточки и сплэша)

Для веб-версии Gemini: прикрепить картинкой лист с готовыми героями (стойки Рэна, Каи и Мэй из
`crates/game/assets/units/`) и вставить промпт целиком. Для конвейера анимаций — тот же текст
уже лежит в `tools/sprites/gemini_hero.py` (`python3 tools/sprites/gemini_hero.py <id> design`).

Общий блок:

> The attached sheet shows fighters from my mobile anime sky-pirate gacha game. Match their
> painted art style exactly: clean anime line art, soft cel shading with painterly texture, the
> same proportions, rendering quality and level of detail. Draw ONE character only, full body
> from head to boots, nothing cropped, standing on an invisible floor, facing three-quarters to
> the right of the viewer. Plain pure white background, no floor, no shadow, no text, no frame,
> no other characters.

Сплэш для витрины найма (по желанию, второй запрос с готовым дизайном героя): *Same character
as the attached design, dynamic key-art pose for a gacha summon screen, wind and light effects in
the element color, dramatic low camera angle, upper body to knees, painted background of clouds
and airships, no text.*

### Дрейк (`drake`)

> Character design: Drake, a former imperial navy cannoneer who deserted and became a sky-pirate defender. A tall, broad-chested man in his thirties, a bit taller than the average hero but not a giant, short dark-blond hair singed at the tips, soot smudges on his face, a burn scar on one cheek, a confident lopsided grin. Wears a scorched navy-blue imperial gunner coat with brass buttons and torn-off sleeves over a thick padded leather vest, a bandolier of paper powder charges, a round riveted iron buckler strapped to his left forearm, heavy boots. His weapon is a short heavy blunderbuss with a flared brass muzzle. Powder-orange, navy-blue and brass palette. Stubborn, protective, always steps in front of his friends. Pose: Calm standing pose, the blunderbuss resting on his shoulder, buckler on his arm, confident grin.

### Ива (`iva`)

> Character design: Iva, a young lamplighter and galvanic medic from the ruined cities beneath the clouds. A slim young woman, pale skin, long silver-white hair in a loose side braid, calm kind violet eyes, a few softly glowing blue freckles. Wears a long hooded dark-teal lamplighter coat with brass fittings, a leather apron with medical pouches and glass vials, a small copper galvanic apparatus with coils on her back, fingerless gloves threaded with copper wires. She carries a tall lantern staff with a crackling violet-blue lightning crystal inside the lantern. Violet, teal and brass palette. Gentle and quiet, but brave. Pose: Calm standing pose holding the lantern staff upright beside her, a gentle smile.

### Вик (`vik`)

> Character design: Vik, a quiet sky-pirate saboteur and poisoner. A lean, wiry young man, messy dark hair with a toxic-green streak, narrow sly eyes, a dark cloth mask pulled down around his neck, a small smirk. Wears a dark grey hooded leather jacket covered in straps and pouches, steel bracers, a belt of small glowing green poison vials, fingerless gloves, soft quiet boots. His weapons are two curved steel daggers with green poison dripping from the edges. Steel-grey and toxic-green palette. Calm, precise and a little creepy. Pose: Relaxed standing pose, twirling one dagger in his fingers, the other dagger at his hip, smirking.

### Юна (`yuna`)

> Character design: Yuna, the energetic drummer of the sky-pirate boarding crew. A short, cheerful young woman, bright orange-red hair in two short pigtails, freckles, a big grin, a red headband. Wears a red sky-pirate sailor jacket with gold trim over a striped shirt, a short skirt over dark leggings, sturdy boots; a big brass-rimmed war drum strapped at her hip, two wooden drumsticks in her hands. Powder-orange, red and gold palette. Loud, fearless, full of rhythm. Pose: Standing with a drumstick resting on her shoulder and the other hand on the drum at her hip, big grin.

### Зара (`zara`)

> Character design: Zara, a young sky-pirate harpooner girl of about twenty, lean and athletic, sun-tanned, wind-tousled teal-green hair in a high ponytail with a few braids and feathers, sharp amber eyes, a cocky half smile. Wears a short sleeveless sea-green jacket with wind-whipped tails, a cropped linen shirt, a wide leather belt with brass hooks and coiled rope, fitted trousers tucked into tall boots, fingerless gloves, goggles pushed up on her head. Her weapon is a long brass harpoon gun with a barbed harpoon on a rope. Wind-green, sand and brass palette. Fearless, loves ripping the armour off big targets. Pose: Calm standing pose, the harpoon gun resting on her shoulder, confident smile.

### Тарас (`taras`)

> Character design: Taras, a towering grim sky-pirate brawler in his forties, broad and heavy but not a giant, long black hair tied back, thick black moustache, pale blue eyes that glow faintly with static, small lightning-shaped scars on his neck. Wears a long dark storm-grey leather coat with high collar over a chain-mail shirt, copper coils wrapped around his forearms, heavy boots with iron toe caps. His weapon is a big iron flail: a spiked ball on a chain, crackling with blue electricity. Storm-grey, copper and electric-violet palette. Quiet, stubborn, gets stronger the more he bleeds. Pose: Calm standing pose, the flail chain wrapped around his fist, ball hanging low.

## 7. Новые враги глав 4–5 (сейчас — перекраски прежних)

Для конвейера анимаций — как герои (`gemini_hero.py`, позы idle / attack / skill / hit / death,
лицом **влево**: враги стоят справа). Общий блок — как в разделе 6, но «facing three-quarters to
the LEFT of the viewer».

| id | Кто | Промпт (Character design) |
|---|---|---|
| clan_raider | Налётчик клана | A scruffy sky-pirate raider of a rival clan: patched red bandana, mismatched leather armour, a boarding cutlass and a grappling hook on a rope, gold earrings, wild grin. Rust-red and brown palette. |
| clan_gunner | Пушкарь Морриган | A stocky pirate gunner of Queen Morrigan's clan carrying a small swivel cannon (falconet) on his shoulder, powder-burned leather apron, bandolier of powder charges, goggles. Orange-amber and brass palette. |
| silver_guard | Гвардеец Северина | An elite imperial guardsman in polished silver-white plate armour with spiked pauldrons, tall white plumed helmet, heavy broadsword and a tower shield with a silver eagle. White, silver and navy palette. |
| imperial_duelist | Имперский дуэлянт | A slim imperial duelist in a white-and-navy fencing uniform with a half cape, white gloves, a thin rapier, an arrogant smirk, light on his feet. |
| war_automaton | Абордажный автоматон | A hulking steam-powered boarding automaton of the Empire: riveted dark-steel body, a battering-ram fist and a pincer claw, glowing blue boiler core, imperial eagle painted on the chest. |
| severin | Северин (босс) | Severin, Admiral Vale's personal duelist: a tall elegant man in his thirties with long silver hair tied back, a pristine white uniform coat with gold trim, immaculate white gloves, a long slender sabre, calm honourable expression. White, gold and navy palette. |
| storm_wisp | Буревой огонёк | A small living ball of lightning with a glowing yellow core, crackling tendrils and two bright eyes, floating. |
| thunder_eel | Громовой угорь | A long flying eel made of storm clouds and violet lightning, glowing stripes along its body, open toothy mouth. |
| storm_hound | Грозовая гончая | A lean wolf-like beast made of dark storm cloud, violet lightning running down its spine, glowing eyes, mid-pounce. |
| cloud_wraith | Облачный призрак | A ghostly hooded figure woven from grey mist with long trailing sleeves, pale cold glow inside the hood, soft healing light between its hands. |
| hydra_head | Голова гидры | One serpent head of a storm hydra rising from clouds on a long neck, scales crackling with violet electricity, poison dripping from its fangs. |
| storm_hydra | Штормовая гидра (босс) | A colossal three-headed storm hydra rising from a thunderstorm, each head crowned with lightning, dark violet scales, wings of cloud, the central head roaring. |

## 8. Враги главы 6 (сейчас — перекраски прежних)

| id | Кто | Промпт (Character design) |
|---|---|---|
| vale_marine | Морпех флагмана | An elite imperial flagship marine in dark navy armour with gold trim, a heavy boarding broadsword and a small round shield, stern face under a tall black helmet. |
| flagship_gunner | Канонир флагмана | An imperial flagship musketeer in a dark navy coat with gold buttons, a long rifled musket with a brass spyglass sight, calm marksman's squint. |
| imperial_alchemist | Имперский алхимик | An imperial field alchemist in a green-stained leather coat and a brass-and-glass gas mask, belts of glowing green vials, throwing a flask. |
| heart_spark | Искра Сердца | A swirling spark of white-gold storm energy shaped like a small comet with a glowing core, trailing wind ribbons. |
| vale | Адмирал Вейл (босс) | Admiral Vale: a tall cold aristocrat in his fifties in an immaculate black-and-gold admiral's uniform with epaulettes and a long cape, grey slicked hair, monocle, an engraved flintlock pistol in one hand, polite icy smile. |
| heart_guardian | Страж Сердца (босс) | An ancient colossal guardian automaton of the old world made of white stone and gold, glowing runes and a radiant heart-crystal in its chest, huge fists, shielding light around it. |
