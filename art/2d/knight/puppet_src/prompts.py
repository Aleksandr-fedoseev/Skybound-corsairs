"""Подсказки поз Дрейка: python3 prompts.py → prompt_<поза>.txt. Образец — final.png (для самой стойки — ../../drake/design.png)."""
from pathlib import Path

MAN = ("The same man and design: adult broad-shouldered knight, short swept brown hair, thin scar on the cheek, silver plate armor with gold trim, "
       "high navy collar with orange inside, winged gold ornaments on the pauldron and the elbow, brown leather belts with a pouch, "
       "long split navy coat with gold edging and orange lining, brown boots with steel greaves; a longsword with a gold crossguard in his right hand "
       "(the hand on the LEFT side of the picture) and a tall heavy kite shield with a gold frame and one big pale blue crystal on his left arm "
       "(on the RIGHT side of the picture); the same clean anime line art, rich colors, soft cel shading, the same body proportions and scale in the frame. ")
SIDE = "He faces and acts toward the RIGHT side of the picture, where the enemies are. "
END = (" Exactly one sword and one shield. The blade is straight, whole and fully visible. Two hands with five fingers each. A vertical cut-out sprite: one character only, "
       "full body, nothing cropped, the whole sword and shield inside the frame, wide margins, absolutely no scenery. Plain flat solid magenta background (#FF00FF) also visible in every gap. "
       "No floor, no shadow, no magic barrier, no sparks, no motion lines, no glow outside the outlines, no text.")
POSES = {
    "stand": "A new ready fighting stance, different from the attached picture: feet much wider apart, knees bent, the weight low, the shield is brought forward and held upright in front of him on the right side, the sword arm is bent and drawn back to the left, the sword is held level at hip height pointing AWAY from the enemies, back to the left: the whole blade lies to the left of his body against the plain background and does not cross the legs or the coat, a confident half-smile.",
    "run": "A heavy charge toward the enemy behind the shield: the body leans forward, the shield is thrust out in front of the chest, a long low running step, the front knee high, the rear leg pushing off, the sword arm is pulled far back behind him with the blade pointing back and down to the left, the coat tails fly back, teeth clenched.",
    "wind": "The wind-up of a mighty overhead sword cut: the sword arm is raised high above and behind the head, the blade points up and back to the left, clearly separated from the head, the chest is open, the shield arm is moved aside and low to the right, the weight is on the rear leg, a fierce look.",
    "cut": "The end of a mighty downward sword cut: a deep lunge onto the front leg, the body thrown forward, the sword arm fully extended forward to the right, the blade points forward and down to the right far in front of him, clearly against the background, the shield is pulled back beside his hip, the coat tails fly up behind him, he shouts.",
    "back": "A careful step backward away from the enemy, still facing right: the rear foot reaches back, the shield covers his chest and chin in front, the sword is held low behind him with the blade pointing back and down to the left, alert eyes above the shield rim.",
    "bang": "He beats his sword against his own shield to challenge the enemies: the shield stands upright in front of him, the sword arm crosses in front of his chest, the flat of the blade hits the shield face, the blade points up and to the right, feet planted wide, he shouts with a wide open mouth and a daring look.",
    "roar": "He dares all the enemies to attack him: the chest thrown out, the head up, shouting with a wide open mouth, the sword arm is spread wide to the left with the blade pointing up and to the left, the shield arm is spread wide to the right with the shield upright, feet planted wide, the coat flares.",
    "lift": "He is about to drive the shield into the ground: he raises the tall shield high above his head with both arms, the crystal side faces right, its pointed bottom end aims down, the sword is sheathed out of sight so there is NO sword in this picture, the back arched, standing on his toes, a shout.",
    "plant": "He has driven the tall shield into the ground in front of him: he is down on one knee behind it, the shield stands upright on its pointed bottom end at the right side, crystal side to the right, both hands press on its back, the head is up with a determined look over the rim, the coat spreads behind him to the left. There is NO sword in this picture.",
    "guard": "He blocks a heavy blow: crouched low behind the shield, the shield is raised in front of his face and chest and tilted, the shoulder pushes into it, only the eyes and hair are visible above the rim, the rear leg braced far back, the sword is held low behind him with the blade pointing back and down to the left.",
    "kneel": "Badly wounded: he is down on one knee, the head hangs low, eyes nearly closed, the teeth clenched, the sword is stuck point down in the ground on the left side and he leans on it with his right hand, the shield stands lowered beside his left knee on the right side, he still holds it by the strap.",
    "win": "Victory: he stands tall and relaxed with a broad proud grin, the sword rests on his right shoulder with the blade pointing up and back to the left, clearly separated from the head, the shield stands upright on the ground at his side on the right and his left hand rests on its top edge.",
}
STAND = ("Redraw the knight from the attached picture as a clean cut-out sprite in a new stance. " + MAN + SIDE +
         "A calm steady fighting stance: feet wide apart, knees slightly bent, the shield is held upright in front of him on the right side and covers half of the chest, "
         "the sword arm is lowered and a little away from the body on the left side, the blade points down and away to the left, it does not cross the legs or the coat, a confident half-smile. "
         "Remove the blue magic barrier completely." + END)
here = Path(__file__).parent
(here / "prompt_final.txt").write_text(STAND)
for name, what in POSES.items():
    (here / f"prompt_{name}.txt").write_text("Draw one frame of a hand-drawn animation: the character from the attached picture. " + MAN + SIDE + "A heavy powerful pose with a clear silhouette. " + what + END)

# Точечные правки: образец — рисунок без двойки на конце.
EDITS = {
    "cut2": "Change only the sword arm and the sword. New position: the sword has just cut down and forward at the enemy on the right: the right arm is stretched across the chest forward to the right, the gauntlet is in front of the belly near the shield, and the whole straight blade points to the RIGHT and slightly down, passing in front of the shield, its tip far to the right beyond the shield, close to the right edge of the picture. Nothing of the sword is left on the left side; draw the coat, belt and legs completely where the old blade was. Move the man a little to the left if the blade needs room.",
    "stand2": "Change only the sword arm and the sword on the left side of the picture. New position: the right arm is bent and drawn back, the gauntlet is beside his right hip at the far left, and the sword points to the LEFT and down, away from his body and away from the enemies: the gold pommel is near his hip, the gold crossguard is left of the fist, and the whole straight blade is to the left of his coat, over the plain magenta background only. The blade does not touch or cross the coat, the legs or the shield. Draw the coat and the legs completely where the old blade was.",
}
for name, what in EDITS.items():
    (here / f"prompt_{name}.txt").write_text("Edit the attached picture. " + what + " Everything else stays exactly the same: face, hair, armor, shield, coat, legs, position, size, line art, colors and shading. Exactly one sword. Plain flat solid magenta background (#FF00FF) everywhere else and in every gap. No text.")
