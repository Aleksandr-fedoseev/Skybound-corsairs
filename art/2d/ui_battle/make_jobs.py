"""Очередь рисунков интерфейса боя: python3 make_jobs.py → jobs.tsv (файл, подсказка, формат, образцы) для gem.sh."""
from pathlib import Path

here = Path(__file__).parent
SKY = {"wind": "a jade green windy sky with swirling clouds and flying leaves", "lightning": "a deep violet thunderstorm with bright lightning", "powder": "a burning orange sunset with cannon smoke and embers",
       "steel": "a cold steel blue sky with silver light rays", "mist": "a moonlit pale blue sea of mist with glowing aether particles"}
HEROES = {  # образец, стихия, характер
    "drake": ("knight/puppet_src/final.png", "mist", "a confident smile, the crystal shield edge glows in the lower corner"),
    "taras": ("smith/puppet_src/final.png", "lightning", "a grim heavy stare, eyes glowing pale blue, lightning lines on the armor"),
    "ren": ("ren/puppet_src/final.png", "lightning", "a cold elegant look over the shoulder, one saber blade raised near the face"),
    "kaya": ("duelist/puppet_src/final.png", "powder", "a daring smirk, a smoking flintlock pistol raised near the face"),
    "mei": ("medic/puppet_src/final.png", "wind", "a gentle brave smile, a glowing green flask in the hand"),
    "borg": ("borg/redesign/final.png", "steel", "a wide jolly grin, the big hook in the foreground"),
    "lira": ("ui_battle/portraits/ref_lira.png", "mist", "a clever calm look, a spyglass in the hand"),
    "sora": ("ui_battle/portraits/ref_sora.png", "wind", "a serene look, wind lifts the long hair"),
    "tess": ("tess/design.png", "mist", "a sharp dangerous look out of the shadow, a dagger near the face"),
    "iva": ("iva/design.png", "lightning", "a kind dreamy look, a small glowing jellyfish beside the face"),
    "yuna": ("yuna/design.png", "powder", "a joyful laugh, the guitar neck in the lower corner"),
    "zara": ("zara/puppet_src/final.png", "wind", "a bold hunter grin, the harpoon over the shoulder"),
    "yarosh": ("yarosh/puppet_src/final.png", "steel", "a fierce battle grin, the huge propeller blade behind the shoulder"),
}
PAINT = "Premium mobile RPG key art, rich painterly anime illustration: volumetric light, strong colored rim light, deep contrast, detailed hair and materials, soft brushwork. Not flat, not low poly, not a simple cartoon. "
ICONS = {
    "drake": ["a shining knight longsword cutting downward with a bright pale blue arc", "a longsword striking a golden kite shield, ringing shock wave and sparks", "a tall wall of glowing pale blue hexagons rising from a golden shield"],
    "taras": ["a spiked iron ball on a chain with a glowing storm core, flying at the viewer", "a chain wrapped around a crimson glowing heart of energy, streams of red light", "heavy storm shackles and chains made of violet lightning"],
    "ren": ["a thin saber thrust with a violet lightning streak", "two sabers in a full circular slash, ring of steel light", "a silhouette of a swordsman dancing between lightning bolts"],
    "kaya": ["a flintlock pistol firing with a bright muzzle flash", "a fan of burning lead shots flying at the viewer", "a storm of glowing bullets raining on a ship deck"],
    "mei": ["a cracking glass flask with acid green liquid splashing", "a glowing healing bandage ribbon spiralling around a green light", "a green healing whirlwind with luminous leaves"],
    "borg": ["a massive boarding hook on a chain tearing forward with sparks", "a steel ship ram breaking through wooden planks", "a steel fist inside a shining iron dome"],
    "lira": ["a signal flare shot leaving a red trail in the fog", "a thick magical mist swallowing ship silhouettes", "a golden ship wheel with glowing compass star lines"],
    "sora": ["a sharp gust of jade wind blades", "a cylinder wall of spinning wind", "a giant tornado with lightning over the clouds"],
    "tess": ["a curved dagger with a dark violet gleam", "a dagger strike coming out of a shadow figure", "many shadow silhouettes with shining blades"],
    "iva": ["a small electric jellyfish throwing a violet spark", "a glowing protective bubble with lightning inside", "a golden violet lightning heart bringing a soul back to life"],
    "yuna": ["a guitar string striking orange sparks", "a guitar surrounded by golden musical waves", "a burning red battle flag with golden notes"],
    "zara": ["a harpoon flying with a green wind trail", "a harpoon shattering a glowing magic shield into pieces", "a harpoon piercing a ship hull, planks exploding"],
    "yarosh": ["a huge propeller blade chopping down with sparks", "a giant blade splitting the sky and the deck, shock wave", "a spinning windmill of steel blades, a circle of fire and light"],
}
jobs = []


def job(name, text, ratio, *refs):
    (here / f"{name}.txt").write_text(text)
    jobs.append("\t".join([f"{name}.png", f"{name}.txt", ratio, *refs]))


KIT = "Game user interface asset for a premium fantasy airship RPG: dark midnight-navy enamel, finely carved polished gold filigree, tiny glowing pale blue aether crystals, crisp edges, realistic metal shading, soft inner glow, elegant and luxurious. Not flat, not low poly, no wings. "
FLAT = " Front view, perfectly symmetrical, centered, plain flat solid magenta background (#FF00FF) outside{}. No text, no letters, no characters, no shadow on the background."
job("kit/card", KIT + "One empty tall portrait card frame, proportions 3 wide by 4 high, a slim gold border with small carved corner ornaments, a small round crystal socket at the top center, a slim horizontal empty glass tube for energy built into the bottom edge." + FLAT.format(" and inside the big empty window"), "3:4")
job("kit/plate", KIT + "One long horizontal title plate for an ability name, proportions 5 wide by 1 high: at the left end a big round empty gold socket for an icon, to the right a long dark navy enamel panel that narrows to a sharp gold point at the right end, thin gold filigree lines along the edges, empty in the middle." + FLAT.format(" and inside the round socket"), "16:9")
job("kit/parts", KIT + "A sheet of three separate empty elements in one column with wide gaps: 1) a long slim horizontal health bar frame with carved gold ends and an empty magenta window; 2) a longer ornate horizontal gauge frame with a blue crystal at each end and an empty magenta window; 3) a row of three equal round buttons with a gold rim and a dark navy glass center." + FLAT.format(" and inside the windows"), "1:1")
order = list(HEROES)
for i in range(0, len(order), 3):
    team = order[i:i + 3]
    cells = " ".join(f"Row {r + 1}: " + "; ".join(f"({c + 1}) {what}" for c, what in enumerate(ICONS[h])) + "." for r, h in enumerate(team))
    job(f"icons/{'_'.join(team)}", PAINT + f"A sheet of {len(team) * 3} square ability icons in an exact grid of 3 columns and {len(team)} rows, all cells equal, separated by thin straight black lines. Every icon is a full-bleed dramatic painting with one big clear readable subject, dark vignette corners, intense magical light. " + cells + " No frames, no borders, no text, no numbers, no people faces.", "1:1" if len(team) == 3 else "16:9")
STATUS = ["a burning flame", "a blindfolded eye in dark smoke", "a red hunter target mark", "dizzy spinning golden stars", "a green leaf heart with light", "an upward burning golden sword",
          "a solid golden shield", "a dripping green poison drop", "a cracked broken breastplate", "an angry red roaring lion head", "a pale blue hexagon crystal shield", "a dark tentacle gripping",
          "a golden winged hourglass rushing forward", "a chained cracked blue hourglass", "a grey sleeping broken clock", "broken chains flying apart in light"]
job("icons/status", PAINT + "A sheet of 16 small status effect icons in an exact grid of 4 columns and 4 rows, all cells equal, separated by thin straight black lines. Every icon is one big bold simple glowing emblem filling the cell on a very dark navy background, clearly readable when tiny. In reading order: " + "; ".join(f"({i + 1}) {w}" for i, w in enumerate(STATUS)) + ". No frames, no text, no numbers.", "1:1")
for h, (ref, element, mood) in HEROES.items():
    job(f"portraits/{h}", PAINT + "Portrait card of the character from the attached picture: exactly the same person, face, hair, clothes and colors, a dynamic bust from the chest up, the head in the upper middle, the face large and clearly lit, three-quarter view, " + mood + ". Background: " + SKY[element] + ", painted out of focus. Tasteful, fully clothed as in the picture. Full-bleed picture up to all edges, no frame, no border, no text.", "3:4", f"art/2d/{ref}")
# Враги: листы 3×3 по образцу-листу из нынешних рисунков (refs собирает этот же скрипт).
FOES = [["imperial_marine", "imperial_gunner", "aeromancer", "archive_guardian", "scavenger", "rust_automaton", "diver_marine", "mist_hound", "cloud_jelly"],
        ["storm_ray", "storm_leviathan", "deep_eel", "kraken_tentacle", "mother_of_depths", "clan_raider", "clan_gunner", "silver_guard", "imperial_duelist"],
        ["severin", "vale", "war_automaton", "vale_marine", "flagship_gunner", "imperial_alchemist", "heart_guardian", "heart_spark", "storm_wisp"],
        ["thunder_eel", "storm_hound", "cloud_wraith", "hydra_head", "storm_hydra"]]


def foe_sheet(n, team):
    from PIL import Image
    root = here.parents[2]
    out = Image.new("RGB", (1200, 1200), (150, 156, 168))
    for i, name in enumerate(team):
        art = root / f"art/2d/{name}/idle.png"
        im = Image.open(art if art.exists() else root / f"crates/game/assets/ui/unit_{name}.png").convert("RGBA")
        im = im.crop(im.getbbox())
        im.thumbnail((380, 380), Image.Resampling.LANCZOS)
        out.paste(im, (i % 3 * 400 + (400 - im.width) // 2, i // 3 * 400 + (400 - im.height) // 2), im)
    out.save(here / f"enemies/ref_{n}.png")


job("kit/turns", KIT + "A sheet of separate empty elements with wide gaps between them. Top row: one very long slim horizontal rail, proportions 9 wide by 1 high, a dark navy enamel bar with thin carved gold edges, small gold scroll ornaments on both pointed ends, empty and plain in the middle. "
    "Middle row, three round empty portrait rings with an empty magenta hole: left - a big luxurious gold ring with four pale blue crystals and a small gold crown ornament on top; center - a smaller slim gold ring with a blue enamel band; right - a smaller slim dark iron ring with a glowing deep red enamel band and four tiny sharp spikes. "
    "Bottom row: one ornate gold filigree end cap shaped like a slanted arrow head with a pale blue crystal, pointing to the right." + FLAT.format(" and inside the ring holes"), "1:1")
for n, team in enumerate(FOES):
    foe_sheet(n, team)
    rows = "3 columns and 3 rows" if len(team) == 9 else "3 columns and 2 rows, the last cell of the second row is plain dark blue"
    job(f"enemies/{n}", PAINT + f"Redraw the {len(team)} characters and creatures from the attached sheet as villain portrait icons in an exact grid of {rows}, all cells equal squares, separated by thin straight black lines, in exactly the same order as in the attached sheet. "
        "Every portrait is a dramatic close-up of the head and shoulders (for creatures and machines - of the head or the most expressive part), the subject is big, fills the cell and is brightly lit against a dark moody background with a deep red rim light. Keep each design, colors and clothes recognizable. No frames, no text, no numbers.",
        "1:1" if len(team) == 9 else "3:2", f"art/2d/ui_battle/enemies/ref_{n}.png")
(here / "jobs.tsv").write_text("\n".join(jobs) + "\n")
print(len(jobs), "рисунков")
