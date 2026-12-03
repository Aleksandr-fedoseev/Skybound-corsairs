#!/usr/bin/env python3
"""Рисованный боец через Gemini: сначала образ героя, потом его ключевые позы по этому образу.

  python3 tools/sprites/gemini_hero.py borg design        # образ (art/2d/borg/design.png)
  python3 tools/sprites/gemini_hero.py borg idle attack   # позы по образу
  python3 tools/sprites/gemini_hero.py borg               # всё, чего ещё нет

Образец стиля — стойки готовых бойцов из их спрайт-листов (STYLE_FROM). Позы — на белом фоне,
дальше их режет tools/sprites/keypose.py. Описание героя и поз — в HEROES ниже.
Ключ: GEMINI_API_KEY или ~/.config/skybound-corsairs/gemini.key (в репозиторий не кладём).
"""
import base64
import io
import json
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import gemini_ui  # noqa: E402  (тот же вызов API и ключ)

ROOT = Path(__file__).resolve().parents[2]
STYLE_FROM = ["ren", "kaya", "mei"]

STYLE = (
    "The attached sheet shows fighters from my mobile anime sky-pirate gacha game. Match their "
    "painted art style exactly: clean anime line art, soft cel shading with painterly texture, "
    "the same proportions, rendering quality and level of detail. "
)
SOLO = (
    "Draw ONE character only, full body from head to boots, nothing cropped, standing on an "
    "invisible floor, facing three-quarters to the right of the viewer. Plain pure white "
    "background, no floor, no shadow, no text, no frame, no other characters. "
)

HEROES = {
    "borg": {
        "who": (
            "Borg, a huge good-natured former convict giant who became a sky-pirate boarder. "
            "About two heads taller and much broader than the other heroes: massive shoulders, "
            "thick arms, a round strong belly, short reddish-brown beard, shaved head with a "
            "small scar, kind cheerful eyes. Wears a torn striped prison shirt with rolled "
            "sleeves under a battered steel shoulder plate and a leather harness, heavy work "
            "trousers, big boots, a broken iron shackle still on one wrist. His weapon is a "
            "big iron boarding hook (grappling hook) on a thick chain. Steel-grey and rust-"
            "orange palette. Friendly, a little goofy, but a fearsome brawler."
        ),
        "poses": {
            "design": "Calm neutral standing pose, hook resting on his shoulder, friendly smile.",
            "idle": "Battle-ready but relaxed stance, feet apart, the boarding hook held low "
                    "in his right hand with the chain wrapped around the forearm, grinning.",
            "attack": "Swinging the boarding hook forward at an enemy on the right in a wide "
                      "horizontal arc, chain stretched, body twisted into the swing.",
            "skill": "Shoulder-ram charge to the right: leaning forward low, steel shoulder "
                     "plate first, one boot pushing off, dust kicked up behind him.",
            "ult": "Roaring with both fists raised, a shining steel-blue aura and metal sparks "
                   "around his body, chain whirling around him, muscles tensed.",
            "hit": "Staggering back from a hit, one arm raised to shield his face, grimacing.",
            "death": "Defeated: kneeling on one knee, head down, leaning on the hook planted "
                     "in the floor, exhausted.",
            "victory": "Laughing happily with one fist raised high, the other hand patting his "
                       "belly, hook hanging from his shoulder.",
        },
    },
    "zara": {
        "who": (
            "Zara, a young sky-pirate harpooner girl of about twenty, lean and athletic, sun-"
            "tanned, wind-tousled teal-green hair in a high ponytail with a few braids and "
            "feathers, sharp amber eyes, a cocky half smile. Wears a short sleeveless sea-green "
            "jacket with wind-whipped tails, a cropped linen shirt, a wide leather belt with "
            "brass hooks and coiled rope, fitted trousers tucked into tall boots, fingerless "
            "gloves, goggles pushed up on her head. Her weapon is a long brass harpoon gun with "
            "a barbed harpoon on a rope. Wind-green, sand and brass palette. Fearless, loves "
            "ripping the armour off big targets."
        ),
        "poses": {
            "design": "Calm standing pose, the harpoon gun resting on her shoulder, confident smile.",
            "idle": "Light battle stance, knees bent, harpoon gun held at the hip pointing right, "
                    "rope loop in her other hand.",
            "attack": "Firing the harpoon gun to the right, the barbed harpoon flying out with its "
                      "rope uncoiling, a puff of air at the muzzle.",
            "skill": "Yanking the harpoon rope back with both hands, leaning back, as if tearing "
                     "a shield off an enemy on the right; metal shards flying.",
            "ult": "Firing her most powerful shot to the right: the harpoon just leaving the muzzle glows bright turquoise "
                   "and is wrapped in a tight spiral of turquoise wind, her hair and jacket tails blown back.",
            "hit": "Knocked back by a hit, one arm thrown up, wincing.",
            "death": "Defeated: sitting on the floor, harpoon gun dropped beside her, head low.",
            "victory": "Spinning the harpoon gun and resting it on her shoulders behind her neck, "
                       "winking at the viewer.",
        },
    },
    "taras": {
        "who": (
            "Taras, a towering grim sky-pirate brawler in his forties, broad and heavy but not "
            "a giant, long black hair tied back, thick black moustache, pale blue eyes that "
            "glow faintly with static, small lightning-shaped scars on his neck. Wears a long "
            "dark storm-grey leather coat with high collar over a chain-mail shirt, copper "
            "coils wrapped around his forearms, heavy boots with iron toe caps. His weapon is a "
            "big iron flail: a spiked ball on a chain, crackling with blue electricity. Storm-"
            "grey, copper and electric-violet palette. Quiet, stubborn, gets stronger the more "
            "he bleeds."
        ),
        "poses": {
            "design": "Calm standing pose, the flail chain wrapped around his fist, ball hanging low.",
            "idle": "Heavy battle stance, feet wide, flail swinging slowly at his side, sparks "
                    "running along the chain.",
            "attack": "Swinging the electrified flail in an overhead arc at an enemy on the right, "
                      "chain stretched, blue sparks trailing.",
            "skill": "Pulling glowing violet energy out of an enemy on the right with his open "
                     "palm, the energy streaming into his chest, flail held back.",
            "ult": "Throwing his chain forward to the right, it splits into crackling lightning "
                   "shackles that bind several enemies, glowing target marks above them.",
            "hit": "Taking a hit with gritted teeth, barely moving, one shoulder pushed back.",
            "death": "Defeated: kneeling, one hand on the ground, flail lying beside him.",
            "victory": "Standing tall, flail resting on his shoulder, a rare faint smile.",
        },
    },
    "drake": {
        "who": (
            "Drake, a former imperial navy cannoneer who deserted and became a sky-pirate "
            "defender. A tall, broad-chested man in his thirties, a bit taller than the average "
            "hero but not a giant, short dark-blond hair singed at the tips, soot smudges on his "
            "face, a burn scar on one cheek, a confident lopsided grin. Wears a scorched navy-blue "
            "imperial gunner coat with brass buttons and torn-off sleeves over a thick padded "
            "leather vest, a bandolier of paper powder charges, a round riveted iron buckler "
            "strapped to his left forearm, heavy boots. His weapon is a short heavy blunderbuss "
            "with a flared brass muzzle. Powder-orange, navy-blue and brass palette. Stubborn, "
            "protective, always steps in front of his friends."
        ),
        "poses": {
            "design": "Calm standing pose, the blunderbuss resting on his shoulder, buckler on "
                      "his arm, confident grin.",
            "idle": "Defensive battle stance, feet wide, iron buckler raised in front of his "
                    "chest, blunderbuss held low in his right hand, ready.",
            "attack": "Firing the blunderbuss point-blank at an enemy on the right, a big orange "
                      "muzzle flash and puff of smoke, recoil pushing his shoulder back.",
            "skill": "Taunting the enemies: banging the blunderbuss stock against his iron "
                     "buckler and shouting a challenge to the right, chest pushed forward.",
            "ult": "Hurling a lit powder keg to the right with both hands, the fuse spitting "
                   "sparks, an orange fiery glow around him.",
            "hit": "Staggering back behind his raised buckler from a heavy hit, gritting his teeth.",
            "death": "Defeated: kneeling on one knee, leaning on the blunderbuss planted in the "
                     "floor, buckler hanging, head down.",
            "victory": "Firing the blunderbuss straight up into the sky in celebration, laughing, "
                       "smoke curling from the muzzle.",
        },
    },
    "iva": {
        "pronoun": "her",
        "who": (
            "Iva, a young lamplighter and galvanic medic from the ruined cities beneath the "
            "clouds. A slim young woman, pale skin, long silver-white hair in a loose side braid, "
            "calm kind violet eyes, a few softly glowing blue freckles. Wears a long hooded "
            "dark-teal lamplighter coat with brass fittings, a leather apron with medical pouches "
            "and glass vials, a small copper galvanic apparatus with coils on her back, "
            "fingerless gloves threaded with copper wires. She carries a tall lantern staff with "
            "a crackling violet-blue lightning crystal inside the lantern. Violet, teal and brass "
            "palette. Gentle and quiet, but brave."
        ),
        "poses": {
            "design": "Calm standing pose holding the lantern staff upright beside her, a gentle "
                      "smile.",
            "idle": "Ready stance, holding the lantern staff forward in both hands, small "
                    "violet sparks crackling around the lantern.",
            "attack": "Thrusting the lantern staff forward, a violet lightning bolt arcing from "
                      "the lantern to an enemy on the right.",
            "skill": "Raising the lantern high above her head, a translucent glowing bubble of "
                     "violet-blue light spreading around her like a protective shield.",
            "ult": "Kneeling on one knee with both palms pressed forward, a bright surge of "
                   "healing blue-white lightning rising upward in a column of sparks, her braid "
                   "lifted by the energy.",
            "hit": "Flinching back from a hit, shielding her face with one arm, the lantern "
                   "swinging.",
            "death": "Defeated: sitting collapsed on the floor, the lantern staff lying beside "
                     "her with its light dimmed.",
            "victory": "Holding the glowing lantern up happily with a warm smile, the other hand "
                       "waving.",
        },
    },
    "vik": {
        "who": (
            "Vik, a quiet sky-pirate saboteur and poisoner. A lean, wiry young man, messy dark "
            "hair with a toxic-green streak, narrow sly eyes, a dark cloth mask pulled down "
            "around his neck, a small smirk. Wears a dark grey hooded leather jacket covered in "
            "straps and pouches, steel bracers, a belt of small glowing green poison vials, "
            "fingerless gloves, soft quiet boots. His weapons are two curved steel daggers with "
            "green poison dripping from the edges. Steel-grey and toxic-green palette. Calm, "
            "precise and a little creepy."
        ),
        "poses": {
            "design": "Relaxed standing pose, twirling one dagger in his fingers, the other "
                      "dagger at his hip, smirking.",
            "idle": "Low crouched ready stance, both daggers held in reverse grip, weight on "
                    "the toes, watching the enemy on the right.",
            "attack": "Quick slash at an enemy on the right with a dagger, a thin trail of "
                      "green poison following the blade.",
            "skill": "Lunging forward and driving a dagger point-first into enemy armor on the "
                     "right, sparks and cracks flying from the impact.",
            "ult": "Throwing several glowing green poison vials to the right in a wide spray, "
                   "the vials bursting into a thick toxic green cloud.",
            "hit": "Recoiling from a hit, twisting away, one arm raised.",
            "death": "Defeated: on one knee, one dagger dropped on the floor, hand pressed to "
                     "his side.",
            "victory": "Flipping a dagger into the air and catching it, grinning, the mask "
                       "pulled half up.",
        },
    },
    "yuna": {
        "pronoun": "her",
        "who": (
            "Yuna, the energetic drummer of the sky-pirate boarding crew. A short, cheerful "
            "young woman, bright orange-red hair in two short pigtails, freckles, a big grin, a "
            "red headband. Wears a red sky-pirate sailor jacket with gold trim over a striped "
            "shirt, a short skirt over dark leggings, sturdy boots; a big brass-rimmed war drum "
            "strapped at her hip, two wooden drumsticks in her hands. Powder-orange, red and "
            "gold palette. Loud, fearless, full of rhythm."
        ),
        "poses": {
            "design": "Standing with a drumstick resting on her shoulder and the other hand on "
                      "the drum at her hip, big grin.",
            "idle": "Bouncy ready stance, drumsticks raised over the drum at her hip, tapping a "
                    "beat.",
            "attack": "Striking her war drum hard, a golden shockwave ring of sound blasting "
                      "toward an enemy on the right.",
            "skill": "A fast drum roll with both sticks, glowing golden musical rings radiating "
                     "around her.",
            "ult": "Leaping in the air and beating the drum held high over her head, shouting "
                   "a battle cry, golden energy bursting around her.",
            "hit": "Knocked back from a hit, hugging her drum, wincing.",
            "death": "Defeated: sitting on the floor leaning against her drum, drumsticks "
                     "dropped, dizzy.",
            "victory": "Twirling both drumsticks and winking, one foot kicked up, happy.",
        },
    },
    # Боссы: стоят справа, поэтому смотрят влево.
    "severin": {
        "facing": "left",
        "who": (
            "Severin, Admiral Vale's personal duelist: a tall elegant man in his thirties with "
            "long silver hair tied back, a pristine white uniform coat with gold trim, immaculate "
            "white gloves, a long slender sabre, calm honourable expression. White, gold and navy "
            "palette."
        ),
        "poses": {
            "design": "Calm upright standing pose, the sabre lowered at his side, the other hand "
                      "behind his back.",
            "idle": "Classic duelling guard, side-on, the sabre pointed at the opponent on the "
                    "left, the free hand behind his back, coat tails hanging still.",
            "attack": "A long precise fencing lunge to the left, sabre arm fully stretched, coat "
                      "tails flying back.",
            "skill": "A spinning sabre slash, the blade leaving a thin silver arc around him, "
                     "coat and hair swirling.",
            "ult": "Sabre raised upright before his face in a duellist's salute, the blade shining "
                   "with bright silver-gold light, sharp gusts of wind around him.",
            "hit": "Knocked half a step back, free hand pressed to his shoulder, teeth clenched, "
                   "hair loosened.",
            "death": "Defeated: down on one knee, leaning on the sabre planted in the floor, head "
                     "bowed with dignity.",
        },
    },
    "vale": {
        "facing": "left",
        "who": (
            "Admiral Vale: a tall cold aristocrat in his fifties in an immaculate black-and-gold "
            "admiral's uniform with epaulettes and a long cape, grey slicked hair, monocle, an "
            "engraved flintlock pistol in one hand, polite icy smile."
        ),
        "poses": {
            "design": "Upright commanding pose, the pistol held low, the other hand behind his "
                      "back, the cape falling straight.",
            "idle": "Standing tall and relaxed, the pistol held at his hip towards the left, chin "
                    "raised, icy smile.",
            "attack": "Firing the pistol to the left with a straight arm, muzzle flash and smoke, "
                      "face unmoved.",
            "skill": "Commanding gesture: one gloved hand thrown forward to the left giving the "
                     "order to fire, the cape flaring.",
            "ult": "Both arms spread, the cape billowing, violet storm lightning gathering around "
                   "his raised hand, cold triumphant look.",
            "hit": "Recoiling from a hit, monocle flying off, one arm shielding his chest, "
                   "outraged look.",
            "death": "Defeated: fallen to his knees, the pistol dropped beside him, uniform torn, "
                     "staring down in disbelief.",
        },
    },
}


def b64(im):
    buf = io.BytesIO()
    im.convert("RGB").save(buf, "JPEG", quality=90)
    return base64.b64encode(buf.getvalue()).decode()


def style_sheet():
    """Стойки готовых бойцов рядом на белом — образец стиля."""
    anim = json.loads((ROOT / "data/animated.json").read_text())
    figs = []
    for unit in STYLE_FROM:
        a = anim[unit]
        w, h = a["frame"]
        sheet = Image.open(ROOT / "crates/game/assets" / a["sheet"]).convert("RGBA")
        figs.append(sheet.crop((0, 0, w, h)))
    out = Image.new("RGB", (sum(f.width for f in figs) + 40 * len(figs), 420), "white")
    x = 20
    for f in figs:
        out.paste(f, (x, 18), f)
        x += f.width + 40
    return out


def generate(parts, api_key):
    body = {
        "contents": [{"parts": parts}],
        "generationConfig": {"responseModalities": ["IMAGE"], "imageConfig": {"aspectRatio": "3:4"}},
    }
    # Тот же запрос, что в gemini_ui.generate, но с несколькими картинками-образцами.
    import urllib.request
    import urllib.error
    import time

    url = f"https://generativelanguage.googleapis.com/v1beta/models/{gemini_ui.MODEL}:generateContent"
    req = urllib.request.Request(
        url,
        data=json.dumps(body).encode(),
        headers={"content-type": "application/json", "x-goog-api-key": api_key},
    )
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=240) as r:
                data = json.load(r)
            break
        except urllib.error.HTTPError as e:
            msg = e.read().decode()[:300]
            if e.code in (429, 500, 503) and attempt < 2:
                print(f"   повтор ({e.code})")
                time.sleep(20)
                continue
            raise SystemExit(f"Ошибка API {e.code}: {msg}")
    for cand in data.get("candidates", []):
        for part in cand.get("content", {}).get("parts", []):
            blob = part.get("inlineData") or part.get("inline_data")
            if blob:
                return Image.open(io.BytesIO(base64.b64decode(blob["data"])))
    raise SystemExit(f"В ответе нет картинки: {json.dumps(data)[:300]}")


def main():
    hero = sys.argv[1]
    spec = HEROES[hero]
    out = ROOT / "art/2d" / hero
    out.mkdir(parents=True, exist_ok=True)
    solo = SOLO.replace("to the right", f"to the {spec.get('facing', 'right')}")
    wanted = sys.argv[2:] or [p for p in spec["poses"] if not (out / f"{p}.png").exists()]
    api_key = gemini_ui.key()
    style = {"inline_data": {"mime_type": "image/jpeg", "data": b64(style_sheet())}}
    for pose in wanted:
        parts = [style]
        if pose == "design":
            text = STYLE + solo + "Character design: " + spec["who"] + " Pose: " + spec["poses"][pose]
        else:
            design = out / "design.png"
            if not design.exists():
                raise SystemExit("Сначала образ: gemini_hero.py <герой> design")
            parts.append({"inline_data": {"mime_type": "image/jpeg", "data": b64(Image.open(design))}})
            text = (
                STYLE + "The second picture is the character design of " + hero.capitalize()
                + f". Keep {spec.get('pronoun', 'his')} face, body, outfit, colors and weapon "
                "exactly the same. " + solo
                + "Pose: " + spec["poses"][pose]
            )
        parts.append({"text": text})
        print(f"{hero}/{pose} …", flush=True)
        im = generate(parts, api_key)
        im.convert("RGB").save(out / f"{pose}.png")
        print(f"   → {out / f'{pose}.png'} {im.size}")


if __name__ == "__main__":
    main()
