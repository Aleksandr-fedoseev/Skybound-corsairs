"""Где голова на рисунке героя и как вырезать его с белого фона.

Место головы нужно тем, у кого рядом с головой оружие: портрет по середине верхней части уехал бы к нему.
Нет в списке — голова ищется сама (pack_sheets.py, make_ui.py, battle_ui.py).
"""
import numpy as np

# Доля ширины парадного образа (art/2d/<герой>/design.png): из него портрет, карточка и фигура.
HEAD_X = {"yarosh": .41, "drake": .538, "iva": .45, "vik": .489, "yuna": .44, "zara": .547, "taras": .547,
          "severin": .49, "vale": .5}
# Доля ширины кадра боевой стойки (pack_sheets.py --center): портрет там, где образа под рукой нет.
STANCE_X = {"drake": .504, "iva": .53, "vik": .6, "yuna": .54, "zara": .543, "taras": .533,
            "severin": .49, "vale": .542, "heart_guardian": .524,
            "hydra_head": .615, "thunder_eel": .87, "imperial_duelist": .485,
            "heart_spark": .79, "storm_hound": .745}
# Сторона портрета в долях роста, если голова крупная для него (зверь на четырёх лапах, шар). Обычно .36.
FACE = {"heart_spark": 1.05, "storm_hound": .62}

# У кого вырезать и мелкие белые просветы внутри фигуры (между рукой и телом, в петлях верёвки,
# между молниями). Не для одетых в белое: Северина, Мэй.
GAPS = {"iva", "vik", "yuna", "zara", "taras", "vale", "storm_hydra", "hydra_head",
        "storm_hound", "cloud_wraith", "silver_guard", "war_automaton", "clan_raider",
        "clan_gunner", "imperial_duelist", "vale_marine", "flagship_gunner", "imperial_alchemist", "heart_spark",
        "thunder_eel"}

# Белое внутри — стекло фонаря или горящая полоса, а не просвет, если рядом цветной свет.
GLASS = {"iva", "thunder_eel"}
# Одет в белое: серый дым от одежды не отличить, прозрачным делаем только цветной свет.
WHITE = {"severin"}
# Звенья цепи: просветы мельче обычного.
CHAIN = {"taras"}


def head_top(alpha, x):
    """Макушка: верхний непрозрачный ряд в узкой полосе вокруг головы."""
    w = alpha.shape[1]
    strip = alpha[:, max(0, round(x - w * .04)):round(x + w * .04)]
    return int(np.nonzero(strip.max(axis=1) > 40)[0].min())
