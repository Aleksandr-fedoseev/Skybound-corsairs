#!/usr/bin/env python3
"""Рисунки поз героев для кукол Blender: подсказки и очередь Gemini.

  python3 tools/sprites/hero_poses.py tess iva …   # art/2d/<облик>/puppet_src/prompt_*.txt и строки очереди в art/2d/poses.tsv
  tools/sprites/hero_poses.sh                      # рисует очередь по порядку, готовое пропускает

Сначала рисуется final (герой на пурпурном фоне по нынешнему облику), остальные позы — по нему.
Поза с двойкой на конце — точечная правка рисунка без двойки.
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SIDE = "The hero faces and acts toward the RIGHT side of the picture, where the enemies are. "
STYLE = "the same clean anime line art, rich colors, soft cel shading, the same adult body proportions and scale in the frame. "
END = (" Two hands with five fingers each. Fully and modestly clothed. A vertical cut-out sprite: one character only, full body from head to boots, nothing cropped, wide margins, absolutely no scenery. "
       "Plain flat solid magenta background (#FF00FF) also visible in every gap. No floor, no shadow, no magic effects, no sparks, no motion lines, no glow outside the outlines, no text.")

HEROES = {
    "drake": dict(art="knight", ref="art/2d/drake/design.png",
        who="adult broad-shouldered knight, short swept brown hair, thin scar on the cheek, silver plate armor with gold trim, high navy collar with orange inside, winged gold ornaments on the pauldron and the elbow, brown belts with a pouch, a long split navy coat with gold edging and orange lining, brown boots with steel greaves; a longsword with a gold crossguard in his right hand (the hand on the LEFT side of the picture) and a tall kite shield with a gold frame and one big pale blue crystal on his left arm (on the RIGHT side of the picture). Exactly one sword and one shield, the blade is straight, whole and fully visible",
        # Рука с мечом — отдельная деталь: тело без неё и сама рука рисуются порознь, качает её Blender.
        extra={
            "body_lunge": "Edit the attached picture: the same knight, but his sword arm (the arm on the LEFT side of the picture) and the sword are completely REMOVED: only the big silver and gold shoulder pauldron stays and closes the shoulder, under it there is clean chest armor and coat, nothing else is missing. New pose: a powerful lunge to the RIGHT, the front knee deeply bent, the rear leg stretched back, the torso leans forward, the shield on the other arm is pulled back low beside the hip on the right side behind the body, the coat tails fly back, he shouts. NO sword and NO right arm anywhere. One character, full body, wide margins, clean anime line art, soft cel shading. Plain flat solid magenta background (#FF00FF). No text.",
            "body_shield": "Edit the attached picture: the same knight, but his sword arm (the arm on the LEFT side of the picture) and the sword are completely REMOVED: only the big silver and gold shoulder pauldron stays and closes the shoulder, under it there is clean chest armor and coat, nothing else is missing. New pose: feet wide apart, the shield is held up in front of the chest on the right side, its top rim at chin height, a daring wide grin, looking to the RIGHT. NO sword and NO right arm anywhere. One character, full body, wide margins, clean anime line art, soft cel shading. Plain flat solid magenta background (#FF00FF). No text.",
            "arm_sword": "ONE separate body part for a cut-out puppet: only the right arm of the knight from the attached picture holding his longsword, no body, no head. The arm is seen from the side, completely straight and horizontal: on the far LEFT the rounded top of the shoulder in navy cloth, then the upper arm with silver plates and gold trim, the winged gold elbow ornament in the middle, the silver forearm bracer, the gauntlet fist, and the sword continues the arm to the RIGHT in one straight line: gold pommel behind the fist, gold crossguard, the long straight steel blade pointing to the right. Everything inside the frame with margins, clean anime line art, rich colors, soft cel shading. Plain flat solid magenta background (#FF00FF). No text, no shadow."},
        poses={
            "stand": "A calm stance.",
            "ready": "A classic knight's low guard: feet wide apart, knees bent, the shield raised in front covering the chest and the belly, the sword arm relaxed and slightly bent with the fist beside the hip, the WRIST IS STRAIGHT in line with the forearm, the fingers wrap naturally around the grip, the blade continues the line of the forearm and points diagonally DOWN AND BACK to the left, its tip low behind him, far from the legs, a confident half-smile.",
            "run2": "The second step of a heavy charge behind the shield: the OTHER leg is in front now, the rear leg pushes off the ground, the shield thrust forward at chest height, the sword held low behind him with a straight wrist, the blade points back to the left, the coat tails fly back, a battle cry.",
            "bash": "A shield bash: a deep lunge, the whole body weight behind the shield, the shield arm punched fully forward to the right, the sword drawn back behind the shoulder on the left with the blade pointing up and back, teeth clenched, the coat flies back.",
            "mid": "The middle of a mighty diagonal sword cut: the body twists to the right, the sword arm is stretched forward at shoulder height across the front of the body, the blade points straight to the RIGHT at the enemy's head height, clearly in front of everything, the shield is pulled back to the hip, a shout.",
            "low": "The end of a mighty diagonal sword cut: a very deep lunge onto the front leg, the body bent forward over the front knee, the sword arm fully stretched down and forward to the right, the blade points down to the right with its tip near the ground far in front of him, the shield swung behind his back on the left, the coat tails fly up.",
            "recover": "Recovering after the strike: he rises from the lunge and closes up behind the raised shield, the sword is pulled back beside the hip on the left with a straight wrist, the blade points forward and up to the right over the rim of the shield, alert eyes above the shield.",
            "raise": "About to strike his own shield: he stands tall, the sword arm raised high above the head on the left side with the blade pointing up and to the left, the shield held upright in front of him at chest height on the right, a daring wide grin.",
            "clang": "He slams the flat of the sword down on the top rim of his own shield: the shield is held up in front of him, the blade lies across the top edge of the shield pointing to the right and slightly up, the body jolts, the eyes narrowed, the teeth bared in a fierce grin.",
            "point": "He challenges the enemy: a bold step forward, the sword arm fully stretched forward to the right at shoulder height, the blade points straight at the enemy to the right, the shield held low at his side behind on the left, he shouts with a wide open mouth.",
            "wide": "Come and get me: he stands with the feet wide apart, the chest thrust out, both arms spread wide open to the sides, the sword in the hand on the left side with a straight wrist and the blade pointing up and outward to the left, the shield on the arm on the right side turned outward, the head thrown back in a mighty roar, the coat flares."}),
    "tess": dict(art="shade", ref="art/2d/tess/design.png",
        who="adult slim rogue woman, short messy dark purple hair with one white streak, purple eyes, a deep plum hooded cape with a scarf, a black leather corset vest with buckles, dark grey trousers, laced leather boots, fingerless gloves, a coil of rope with a small hook on the belt, and one curved dagger in EACH hand held in a reverse grip (blades point down from the fists)",
        poses={
            "stand": "A low ready stance: knees bent, the weight on the back leg, both daggers held low and apart from the body, the blades clearly visible against the background, a cold sly look.",
            "run": "A very low fast sprint: the body leans far forward, long stretched stride, both arms swept back behind her with the daggers trailing, the cape streams back.",
            "cut1": "The first slash: a deep lunge onto the front leg, the front arm has cut across from left to right and is fully stretched forward to the right with the dagger, the other arm is pulled back, the cape swings.",
            "cut2": "The second backhand slash: the body twisted, the other arm has cut upward and is stretched forward and up to the right with the dagger, the first arm is folded in front of the chest.",
            "cast": "She calls the shadows: a low crouch, both daggers crossed in front of her face, the eyes gleam over the blades, the cape wraps around her.",
            "drop": "She falls on the enemy from above: in the air, both knees drawn up, both daggers raised high above her head with the blades pointing down to the right, the cape spreads upward behind her like wings.",
            "stab": "The end of a stab from above: landed in a deep crouch leaning to the right, both daggers driven down and forward to the right in front of her, the cape still falls behind.",
            "spin": "A whirling slash: seen in the middle of a spin on one leg, both arms stretched wide to both sides with the daggers, the cape spreads around her in a circle.",
            "back": "A light hop backward away from the enemy, still facing right: both feet just off the ground, the body leans back, one dagger in front of her, the other arm behind for balance.",
            "guard": "A defence: she leans back and catches a blow on both crossed daggers in front of her chest, the teeth clenched, the cape thrown back.",
            "kneel": "Badly wounded: down on one knee, one hand on the ground still holding the dagger, the other hand pressed to her side, the head hangs, breathing hard.",
            "win": "Victory: she stands relaxed with her weight on one hip, one dagger spinning on her finger at shoulder height, the other hand on her hip, a sly half-smile."}),
    "iva": dict(art="lantern", ref="art/2d/iva/design.png",
        who="adult young woman healer, long silver hair in a braid with a glowing blue hairpin, violet eyes, a teal hooded capelet over a teal coat with a white blouse, a long teal and violet pleated skirt that reaches below the knees, plain opaque dark leggings with NO bare skin on the legs, dark teal ankle boots, a belt with small glowing blue vials. There is NO jellyfish in this picture",
        poses={
            "stand": "A gentle calm stance: feet together, one hand raised open at shoulder height on the right side as if something floats above it, the other hand relaxed at her side, a kind smile.",
            "send": "She sends a spark forward: a step to the right, one arm fully stretched forward to the right with an open palm, the other arm back, the capelet and the braid swing, a focused look.",
            "wind": "The moment before: she leans back to the left, both hands together near her left shoulder as if holding a ball of light, looking right.",
            "raise": "She raises a protective charm: both arms lifted up in front of her with open palms to the sky, the chin up, standing on her toes, the braid and the coat float up.",
            "pray": "Gathering strength: eyes closed, both hands clasped at the chest, the head bowed, the hair floats softly.",
            "call": "She calls a fallen friend back to life: arms spread wide open, the head thrown back, eyes shining, the hair, the capelet and the coat fly up around her.",
            "guard": "She shields herself: leaning back, both forearms raised crossed in front of the face, one eye closed.",
            "kneel": "Exhausted: sitting down on her knees, one hand on the ground, the other hand at the chest, the head lowered, a tired pained look.",
            "win": "Victory: she laughs happily, both hands together at the cheek, one foot kicked up behind, the braid swings."},
        extra={"jelly": "ONE cute small jellyfish creature, translucent pale blue and violet glowing dome with a smiling face with two black eyes, seven short curly tentacles hanging down, seen from the front, clean anime line art, soft cel shading, big in the frame, centered. Plain flat solid magenta background (#FF00FF), also between the tentacles. No text, no shadow, no lightning, no other objects."}),
    "yuna": dict(art="bard", ref="art/2d/yuna/design.png",
        who="adult cheerful pirate bard woman, wavy orange hair with a red headband with a bow, golden eyes, a red captain coat with gold epaulettes, a white blouse closed to the neck, an orange sash, loose dark brown trousers tucked into long brown boots with buckles, NO bare skin on the legs, a small wooden guitar on a strap",
        poses={
            "stand": "She plays while standing: the guitar held in front of the hips, the neck of the guitar points up to the right, one hand on the strings, the other on the frets, one foot taps, a merry smile, looking right.",
            "wind": "The wind-up for a mighty chord: the strumming arm swung high up above the head, the guitar neck points forward to the right, the body leans back, an excited open smile.",
            "strum": "The mighty chord: a wide stance leaning forward, the strumming arm has swept down past the strings, the guitar neck thrust forward to the right, the hair and the coat fly back, she shouts happily.",
            "sing": "She sings a sea shanty to the whole crew: the head up, the mouth open, one arm raised high with a fist, the other hand holds the guitar by the neck at her side, one foot stepping up.",
            "jump": "A joyful high jump with the guitar: both feet off the ground, one knee bent, the guitar raised, the hair and the coat fly up.",
            "solo": "A wild solo: she slides on both knees, the back arched, the guitar neck points steeply up to the right, both hands on the guitar, eyes closed, the hair flies.",
            "guard": "She shields herself with the back of the guitar held in front of the chest and the face with both hands, leaning back, one eye closed.",
            "kneel": "Exhausted: down on one knee, leaning on the guitar that stands upright on the ground, the head lowered, breathing hard.",
            "win": "Victory: a playful bow with one leg crossed behind, one arm spread wide to the side, the guitar on the back with its neck visible over the shoulder, a wink."}),
    "lira": dict(art="navigator", ref="art/2d/ui_battle/portraits/ref_lira.png",
        who="adult elegant ship navigator woman, long lavender hair in one thick braid over the shoulder, violet eyes, a dark navy tricorn hat with a white feather and a gold badge, a navy double-breasted coat closed to the neck with a white cravat, a long grey cape, a crimson sash with a leather belt, dark navy trousers, tall brown boots",
        poses={
            "stand": "A composed stance: one hand holds a golden astrolabe at shoulder height on the right side, the other hand on the hip, a clever calm look to the right, the cape hangs to the left.",
            "aim": "She aims a brass flare pistol: the arm with the pistol fully stretched forward to the right at shoulder height, the other hand behind the back, one eye narrowed, an upright duelist pose. NO astrolabe in this picture.",
            "recoil": "The pistol has just fired: the arm with the brass flare pistol is thrown up by the recoil, the body leans back, the cape swings. NO astrolabe in this picture.",
            "sweep": "She sweeps a veil of fog over the enemies: a wide turn of the whole body, one arm swings the edge of the long grey cape in a big arc forward to the right, the other arm back, the braid flies. NO astrolabe and NO pistol.",
            "read": "She reads the winds: the golden astrolabe held high above the head in one hand, looking up at it, the other hand spread to the side, the cape lifts.",
            "order": "The command to attack: a bold step onto the front foot, one arm points sharply forward to the right with a stretched finger, the other hand holds the astrolabe at the chest, she shouts an order, the cape flies back.",
            "guard": "She shields herself: turned sideways, the edge of the long cape pulled up in front of her face and chest with one arm, a wary look over it.",
            "kneel": "Wounded: down on one knee, one hand on the ground, the other hand holds the hat, the head lowered.",
            "win": "Victory: she tips the tricorn hat with two fingers with a refined smile, the other hand on the hip, the cape swings gently."}),
    "sora": dict(art="shaman", ref="art/2d/ui_battle/portraits/ref_sora.png",
        who="adult serene wind shaman woman, very long flowing mint green hair with small white feathers near the ears, green eyes, a layered white and jade ceremonial robe closed at the neck with long wide sleeves, a long jade skirt down to the ankles with gold trim, floating pale ribbons, sandals, a tall wooden staff with a round golden ring top with feathers",
        poses={
            "stand": "A serene stance: the tall staff held upright in the hand on the left side, the other hand raised open at chest height to the right, a soft calm look, the hair and ribbons drift to the left.",
            "wind": "The wind-up: the staff swung back behind her to the left with both hands, the body turned, the long sleeves and the hair sweep back, looking right.",
            "gust": "She throws a gust of wind: a step to the right, the staff thrust forward to the right with one arm fully stretched, the ring top points at the enemy, the sleeves and the hair stream forward.",
            "wall": "She raises a wall of wind: the staff held horizontally high above the head with both hands, the chin up, the sleeves slide down, the hair and the ribbons rise.",
            "storm": "She calls the storm: floating a little above the ground, toes pointing down, the staff raised to the sky in one hand, the other arm spread wide, the head thrown back, the hair, ribbons and robe swirl upward around her.",
            "guard": "She shields herself: the staff held upright in front of her with both hands, leaning back, the eyes half closed, the hair blown back.",
            "kneel": "Exhausted: down on one knee, holding on to the upright staff with both hands, the head lowered, the hair falls over the shoulders.",
            "win": "Victory: a graceful half turn, the staff resting on the shoulder, the other hand at the chest, eyes closed, a gentle smile, the ribbons float."}),
    "yarosh": dict(art="blademaster", ref="art/2d/yarosh/design.png",
        who="adult tall muscular man, short spiky ginger hair, a wild battle grin, a red quilted sleeveless vest closed over a dark shirt, one big steel pauldron on the shoulder on the LEFT side of the picture, white bandages on the forearms, a brown belt with a big brass gear buckle, a torn red sash, loose brown trousers, heavy boots with steel toes, and ONE huge two-handed sword made of an airship propeller blade: long wide grey steel with orange stripes near the tip, a brass guard and a wrapped grip. Exactly one sword, whole and fully inside the picture",
        poses={
            "stand": "A mighty relaxed stance: feet wide apart, the huge blade rests on the shoulder on the left side of the picture with its tip up and back to the left, held by one hand on the grip, the other hand on the belt, a daring grin.",
            "run": "A heavy charge: the body leans forward, a long stride, both hands on the grip, the huge blade dragged low behind him with the tip back to the left.",
            "wind": "The wind-up of a crushing chop: both hands on the grip raised above the head, the huge blade points up and back to the left, the chest open, a roar.",
            "chop": "The end of the crushing chop: a deep lunge to the right, both arms stretched down and forward, the huge blade has struck the ground in front of him, its tip low to the right, the sash flies up.",
            "leap": "A high leap: both feet off the ground, the knees drawn up, both hands hold the huge blade high above the head pointing up and back, a savage yell.",
            "spin": "A whirling slash seen from the front in the middle of the spin: both arms stretched to the right, the huge blade held horizontally at waist height pointing to the right, one foot off the ground, the sash circles around him.",
            "back": "He steps backward facing the enemy, both hands on the grip, the huge blade held diagonally in front of him with the tip up to the right.",
            "guard": "A block: he stands behind the wide flat of the huge blade held upright in front of him with both hands, leaning into it, teeth clenched.",
            "kneel": "Badly wounded: down on one knee, both hands on the grip, leaning on the huge blade stuck in the ground tip down, the head hangs.",
            "win": "Victory: he laughs out loud with the head thrown back, one fist raised high, the other hand rests on the grip of the huge blade standing on its tip beside him."}),
    "zara": dict(art="harpooner", ref="art/2d/zara/puppet_src/final.png",
        who="adult athletic huntress woman with tanned skin, long teal hair in a high ponytail with thin braids and a feather, brass goggles on the forehead, amber eyes, a long sleeveless teal coat over a cream linen shirt that is tucked into the belt and fully covers the chest and the belly, grey trousers, tall brown boots, brown gloves, a coil of rope on the belt, and one long brass and wood harpoon gun with a big steel harpoon head at the muzzle. Exactly one harpoon gun",
        poses={
            "stand": "A hunter's stance: feet apart, the harpoon gun held in both hands across the body, the muzzle points down and to the right, a bold half-smile.",
            "aim": "She aims: the stock at the shoulder, both hands on the harpoon gun, the muzzle points straight to the right, one eye closed, the front knee bent.",
            "recoil": "The harpoon gun has just fired: the muzzle is thrown up to the right, the body is pushed back, the ponytail and the coat fly forward. The harpoon head is gone from the muzzle.",
            "pull": "She pulls a rope that goes to the right: leaning far back to the left, both hands haul the taut rope at chest height, the harpoon gun hangs on her back, teeth clenched. The rope ends at her hands.",
            "low": "A powerful low shot: down on one knee, the harpoon gun braced against the hip with both hands, the muzzle points to the right and slightly up, a fierce look.",
            "load": "She loads a big harpoon into the muzzle: the harpoon gun stands upright beside her, both hands push the harpoon in from above, looking at the enemy to the right.",
            "guard": "A block: the harpoon gun held crosswise in front of her chest with both hands, leaning back, teeth clenched.",
            "kneel": "Wounded: down on one knee, leaning on the upright harpoon gun with both hands, the head lowered.",
            "win": "Victory: the harpoon gun rests on her shoulder, the other hand pushes the goggles up, a wide proud grin, the ponytail swings."}),
    "borg": dict(art="boatswain", ref="art/2d/borg/redesign/final.png",
        who="adult huge burly man with a big belly, bald head with an X scar, a short red beard, a jolly wide face, a torn sleeveless striped navy and white shirt that covers the whole belly, an orange scarf, one big steel pauldron with a blue crystal on the shoulder on the LEFT side of the picture, leather belts with pouches, an anchor tattoo, steel bracers, worn brown trousers, armored boots, and one big steel boarding hook with a short brass handle. NO chain in this picture",
        poses={
            "stand": "A solid wide stance: knees slightly bent, the big hook held low in the hand on the left side, the other fist at the belt, a jolly grin.",
            "wind": "The wind-up of a throw: the body twisted back to the left, the arm with the big hook swung far behind and up on the left side, the other arm stretched forward to the right.",
            "throw": "The hook has just been thrown: a wide lunge, the throwing arm fully stretched forward to the right with an EMPTY open hand, there is NO hook in this picture, a loud shout.",
            "haul": "He hauls something heavy towards himself: leaning back to the left, both fists close together at the chest as if pulling a rope, NO hook and NO rope in this picture, teeth clenched.",
            "charge": "A battering charge: the head down, the steel pauldron forward, the body leans far to the right, a heavy running step, the hook held behind on the left.",
            "ram": "The moment of the ram: a deep lunge, the shoulder with the steel pauldron slams forward to the right, the arm bent in front of the body, a roar.",
            "stomp": "A mighty stomp: one knee raised high, both fists clenched at the sides, the chest out, a proud roar, the hook hangs on the belt.",
            "wall": "An iron will: standing like a rock with the feet wide apart, both forearms with steel bracers crossed in front of the chest, a stubborn grin, the hook hangs on the belt.",
            "guard": "A block: the pauldron and the bracer raised in front of the face, leaning into the blow, one eye closed.",
            "kneel": "Wounded: down on one knee, one fist on the ground, the other hand holds the side of the belly, breathing hard.",
            "win": "Victory: a hearty belly laugh, one hand on the belly, the other arm raises the big hook high above the head."}),
    "marine": dict(art="marine", ref="art/2d/imperial_marine/idle.png", side="left",
        who="adult imperial marine soldier, a tall black shako hat with a blue plume and a gold plate, a blue uniform with gold epaulettes, a steel breastplate, a red sash, white trousers, black boots, a backpack roll, a long musket with a fixed bayonet. Exactly one musket",
        poses={
            "stand": "A soldier's ready stance: the musket held diagonally in both hands, a stern look.",
            "run": "A bayonet charge: running, the musket held at the hip with both hands, the bayonet points at the enemy.",
            "thrust": "The end of a bayonet thrust: a deep lunge, both arms push the musket fully forward, the bayonet points at the enemy.",
            "guard": "A block: the musket held crosswise in front of the chest with both hands, leaning back.",
            "kneel": "Falling: down on one knee, leaning on the musket, the hat tilted, the head lowered.",
            "win": "Victory: standing at attention, the musket on the shoulder, saluting."}),
    "gunner": dict(art="gunner", ref="art/2d/imperial_gunner/idle.png", side="left",
        who="adult imperial rifleman officer, a white peaked cap with a gold eagle, a white uniform with blue collar and gold buttons, a red sash, white trousers, black boots, a long scoped rifle. Exactly one rifle",
        poses={
            "stand": "A ready stance: the rifle held low in both hands, a cold look.",
            "aim": "He aims standing: the stock at the shoulder, one eye at the scope, the muzzle points straight at the enemy.",
            "recoil": "The rifle has just fired: the muzzle thrown up, the shoulder pushed back.",
            "reload": "He works the bolt of the rifle: the rifle held at the hip, one hand on the bolt, the eyes on the enemy.",
            "guard": "He shields himself: the rifle raised crosswise in front of the face, leaning back.",
            "kneel": "Falling: down on one knee, one hand on the ground, the rifle slips from the other hand, the cap tilted.",
            "win": "Victory: the rifle on the shoulder, he straightens the cap with two fingers, a thin smile."}),
}


def main(names):
    lines = []
    for name in names:
        h = HEROES[name]
        src = f"art/2d/{h['art']}/puppet_src"
        folder = ROOT / src
        folder.mkdir(parents=True, exist_ok=True)
        side = SIDE.replace("RIGHT", "LEFT") if h.get("side") == "left" else SIDE
        man = f"The same person and design: {h['who']}; " + STYLE
        stand = h["poses"]["stand"]
        texts = {"final": ("Redraw the character from the attached picture as a clean cut-out sprite. " + man + side + stand + END, h["ref"])}
        for pose, what in h["poses"].items():
            ref = f"{src}/{pose[:-1]}.png" if pose.endswith("2") and pose[:-1] in h["poses"] and what.startswith("Change") else f"{src}/final.png"
            start = "Edit the attached picture. " if what.startswith("Change") else "Draw one frame of a hand-drawn animation: the character from the attached picture in a completely NEW pose, different from the attached picture. "
            texts[pose] = (start + man + side + "An expressive pose with a clear silhouette. " + what + END, ref)
        for pose, what in h.get("extra", {}).items():
            texts[pose] = (what, f"{src}/ready.png" if name == "drake" else h["ref"])
        for pose, (text, ref) in texts.items():
            if pose == "stand":
                continue  # стойка — сам final
            (folder / f"prompt_{pose}.txt").write_text(text)
            lines.append(f"{src}/{pose}.png\t{src}/prompt_{pose}.txt\t9:16\t{ref}")
    (ROOT / "art/2d/poses.tsv").write_text("\n".join(lines) + "\n")
    print(len(lines), "рисунков в очереди")


main(sys.argv[1:] or list(HEROES))
