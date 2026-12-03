#!/usr/bin/env python3
"""Промпты листов поз врагов глав 4–6 → art/2d/<враг>/poses.txt (рисует webctl gemini-image, 16:9).

  python3 tools/sprites/enemy_sheets.py [враг…]

Позы — по атакам и умениям из data/enemies.json; все лицом вправо (врагов игра отражает сама).
Дальше: pose_sheet.py <враг> idle attack skill / hit death → keypose.py → pack_sheets.py --center.
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
COUNT = {4: ("four", "two drawings in the top row, two drawings in the bottom row"),
         5: ("five", "three drawings in the top row, two drawings in the bottom row")}
STYLE = (
    "Character pose sheet for a 2D mobile anime sky-pirate game. Art style: clean anime line art with a dark "
    "outline, soft cel shading with a painterly texture, rich detail. Plain pure white background, no floor, no "
    "shadows on the ground, no text, no labels, no frames, no grid lines. The sheet shows the SAME character {n} "
    "times, same size, same design and colours in every drawing, full body, in two rows: {rows}. Wide empty white "
    "gaps between the drawings, nothing overlaps, nothing is cropped by the edges. In EVERY drawing the character "
    "faces to the RIGHT. ")

# id: (внешность, [стойка, атака, умение (если есть), попадание, поражение])
ENEMIES = {
    "storm_hydra": (
        "a colossal storm hydra, one serpentine body with exactly THREE dragon heads on three long necks, dark violet "
        "scales with glowing electric-violet cracks, a crown of small lightning horns on each head, glowing yellow "
        "eyes, two small ragged wings of dark storm cloud on its back, a thick coiled tail it rests on",
        ["calm menacing stance, body coiled on its tail, three heads raised and looking right",
         "attack: the three heads lunge forward to the right, jaws wide open, biting",
         "special: body reared up, all three heads roaring, bright violet lightning gathering in the open jaws",
         "hit: recoiling backwards to the left, heads thrown back, eyes squeezed",
         "defeated: collapsed low, three heads lying limp, eyes closed, the glow in the cracks gone out"]),
    "heart_guardian": (
        "an ancient colossal guardian automaton of a lost world, heavy humanoid body of cracked white-grey stone plates "
        "joined with polished gold, glowing turquoise runes on the shoulders and forearms, a radiant golden heart-shaped "
        "crystal in the chest, a small stone helmet head with two glowing eyes, huge stone fists, short sturdy legs",
        ["calm heavy stance, fists lowered, looking right",
         "attack: a huge straight punch to the right with one stone fist, body leaning into it",
         "special: both forearms crossed in front of the chest, the heart crystal blazing, a curved shield of golden "
         "light in front of it on the right",
         "hit: staggering backwards to the left, one arm raised, small stone chips flying off",
         "defeated: fallen on its knees, head hanging, arms limp, the crystal and the runes dark"]),
    "clan_raider": (
        "a scruffy wiry sky-pirate raider, patched red bandana, gold earrings, stubble, mismatched brown leather armour, "
        "a boarding cutlass in the right hand, an iron grappling hook on a coiled rope at the belt, rust-red and brown palette",
        ["ready stance, cutlass lowered, wild grin",
         "attack: a wide cutlass slash to the right, stepping in",
         "special: throwing the grappling hook on its rope to the right, arm stretched out",
         "hit: knocked half a step back, wincing, free arm raised",
         "defeated: sitting on the floor, head hanging, cutlass dropped beside him"]),
    "clan_gunner": (
        "a stocky bearded sky-pirate gunner, brass goggles on the forehead, powder-stained leather apron over an amber "
        "shirt, a bandolier of powder charges, thick gloves, carrying a small short brass swivel cannon with both hands, "
        "orange-amber and brass palette",
        ["ready stance, the small cannon resting on his shoulder, grumpy look",
         "attack: firing the small cannon from the hip to the right, muzzle flash and a puff of smoke",
         "special: leaning back against the recoil, the cannon firing a big fiery burst of sparks to the right",
         "hit: rocking backwards, eyes squeezed shut, hugging the cannon",
         "defeated: sitting on the floor leaning on the cannon, head down, goggles askew"]),
    "silver_guard": (
        "an elite guardsman in polished silver plate armour with dark navy cloth and gold trim, spiked pauldrons, a "
        "closed tall helmet with a navy-blue plume, a heavy broadsword and a tall navy-blue tower shield with a silver eagle",
        ["guard stance, the shield in front, the broadsword lowered",
         "attack: a heavy overhead broadsword chop to the right",
         "special: planting the tower shield in front on the right and bracing behind it, the shield rim glowing pale blue",
         "hit: pushed backwards behind the shield, one knee bent",
         "defeated: down on both knees, leaning on the shield, helmet bowed, the sword dropped"]),
    "imperial_duelist": (
        "a slim young imperial fencer with short neat black hair, an arrogant smirk, a navy-blue fencing jacket with "
        "silver buttons and a short navy half cape with a crimson lining, pale grey trousers, high black boots, a thin rapier",
        ["en garde fencing stance, the rapier pointed to the right, the free hand raised behind",
         "attack: a long fencing lunge to the right, the arm fully stretched",
         "special: a low swift dash to the right with the rapier thrust forward, the cape streaming, thin silver speed lines behind",
         "hit: stumbling backwards, the smirk gone, the hand on the shoulder",
         "defeated: down on one knee, head bowed, the rapier dropped on the floor"]),
    "war_automaton": (
        "a hulking steam-powered boarding automaton, riveted dark-steel barrel body, a glowing blue boiler core behind a "
        "round grille in the chest, a small head with one blue lens, the left arm is a blunt battering ram, the right arm "
        "is a big pincer claw, two short exhaust pipes on the back, thick short legs, dark steel and brass palette",
        ["heavy idle stance, both arms lowered, a little steam from the pipes",
         "attack: snapping the big pincer claw forward to the right",
         "special: charging to the right, the battering-ram arm punched straight forward, the core blazing, steam jets behind",
         "hit: tilting backwards, sparks and loose rivets flying",
         "defeated: slumped down on its seat, head drooping, the core dark, a thin wisp of smoke"]),
    "storm_wisp": (
        "a small living ball lightning creature, a round dark storm-cloud body with a bright glowing yellow core, two "
        "bright eyes, four short crackling yellow lightning tendrils, floating, cute but dangerous",
        ["floating calmly, tendrils hanging",
         "attack: shooting one forked yellow lightning bolt from its tendrils to the right",
         "hit: squashed and pushed backwards, eyes squeezed, sparks scattering",
         "defeated: a small dim grey cloud puff sinking down, eyes closed, the core almost dark"]),
    "thunder_eel": (
        "a long flying eel, dark indigo smooth skin, glowing violet zigzag stripes along the body, a ragged cloud-like fin "
        "along the back, small yellow eyes, a toothy mouth, the body in an S-shaped curve",
        ["hovering in a relaxed S-shaped curve, head to the right",
         "attack: whipping its tail around to the right, body bent like a spring",
         "special: mouth wide open to the right, a bright violet lightning discharge around the head, stripes blazing",
         "hit: body jerked backwards into a tight curl, eyes squeezed",
         "defeated: lying limp and low in a loose curl, stripes dark, eyes closed"]),
    "storm_hound": (
        "a lean wolf-like beast with dark slate-grey fur that turns into storm cloud at the mane and the tail, violet "
        "lightning running down its spine, glowing yellow eyes, sharp fangs",
        ["standing on four paws, head low, growling, looking right",
         "attack: lunging forward to the right, jaws wide open",
         "special: a high leap to the right, the whole body wrapped in violet lightning, front paws stretched forward",
         "hit: thrown backwards on its hind legs, ears flat",
         "defeated: lying on its side on the floor, eyes closed, the lightning gone out"]),
    "cloud_wraith": (
        "a ghostly hooded figure woven from dark blue-grey mist, a deep hood with two pale cyan eyes inside, long trailing "
        "sleeves with thin clawed hands, the lower body is a tapering tail of mist instead of legs, an old tarnished silver "
        "clasp on the chest",
        ["floating calmly, sleeves hanging, looking right",
         "attack: reaching out to the right with one long clawed hand, icy cyan glow on the fingers",
         "special: both hands raised with a soft cyan ball of healing light between them, ribbons of mist around",
         "hit: bent backwards, the mist of the sleeves torn, eyes narrowed",
         "defeated: sunk low into a heap of empty cloak and fading mist, the eyes almost out"]),
    "hydra_head": (
        "one single serpent dragon head on one long thick neck, dark violet scales with glowing electric-violet cracks, a "
        "crown of small lightning horns, glowing yellow eyes, fangs dripping green poison, the base of the neck hidden in a "
        "small dark storm cloud",
        ["the neck in an S-shaped curve, the head raised, looking right",
         "attack: the head lunging to the right, jaws wide open, biting",
         "special: the head reared up and spitting a stream of green poison mixed with violet lightning to the right",
         "hit: the head thrown backwards to the left, eyes squeezed",
         "defeated: the neck collapsed, the head lying limp on the cloud, eyes closed, the glow gone out"]),
    "vale_marine": (
        "an elite flagship marine, a stern square-jawed man in dark navy plate armour with gold trim, a tall black helmet "
        "with a gold crest, a short black cape, a heavy boarding broadsword and a small round black shield with a gold star",
        ["guard stance, the shield forward, the broadsword at the shoulder",
         "attack: a strong diagonal broadsword slash to the right",
         "special: the shield raised high in front, shouting an order, a thin golden light shield around him",
         "hit: pushed backwards, the shield knocked aside, teeth clenched",
         "defeated: down on one knee, leaning on the broadsword, helmet bowed"]),
    "flagship_gunner": (
        "a tall lean flagship musketeer in a long dark navy coat with gold buttons and a black tricorn hat, a calm squint, "
        "a neat moustache, a long rifled musket with a brass spyglass sight, a black leather cartridge belt, black boots; the "
        "head is exactly the same size in all five drawings",
        ["standing upright, the musket held across the chest, looking right",
         "attack: standing on both legs, the whole body from hat to boots visible, firing the musket from the shoulder to the right, muzzle "
         "flash and a puff of smoke",
         "special: down on one knee, taking careful aim to the right through the spyglass, a thin red glint on the lens",
         "hit: staggering backwards, the hat slipping, one arm raised",
         "defeated: sitting on the floor, head down, the hat and the musket lying beside him"]),
    "imperial_alchemist": (
        "an imperial field alchemist, a slim figure in a long dark green leather coat with brass buckles, a brass-and-glass "
        "gas mask with round green lenses, a wide-brimmed hat, belts of glowing green vials, a glass tank of green liquid on the back",
        ["standing a little hunched, holding one glowing green flask, looking right",
         "attack: throwing a green flask to the right, the arm stretched out, the flask just leaving the hand",
         "special: raising a bright emerald elixir high overhead, soft green healing sparkles falling around",
         "hit: bent backwards, the hands over the mask, a vial falling off the belt",
         "defeated: sitting slumped on the floor, the hat fallen off, broken empty vials beside"]),
    "heart_spark": (
        "a small spark of storm energy shaped like a comet, a glowing golden round core with two calm eyes, an amber and "
        "teal swirling shell around it, three long teal wind ribbons trailing behind, floating",
        ["floating calmly, ribbons waving to the left",
         "attack: spinning fast, throwing a teal whirlwind crescent to the right",
         "hit: pushed backwards, the shell dented, eyes squeezed, golden sparks scattering",
         "defeated: a dim small amber core sinking down, eyes closed, ribbons limp"]),
}


def prompt(unit):
    who, poses = ENEMIES[unit]
    n, rows = COUNT[len(poses)]
    top = len(poses) - 2
    lines = [f"{i + 1}) {p}." for i, p in enumerate(poses)]
    return (STYLE.format(n=n, rows=rows) + f"The character: {who}. Top row, left to right: " + " ".join(lines[:top])
            + " Bottom row, left to right: " + " ".join(lines[top:]))


if __name__ == "__main__":
    for unit in sys.argv[1:] or ENEMIES:
        out = ROOT / "art/2d" / unit
        out.mkdir(parents=True, exist_ok=True)
        (out / "poses.txt").write_text(prompt(unit))
        print(unit, len(prompt(unit)))
