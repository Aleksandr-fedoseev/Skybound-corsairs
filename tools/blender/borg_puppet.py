"""Кукла Борга: части рисунка на гнущихся сетках, скелет, цепь по звеньям; движения — ключами.

  python3 tools/sprites/borg_parts.py                                   # части
  blender -b -P tools/blender/borg_puppet.py -- idle [--frame N]        # кадры в art/2d/borg/puppet/render/<клип>/
  blender -b -P tools/blender/borg_puppet.py -- idle --save             # сцена borg_<клип>.blend — открыть и посмотреть

Координаты — пиксели рамки рисунка 1512×2688 (y вниз); 1 единица Blender = 100 px.
"""
import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
PARTS = os.path.join(ROOT, "art/2d/borg/puppet")
W, H = 1512, 2688
FPS = 24
# Кадр шире рисунка: крюк и шарф не режутся краем.
VIEW = (-260, 260, 1900, 2420)  # x0, y0, x1, y1
# Для игры: крюк в полёте и купол рисует сам бой, падение компактнее.
GAME = "--game" in sys.argv
SCALE = float(os.environ.get("BORG_SCALE", 0.4))

# Кость: начало, конец, родитель.
BONES = {
    "root": ((780, 1520), (780, 1430), None),
    "spine": ((780, 1430), (780, 1130), "root"),
    "belly": ((800, 1330), (930, 1230), "spine"),
    "chest": ((780, 1130), (810, 800), "spine"),
    "head": ((815, 770), (825, 460), "chest"),
    "shoulder_r": ((420, 860), (345, 1130), "chest"),
    "fore_r": ((345, 1130), (330, 1440), "shoulder_r"),
    "hand_r": ((330, 1440), (340, 1620), "fore_r"),
    "hook": ((330, 1555), (530, 1633), None),
    "pauldron": ((560, 760), (330, 880), "chest"),
    "shoulder_l": ((1110, 880), (1120, 1190), "chest"),
    "fore_l": ((1120, 1190), (1215, 1175), "shoulder_l"),
    "hand_l": ((1215, 1175), (1330, 1130), "fore_l"),
    "thigh_r": ((600, 1500), (450, 1840), None),
    "shin_r": ((450, 1840), (340, 2130), None),
    "foot_r": ((340, 2130), (310, 2290), None),
    "thigh_l": ((980, 1500), (1170, 1770), None),
    "shin_l": ((1170, 1770), (1130, 2060), None),
    "foot_l": ((1130, 2060), (1290, 2170), None),
    "scarf1": ((640, 640), (540, 580), "chest"),
    "scarf2": ((540, 580), (430, 610), "scarf1"),
    "scarf3": ((430, 610), (320, 600), "scarf2"),
    "scarf4": ((320, 600), (150, 625), "scarf3"),
}
BODY = ["root", "spine", "belly", "chest", "head"]
# Часть: файл, глубина (больше — ближе), кости.
PIECES = [
    ("scarf", 0.0, ["scarf1", "scarf2", "scarf3", "scarf4"]),
    ("arm_l", 0.1, ["shoulder_l", "fore_l", "hand_l"]),
    ("leg_l", 0.12, ["thigh_l", "shin_l", "foot_l"]),
    ("leg_r", 0.13, ["thigh_r", "shin_r", "foot_r"]),
    ("armpit", 0.15, ["spine", "chest"]),
    ("torso", 0.2, BODY + ["shoulder_l"]),
    ("blink", 0.27, ["head"]),
    ("roar", 0.25, ["head"]),
    ("grit", 0.25, ["head"]),
    # цепь — 0.3…0.4
    ("fist_l", 0.5, ["fore_l", "hand_l"]),
    ("hook", 0.6, ["hook"]),
    ("arm_r", 0.7, ["shoulder_r", "fore_r", "hand_r"]),
    ("arm_r_open", 0.7, ["shoulder_r", "fore_r", "hand_r"]),
    ("sleeve_r", 0.8, ["shoulder_r"]),
    ("pauldron", 0.9, ["pauldron"]),
]
# Крюк нарисован отдельно стоймя: кольцо и муфта → их места у кулака.
HOOK_FROM = ((756, 2365), (756, 1376))
HOOK_TO = ((145, 1482), (529, 1633))
HOOK_GRIP = (330, 1555)
HEEL = (300, 2290)  # вокруг пятки Борг падает на спину
LINK = 56  # шаг звеньев, px
CELL = 26  # клетка сетки, px


def px(x, y):
    return Vector((x / 100.0, (H - y) / 100.0, 0.0))


def material(name, path):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(path)
    tex.extension = "CLIP"
    emit = nt.nodes.new("ShaderNodeEmission")
    clear = nt.nodes.new("ShaderNodeBsdfTransparent")
    mix = nt.nodes.new("ShaderNodeMixShader")
    nt.links.new(tex.outputs["Color"], emit.inputs["Color"])
    nt.links.new(tex.outputs["Alpha"], mix.inputs["Fac"])
    nt.links.new(clear.outputs[0], mix.inputs[1])
    nt.links.new(emit.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], out.inputs["Surface"])
    mat.surface_render_method = "BLENDED"
    return mat


def seg_dist(p, a, b):
    a, b = np.array(a, float), np.array(b, float)
    ab = b - a
    t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
    return np.linalg.norm(p - (a + t[:, None] * ab), axis=1)


def weights(pts, bones):
    """Вес точки падает с расстоянием до кости; у сустава — плавный переход."""
    d = np.stack([seg_dist(pts, *BONES[b][:2]) for b in bones], 1) + 12.0
    for i, b in enumerate(bones):
        if b == "belly":  # живот — мягкое пятно
            c = np.linalg.norm((pts - np.array([850, 1290])) / np.array([270, 190]), axis=1)
            d[:, i] = np.where(c < 1, 12 + 130 * c, 1e4)
        elif b in ("shoulder_r", "shoulder_l") and len(bones) > 3:  # рукав на туловище
            side = (560 - pts[:, 0]) if b == "shoulder_r" else (pts[:, 0] - 1040)
            d[:, i] = np.where((side > -60) & (pts[:, 1] < 1130), np.maximum(d[:, i], 1) + np.clip(60 - side, 0, 200), 1e4)
        elif b == "head":
            d[:, i] = np.where(pts[:, 1] > 860, 1e4, d[:, i])
    if "head" in bones and "spine" in bones:  # голова жёсткая: лицо не должно плыть
        hi = bones.index("head")
        face = np.clip((760 - pts[:, 1]) / 90, 0, 1) * (pts[:, 0] > 680) * (pts[:, 0] < 1000)
    w = d ** -5.0
    w /= w.sum(1, keepdims=True)
    if "head" in bones and "spine" in bones:
        w *= (1 - face)[:, None]
        w[:, hi] += face
    w[w < 0.01] = 0
    return w / w.sum(1, keepdims=True)


def piece(name, z, bones, rig):
    path = os.path.join(PARTS, name + ".png")
    if not os.path.exists(path):
        return None
    mat = material(name, path)
    img = next(n for n in mat.node_tree.nodes if n.type == "TEX_IMAGE").image
    alpha = np.array(img.pixels[:], np.float32).reshape(H, W, 4)[::-1, :, 3]
    ys, xs = np.nonzero(alpha > 0.02)
    x0, x1, y0, y1 = xs.min() - 2, xs.max() + 3, ys.min() - 2, ys.max() + 3
    nx, ny = max(2, (x1 - x0) // CELL), max(2, (y1 - y0) // CELL)
    gx, gy = np.linspace(x0, x1, nx + 1), np.linspace(y0, y1, ny + 1)
    src = np.array([(x, y) for y in gy for x in gx])
    faces = []
    for j in range(ny):
        for i in range(nx):
            box = alpha[max(0, int(gy[j]) - 1):int(gy[j + 1]) + 2, max(0, int(gx[i]) - 1):int(gx[i + 1]) + 2]
            if box.size and box.max() > 0.01:
                a = j * (nx + 1) + i
                faces.append((a + nx + 1, a + nx + 2, a + 1, a))
    pts = src
    if name == "hook":
        (a0, a1), (b0, b1) = np.array(HOOK_FROM, float), np.array(HOOK_TO, float)
        va, vb = complex(*(a1 - a0)), complex(*(b1 - b0))
        k = vb / va
        c = ((src[:, 0] - a0[0]) + 1j * (src[:, 1] - a0[1])) * k
        pts = np.stack([c.real + b0[0], c.imag + b0[1]], 1)
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(px(*p)) for p in pts], [], faces)
    uv = mesh.uv_layers.new()
    for loop in mesh.loops:
        x, y = src[loop.vertex_index]
        uv.data[loop.index].uv = (x / W, 1 - y / H)
    mesh.materials.append(mat)
    obj = bpy.data.objects.new(name, mesh)
    obj.parent = rig  # падает и поворачивается вместе со скелетом
    obj.location.z = z
    bpy.context.scene.collection.objects.link(obj)
    w = weights(pts, bones)
    for i, b in enumerate(bones):
        group = obj.vertex_groups.new(name=b)
        for v in np.nonzero(w[:, i])[0]:
            group.add([int(v)], float(w[v, i]), "REPLACE")
    mod = obj.modifiers.new("rig", "ARMATURE")
    mod.object = rig
    return obj


def skeleton():
    arm = bpy.data.armatures.new("borg")
    rig = bpy.data.objects.new("borg", arm)
    bpy.context.scene.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    for name, (a, b, parent) in BONES.items():
        e = arm.edit_bones.new(name)
        e.head, e.tail = px(*a), px(*b)
        e.align_roll(Vector((0, 0, 1)))  # поворот вокруг Z кости = поворот в плоскости рисунка
        e.inherit_scale = "NONE"
        if parent:
            e.parent = arm.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    for p in rig.pose.bones:
        p.rotation_mode = "XYZ"
    return rig


def links(n, size=1.0, kind="link"):
    """Звенья цепи: плашмя и ребром через одно."""
    out = []
    mats = [material("link_face", os.path.join(PARTS, kind + "_face.png")), material("link_edge", os.path.join(PARTS, kind + "_edge.png"))]
    for i in range(n):
        w, h = (np.array(((0.225, 0.385), (0.106, 0.385))[i % 2]) * size).tolist()
        mesh = bpy.data.meshes.new(f"link{i}")
        mesh.from_pydata([(-w, -h, 0), (w, -h, 0), (w, h, 0), (-w, h, 0)], [], [(0, 1, 2, 3)])
        uv = mesh.uv_layers.new()
        for k, c in enumerate([(0, 0), (1, 0), (1, 1), (0, 1)]):
            uv.data[k].uv = c
        mesh.materials.append(mats[i % 2])
        o = bpy.data.objects.new(f"link{i:02}", mesh)
        o.location.z = 0.3 + 0.001 * i + (0.05 if i % 2 else 0)
        bpy.context.scene.collection.objects.link(o)
        out.append(o)
    return out


# Витки брони: высота центра, полуширина, наклон (px рисунка, градусы), кость.
ARMOR = [(1400, 350, -7, "spine"), (1240, 372, 9, "spine"), (1080, 368, -13, "chest"), (930, 350, 15, "chest")]
ARMOR_LINK = 1.75


def quad(name, path, w, h):
    """Плоскость с картинкой; прозрачность — альфой цвета объекта (её можно анимировать)."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([(-w, -h, 0), (w, -h, 0), (w, h, 0), (-w, h, 0)], [], [(0, 1, 2, 3)])
    uv = mesh.uv_layers.new()
    for k, c in enumerate([(0, 0), (1, 0), (1, 1), (0, 1)]):
        uv.data[k].uv = c
    mat = material(name, path)
    nt = mat.node_tree
    tex = next(n for n in nt.nodes if n.type == "TEX_IMAGE")
    mix = next(n for n in nt.nodes if n.type == "MIX_SHADER")
    info, mul = nt.nodes.new("ShaderNodeObjectInfo"), nt.nodes.new("ShaderNodeMath")
    mul.operation = "MULTIPLY"
    nt.links.new(tex.outputs["Alpha"], mul.inputs[0])
    nt.links.new(info.outputs["Alpha"], mul.inputs[1])
    nt.links.new(mul.outputs[0], mix.inputs["Fac"])
    mesh.materials.append(mat)
    o = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(o)
    return o


def hang(a, b, length, sway=0.0, n=80, power=1.0):
    """Провисшая цепь между точками нужной длины; `sway` — снос середины вбок, `power` < 1 — круглая
    петля вместо острой."""
    a, b = np.array(a), np.array(b)
    t = np.linspace(0, 1, n)[:, None]
    if power < 1:  # гуще у концов: там петля почти отвесная
        t = 0.5 - 0.5 * np.cos(np.pi * t)
    lo, hi = 0.0, 20.0
    for _ in range(30):
        sag = (lo + hi) / 2
        p = a + (b - a) * t + np.array([sway, -sag]) * (4 * t * (1 - t)) ** power
        got = np.linalg.norm(np.diff(p, axis=0), axis=1).sum()
        lo, hi = (sag, hi) if got < length else (lo, sag)
    return p


def lay(chain, path, first=0):
    """Разложить звенья по кривой с ровным шагом; возвращает номер следующего звена."""
    path[:, 1] = np.maximum(path[:, 1], (H - 2285) / 100)  # цепь ложится на палубу
    d = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
    step = LINK / 100.0
    i = first
    for s in np.arange(step / 2, d[-1], step):
        if i >= len(chain):
            break
        x, y = (np.interp(s, d, path[:, k]) for k in (0, 1))
        dx, dy = (np.interp(s + 0.05, d, path[:, k]) - np.interp(s - 0.05, d, path[:, k]) for k in (0, 1))
        o = chain[i]
        o.location.x, o.location.y = x, y
        o.rotation_euler.z = math.atan2(dy, dx) - math.pi / 2
        i += 1
    return i


# --- Движения: функция кадра ставит кости. Углы в градусах, плюс — против часовой. ---

def sin(t, cycles=1, lag=0.0):
    return math.sin(2 * math.pi * (t * cycles - lag))


def idle(t, pose):
    """Стойка, 3 с по кругу: тяжёлое дыхание, живот отстаёт, плечи поднимаются, шарф вьётся."""
    t /= 3.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)       # 0 — выдох, 1 — вдох
    late = 0.5 - 0.5 * math.cos(2 * math.pi * (t - 0.09))
    pose("root", move=(5 * sin(t, 1, 0.2), -9 + 9 * breath))
    pose("spine", rot=0.7 * sin(t, 1, 0.15), scale=(1, 1 + 0.012 * breath))
    pose("chest", rot=-0.9 * sin(t, 1, 0.1), move=(0, 7 * breath), scale=(1 + 0.022 * breath, 1 + 0.012 * breath))
    pose("belly", move=(4 * late, 7 * late - 5), scale=(1 + 0.045 * late, 1 + 0.035 * late))
    pose("head", rot=1.8 * sin(t, 1, 0.3) + 0.6 * sin(t, 2, 0.1), move=(0, 3 * late))
    pose("pauldron", rot=-3.0 * late, move=(-2 * breath, 9 * late))
    pose("shoulder_r", rot=-2.6 * late, move=(0, 5 * breath))
    pose("fore_r", rot=2.0 * sin(t, 1, 0.35))
    pose("hand_r", rot=2.6 * sin(t, 1, 0.45))
    pose("shoulder_l", rot=2.4 * late, move=(0, 5 * breath))
    pose("fore_l", rot=3.0 * sin(t, 1, 0.3))
    pose("hand_l", rot=2.5 * sin(t, 1, 0.42))
    wave(t, pose)
    return {"face": "blink" if 0.60 < t < 0.655 else None, "hook_rot": 3.4 * sin(t, 1, 0.55),
            "sway": 0.10 * sin(t, 1, 0.4), "loop_sway": 0.12 * sin(t, 1, 0.55)}


def wave(t, pose, lift=0.0, power=1.0, cycles=2):
    """Шарф: волна бежит от шеи к концу; `lift` поднимает его встречным ветром."""
    for i in range(1, 5):
        pose(f"scarf{i}", rot=lift + power * ((4 + 3.5 * i) * sin(t, cycles, 0.17 * i) + 2.5 * sin(t, 1, 0.1 * i)))


def keys(t, *points):
    """Значение по ключам (время, значение[, ход]): "s" — плавно, "in" — разгон, "out" — торможение."""
    if t <= points[0][0]:
        return points[0][1]
    for p, q in zip(points, points[1:]):
        if t <= q[0]:
            k = (t - p[0]) / (q[0] - p[0])
            ease = q[2] if len(q) > 2 else "s"
            k = {"s": k * k * (3 - 2 * k), "in": k * k * k, "out": 1 - (1 - k) ** 3, "lin": k}[ease]
            return p[1] + (q[1] - p[1]) * k
    return points[-1][1]


TARGET = (2620, 1400)  # куда бьёт крюк в показе; в игре крюк летит отдельным рисунком


def attack(t, pose):
    """Абордажный крюк, 1.6 с: замах снизу назад, бросок из-под руки на 0.40, вонзается на 0.73,
    рывок цепи двумя руками, крюк возвращается в ладонь на 1.13. Рука не идёт выше плеча: она
    нарисована опущенной и в полном круге над головой выворачивается."""
    K = lambda *p: keys(t, *p)
    # Таз ведёт, грудь догоняет, рука — последней: бросок идёт от ног.
    pose("root", move=(K((0, 0), (0.22, -85, "out"), (0.39, 95, "in"), (0.52, 118, "out"), (0.76, 96), (0.90, -70, "out"), (1.10, -50), (1.20, -72, "out"), (1.55, 0)),
                       K((0, -4), (0.22, -62, "out"), (0.36, -52), (0.46, -18, "out"), (0.72, -34), (0.90, -74, "out"), (1.14, -40), (1.22, -56), (1.55, -4))))
    lean = K((0, 0), (0.23, 10, "out"), (0.40, -13, "in"), (0.52, -17, "out"), (0.76, -13), (0.91, 13, "out"), (1.12, 7), (1.21, 11, "out"), (1.55, 0))
    pose("spine", rot=lean * 0.5)
    pose("chest", rot=lean * 0.6, scale=(K((0, 1), (0.23, 1.035), (0.42, 0.985), (0.76, 1), (0.92, 1.035), (1.5, 1)), 1))
    pose("belly", move=(K((0, 0), (0.25, -14), (0.45, 26, "in"), (0.58, -6), (0.72, 4), (0.95, -22), (1.08, 10), (1.25, -5), (1.5, 0)),
                        K((0, 0), (0.45, 8), (0.58, -6), (0.95, 10), (1.15, -5), (1.5, 0))))
    pose("head", rot=-lean * 0.75, move=(K((0, 0), (0.23, -6), (0.45, 14), (0.92, -8), (1.5, 0)), 0))
    # Правая рука: назад вдоль бедра → вперёд до уровня груди → тянет цепь к себе → ловит → опускается.
    pose("shoulder_r", rot=K((0, 0), (0.23, -52, "out"), (0.29, -46), (0.41, 74, "in"), (0.52, 90, "out"), (0.75, 82), (0.91, 30, "out"), (1.11, 58), (1.21, 40, "out"), (1.55, 0)),
         move=(K((0, 0), (0.23, -22, "out"), (0.42, 62, "in"), (0.74, 58), (0.91, 4, "out"), (1.12, 26), (1.55, 0)),
               K((0, 0), (0.23, 10), (0.42, -34, "in"), (0.74, -32), (0.91, -10), (1.55, 0))), scale=(1, K((0, 1), (0.30, 1.04), (0.42, 1.17, "in"), (0.54, 1.2, "out"), (0.76, 1.14), (0.91, 1, "out"), (1.55, 1))))
    pose("fore_r", rot=K((0, 0), (0.23, -6), (0.33, -20), (0.42, 4, "in"), (0.52, 10, "out"), (0.75, 6), (0.91, 66, "out"), (1.11, 26), (1.21, 48, "out"), (1.55, 0)), scale=(1, K((0, 1), (0.30, 1.04), (0.42, 1.17, "in"), (0.54, 1.2, "out"), (0.76, 1.14), (0.91, 1, "out"), (1.55, 1))))
    pose("hand_r", rot=K((0, 0), (0.23, -14), (0.33, -26), (0.42, 14, "in"), (0.75, 0), (0.91, 8), (1.11, 0), (1.55, 0)))
    pose("pauldron", rot=K((0, 0), (0.23, -12, "out"), (0.42, 13, "in"), (0.74, 11), (0.91, -4, "out"), (1.12, 5), (1.55, 0)),
         move=(K((0, 0), (0.23, -16, "out"), (0.42, 58, "in"), (0.74, 54), (0.91, 0, "out"), (1.12, 20), (1.55, 0)), K((0, 0), (0.23, 12), (0.42, -14, "in"), (0.74, -14), (0.91, 4), (1.55, 0))))
    # Левая: целится вперёд, уступает место броску, потом тянет цепь к бедру.
    pose("shoulder_l", rot=K((0, 0), (0.23, 16, "out"), (0.42, -12, "in"), (0.74, 4), (0.91, -24, "out"), (1.12, -14), (1.55, 0)))
    pose("fore_l", rot=K((0, 0), (0.23, 10), (0.42, -18), (0.74, -10), (0.91, -38, "out"), (1.12, -22), (1.55, 0)))
    pose("hand_l", rot=K((0, 0), (0.42, -8), (0.91, 12), (1.55, 0)))
    wave(t, pose, K((0, 0), (0.23, -12), (0.45, 12), (0.76, 4), (0.95, -14), (1.5, 0)), K((0, 1), (0.4, 1.6), (1.0, 1.6), (1.6, 1)), 1.25)
    x = {"face": "grit" if 0.08 < t < 0.30 or 0.74 < t < 1.10 else "roar" if 0.30 <= t <= 0.74 else None,
         "foot_l": (K((0, 0), (0.20, 0), (0.38, 120, "in"), (1.05, 120), (1.4, 0)), K((0, 0), (0.18, 0), (0.29, 52), (0.38, 0, "in"), (1.12, 0), (1.26, 24), (1.4, 0)), 0),
         "foot_r": (0, 0, K((0, 0), (0.28, 0), (0.42, -14, "in"), (0.76, -12), (0.9, 0))),
         # Крюк отстаёт от руки и хлёстом выходит вперёд.
         "hook_rot": K((0, 0), (0.23, -62, "out"), (0.31, -74), (0.41, -52, "in"), (1.13, -30), (1.55, 0)),
         "loop": K((0, 6.6), (0.2, 6.0), (0.40, 0, "in"), (1.14, 0), (1.45, 6.6))}
    if 0.41 <= t < 1.13:
        x["fly"] = K((0.41, 0), (0.73, 1, "out"), (0.83, 1), (1.13, 0, "in"))
        x["arc"] = 110 if t < 0.73 else 30
        x["spin"] = K((0.41, 14), (0.60, 0))
        x["to"] = TARGET
        x["haul"] = True
        x["hand"] = "open" if t < 0.70 or t > 1.06 else None
    return x


def ram(t, pose):
    """Таран, 1.6 с: отвёл плечо и присел, побежал, на 0.72 врезался наплечником, замер на ударе,
    дожал врага вверх, отскочил. Перемещение к врагу — в игре, здесь бег на месте."""
    K = lambda *p: keys(t, *p)
    run = K((0.20, 0), (0.30, 1), (0.64, 1), (0.72, 0, "in"))
    step = 2 * math.pi * K((0.22, 0.30), (0.72, 2.05, "lin"))
    hit = K((0.62, 0), (0.72, 1, "in"), (0.84, 1), (1.0, 0.5), (1.3, 0))     # удар и давление
    rise = K((0.82, 0), (0.96, 1, "out"), (1.06, 1), (1.35, 0))              # дожал вверх
    lead = K((0, 0), (0.20, -0.18, "out"), (0.34, 0.85, "in"), (0.72, 1), (0.98, 0.9), (1.35, 0))
    lean = K((0, 0), (0.20, 16, "out"), (0.36, -24, "in"), (0.64, -28), (0.72, -37, "in"), (0.84, -35), (0.98, -10, "out"), (1.16, 9), (1.55, 0))
    pose("root", rot=K((0, 0), (0.36, -5), (0.8, -7), (1.1, 0)),
         move=(K((0, 0), (0.20, -130, "out"), (0.36, 60, "in"), (0.64, 90), (0.72, 235, "in"), (0.84, 225), (1.0, 170), (1.22, -70, "out"), (1.6, 0)),
               K((0, -4), (0.20, -130, "out"), (0.34, -40), (0.66, -50), (0.72, -105, "in"), (0.84, -100), (0.98, 6, "out"), (1.20, -62), (1.6, -4)) + 34 * run * abs(math.sin(step))))
    pose("spine", rot=lean * 0.45)
    pose("chest", rot=lean * 0.5, scale=(K((0, 1), (0.20, 1.04), (0.72, 0.97, "in"), (0.98, 1.04), (1.4, 1)), 1))
    pose("belly", move=(K((0, 0), (0.20, -24), (0.36, 6), (0.66, 0), (0.77, 52, "out"), (0.90, -18), (1.02, 16), (1.2, -6), (1.4, 0)),
                        K((0, 0), (0.68, 0), (0.77, 20), (0.90, -12), (1.05, 10), (1.25, 0)) + 14 * run * math.sin(2 * step - 0.8)))
    pose("head", rot=-lean * 0.45 - 6 * hit + 10 * rise, move=(90 * max(lead, 0), 34 * max(lead, 0)))
    # Правое плечо разворачивается вперёд: наплечник ведёт, предплечье прижато к груди.
    front = max(lead, 0)
    pose("shoulder_r", rot=K((0, 0), (0.20, -34, "out"), (0.36, 14, "in"), (0.72, 20), (0.98, 26), (1.4, 0)), move=(235 * lead, -70 * front + 60 * rise))
    pose("fore_r", rot=K((0, 0), (0.20, 24), (0.36, 84, "in"), (0.72, 92), (0.98, 84), (1.4, 0)))
    pose("hand_r", rot=12 * front)
    pose("pauldron", rot=-20 * front + 10 * hit + 14 * rise, move=(262 * lead + 30 * hit, -104 * front + 86 * rise), scale=(1 + 0.12 * front,) * 2)
    pose("shoulder_l", rot=K((0, 0), (0.20, 22, "out"), (0.36, -56, "in"), (0.72, -70), (0.98, -30, "out"), (1.5, 0)) + 16 * run * math.sin(step))
    pose("fore_l", rot=K((0, 0), (0.20, 12), (0.36, -30), (0.72, -36), (1.0, -10), (1.5, 0)))
    pose("hand_l")
    wave(t, pose, K((0, 0), (0.20, -14), (0.40, 4), (0.70, 6), (0.80, -26, "out"), (1.0, 12), (1.5, 0)), K((0, 1), (0.35, 1.7), (0.7, 1.7), (1.6, 1)), 1.875)

    def stride(phase, centre):  # опорная нога едет назад, маховая — вперёд с подъёмом
        up = max(0.0, -math.sin(phase))
        return centre + 340 * math.cos(phase), 190 * up, -34 * up

    legs = []
    for phase, centre, crouch, brace in ((step, 330, (-70, 0, 0), (-60, 0, -16)), (step + math.pi, -330, (0, 0, 0), (190, 0, 0))):
        s0 = K((0, 0), (0.20, 1, "out"), (0.30, 0))
        s1 = K((0.64, 0), (0.72, 1, "in"), (1.02, 1), (1.24, 0))
        hop = 60 * K((1.02, 0), (1.12, 1, "out"), (1.24, 0, "in"))
        r = stride(phase, centre)
        legs.append(tuple(run * r[i] + s0 * crouch[i] * (1 - run) + s1 * brace[i] * (1 - run) for i in range(3)))
        legs[-1] = (legs[-1][0], legs[-1][1] + hop, legs[-1][2])
    return {"face": "grit" if 0.05 < t < 0.30 else "roar" if 0.30 <= t < 1.12 else None, "foot_r": legs[0], "foot_l": legs[1], "bend": run,
            # Крюк закинут за спину, чтобы не закрывал лицо и удар.
            "hook_rot": K((0, 0), (0.20, -20), (0.36, 62, "in"), (1.0, 62), (1.45, 0)), "behind": 0.28 < t < 1.16,
            "slack": K((0, 12.1), (0.36, 6.0), (1.0, 6.0), (1.4, 12.1)), "loop": K((0, 6.6), (0.3, 4.5), (1.1, 4.5), (1.5, 6.6)),
            "loop_sway": K((0, 0), (0.25, 0.4), (0.5, -1.2), (0.70, -1.2), (0.82, 1.3), (1.0, -0.5), (1.3, 0))}


def hurt(t, pose):
    """Попадание, 1.0 с: корпус отбросило, голова и руки запаздывают, шаг назад, встряхнулся."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.20, 0.92), (0.40, 0.5), (0.80, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.30, -0.45), (0.46, 0.28), (0.62, -0.1), (0.8, 0))
    shake = K((0.46, 0), (0.52, 1), (0.72, 1), (0.82, 0)) * math.sin(2 * math.pi * 7 * t)
    pose("root", rot=5 * k, move=(K((0, 0), (0.08, -150, "out"), (0.26, -215, "out"), (0.44, -190), (0.86, 0)), K((0, -4), (0.07, 22, "out"), (0.24, -118, "in"), (0.42, -70), (0.86, -4))))
    pose("spine", rot=K((0, 0), (0.08, 11, "out"), (0.26, -5), (0.46, -8), (0.85, 0)))
    pose("chest", rot=K((0, 0), (0.09, 14, "out"), (0.28, -8), (0.46, -9), (0.85, 0)), scale=(1 - 0.05 * lag, 1 + 0.02 * lag))
    pose("belly", move=(46 * lag, 18 * lag), scale=(1 - 0.07 * lag, 1 + 0.05 * lag))
    # Голову сначала бросает вперёд (подбородок к груди), потом назад.
    pose("head", rot=K((0, 0), (0.08, -30, "out"), (0.22, 13), (0.40, 4), (0.8, 0)) + 6 * shake, move=(24 * lag + 8 * shake, -14 * k))
    pose("shoulder_r", rot=K((0, 0), (0.10, 16, "out"), (0.28, -22), (0.50, -6), (0.9, 0)), move=(10 * lag, 16 * k))
    pose("fore_r", rot=K((0, 0), (0.12, 14, "out"), (0.32, 6), (0.52, 14), (0.9, 0)))
    pose("hand_r", rot=18 * lag)
    pose("pauldron", rot=-14 * k + 8 * lag, move=(-6 * k, 30 * k - 10 * lag))
    pose("shoulder_l", rot=K((0, 0), (0.10, 52, "out"), (0.30, 6), (0.50, 14), (0.9, 0)))
    pose("fore_l", rot=K((0, 0), (0.13, 40, "out"), (0.32, -14), (0.55, 10), (0.9, 0)))
    pose("hand_l", rot=20 * lag)
    wave(t, pose, 26 * lag, 1 + k, 1.0)
    return {"face": ("grit", "blink") if t < 0.30 or 0.48 < t < 0.70 else "grit" if t < 0.82 else None,
            "hook_rot": -26 * lag, "loop_sway": 1.6 * lag, "sway": 0.8 * lag, "bend": 0.0,
            "foot_l": (K((0, 0), (0.10, 60, "out"), (0.24, -110, "in"), (0.56, -110), (0.80, 0)), K((0, 0), (0.09, 130, "out"), (0.24, 0, "in"), (0.56, 0), (0.68, 34), (0.80, 0)), K((0, 0), (0.10, 24, "out"), (0.24, 0))),
            "foot_r": (K((0, 0), (0.06, 0), (0.24, -210, "out"), (0.60, -210), (0.88, 0)), K((0, 0), (0.06, 0), (0.15, 44), (0.24, 0, "in"), (0.60, 0), (0.74, 40), (0.88, 0)), 0)}


def death(t, pose):
    """Поражение, 2.0 с: шатается, машет руками, падает на спину как дерево, отскакивает и затихает.
    Крюк вылетает из руки и звенит по палубе. Последний кадр держится."""
    K = lambda *p: keys(t, *p)
    sway = K((0, 0), (0.12, 1, "out"), (0.36, -0.75), (0.58, 0.7))            # назад — вперёд — назад
    fall = K((0.50, 0), (0.66, 0.10), (0.98, 1, "in"), (1.09, 0.945, "out"), (1.20, 1, "in"), (1.26, 0.985), (1.32, 1))
    down = K((0.60, 0), (0.98, 1, "in"))
    thud = K((0.96, 0), (1.02, 1, "out"), (1.14, -0.5), (1.26, 0.3), (1.42, 0))
    flail = K((0.40, 0), (0.62, 1, "out"), (0.90, 1), (1.10, 0, "in"))
    pose("root", move=(-70 * sway * (1 - down), -4 - 40 * abs(sway) * (1 - down)))
    pose("spine", rot=9 * sway * (1 - down) + 2 * down)
    pose("chest", rot=11 * sway * (1 - down) - 6 * flail + 3 * down)
    pose("belly", move=(34 * thud - 12 * sway, 10 * thud - 16 * down), scale=(1 - 0.09 * thud, 1 + 0.07 * thud))
    pose("head", rot=-16 * sway * (1 - down) - 20 * flail + 9 * down + 9 * thud, move=(0, 0))
    spin = math.sin(2 * math.pi * 2.6 * t)
    pose("shoulder_r", rot=-18 * sway * (1 - down) + 34 * flail - 6 * down, move=(0, 20 * flail))
    pose("fore_r", rot=22 * flail + 18 * spin * flail + 6 * down)
    pose("hand_r", rot=14 * spin * flail)
    pose("pauldron", rot=-8 * flail + 5 * thud, move=(8 * thud, 16 * flail))
    pose("shoulder_l", rot=22 * sway * (1 - down) + (24 + 14 * spin) * flail + K((1.0, 0), (1.34, -46, "in"), (1.42, -40), (1.5, -44)))
    pose("fore_l", rot=(34 + 22 * spin) * flail + K((1.0, 0), (1.36, -52, "in"), (1.5, -48)))
    pose("hand_l", rot=-10 * down)
    wave(t, pose, -23 * down + 16 * flail * (1 - down), 1 - 0.95 * down, 1.0)
    kick = K((0.92, 0), (1.04, 1, "out"), (1.22, 0, "in"))                     # ноги подпрыгивают
    hand = K((0.62, 0), (1.12, 1, "lin"), (1.24, 1.06), (1.34, 1.1))
    x = {"face": ("grit", "blink") if t > 0.96 or t < 0.10 else "roar" if 0.56 < t else "grit",
         "foot_l": (K((0, 0), (0.24, 0), (0.42, 130), (0.58, 60), (0.66, 0), (0.98, -560, "in"), (1.4, -600)) + 120 * kick, K((0, 0), (0.24, 0), (0.33, 60), (0.42, 0), (0.60, 0), (0.98, -40)), 10 * down + 8 * kick),
         "foot_r": (K((0, 0), (0.06, 0), (0.20, -90), (0.6, -40), (0.95, 0)) + 60 * kick, K((0, 0), (0.06, 0), (0.13, 40), (0.20, 0)), 0),
         "topple": (87 * fall, (1090 if GAME else 760) * K((0.56, 0), (0.98, 1, "in"), (1.12, 1.08, "out")), 60 * K((0.92, 0), (0.98, 0), (1.07, 1, "out"), (1.18, 0, "in"))),
         "hook_rot": -20 * sway, "loop": K((0, 6.6), (0.5, 5.0), (0.7, 0)), "loop_sway": 0.8 * sway}
    if t >= 0.62:  # крюк: взлетел, перевернулся, упал плашмя, подпрыгнул
        height = 5.6 * 4 * (k := min(hand, 1.0)) * (1 - k) + 0.7 * K((1.12, 0), (1.18, 1, "out"), (1.24, 0, "in"))
        x["toss"] = (hand, height, K((0.62, 0), (1.12, 1, "lin"), (1.18, 0.985), (1.24, 1)))
    return x


def ult(t, pose):
    """Стальная воля, 2.2 с: цепь обвивает Борга бронёй (0.15–0.70), встаёт щит, удар ботинком
    в палубу на 1.00 — волна по всем врагам, рёв. Броня остаётся до конца."""
    K = lambda *p: keys(t, *p)
    brace = K((0, 0), (0.18, 1, "out"), (0.66, 1), (0.80, 0))        # упёрся, сжался
    snap = K((0.64, 0), (0.70, 1, "out"), (0.80, 0))                 # цепь затянулась
    lift = K((0.72, 0), (0.88, 1, "out"), (0.93, 1), (1.00, 0, "in"))
    slam = K((0.94, 0), (1.00, 1, "in"), (1.12, 0.9), (1.40, 0.45), (2.15, 0))
    roar = K((1.04, 0), (1.18, 1, "out"), (1.72, 1), (2.10, 0))
    shake = math.sin(2 * math.pi * 11 * t) * roar
    pose("root", move=(-20 * brace - 95 * lift + 70 * slam, K((0, -4), (2.2, -4)) - 88 * brace + 26 * lift - 105 * slam))
    pose("spine", rot=-3 * brace + 7 * lift - 6 * slam + 5 * roar)
    pose("chest", rot=-5 * brace + 9 * lift - 8 * slam + 9 * roar,
         scale=(1 - 0.03 * brace - 0.04 * snap + 0.06 * roar, 1 + 0.03 * roar))
    jolt = K((1.00, 0), (1.05, 1, "out"), (1.17, -0.5), (1.30, 0.25), (1.45, 0))
    pose("belly", move=(3 * shake, -26 * jolt), scale=(1 - 0.04 * snap + 0.05 * jolt, 1 - 0.05 * jolt))
    pose("head", rot=-9 * brace + 4 * lift - 6 * slam + 14 * roar + 1.2 * shake, move=(0, -12 * brace))
    # Кулаки прижаты, на рёве разведены в стороны.
    pose("shoulder_r", rot=10 * brace - 30 * lift + 8 * slam - 30 * roar + 1.5 * shake, move=(24 * brace, 12 * lift - 8 * slam))
    pose("fore_r", rot=26 * brace - 6 * lift + 26 * roar)
    pose("hand_r", rot=8 * brace)
    pose("pauldron", rot=-4 * brace - 12 * lift + 6 * slam - 6 * roar, move=(12 * brace, 18 * lift - 14 * slam + 10 * roar))
    pose("shoulder_l", rot=-14 * brace + 26 * lift - 18 * slam + 26 * roar + 1.5 * shake)
    pose("fore_l", rot=-10 * brace + 16 * lift + 22 * roar)
    pose("hand_l")
    wave(t, pose, K((0, 0), (0.9, 6), (1.04, -26, "out"), (1.7, -14), (2.2, 0)), 1 + 0.9 * roar + 0.4 * brace, 2.2 / 2.2)
    return {"face": "grit" if 0.05 < t < 0.94 else "roar" if 0.94 <= t < 1.85 else None,
            "foot_l": (70 * lift + 60 * slam, 330 * lift, 16 * lift), "bend": lift,
            "foot_r": (-50 * K((0, 0), (0.12, 1, "out"), (1.8, 1), (2.15, 0)), 0, 0),
            "hook_rot": -8 * brace, "loop": K((0, 6.6), (0.15, 4.5), (1.7, 4.5), (2.1, 6.6)), "loop_sway": 0.6 * jolt,
            "armor": (K((0.12, 0), (0.66, 1, "lin")), K((0.12, 1.55), (0.60, 1.22), (0.70, 1, "in"))),
            "shell": (K((0.64, 0), (0.74, 1, "out"), (1.0, 0.65), (1.08, 1), (2.2, 0.6)), K((0.64, 0.8), (0.74, 1.05, "out"), (0.86, 1), (1.02, 1), (1.09, 1.08), (1.25, 1))),
            "glow": max(snap, K((0.66, 0), (0.80, 0.55), (1.0, 0.55), (1.08, 1), (2.2, 0.5)))}


def victory(t, pose):
    """Победа, 2 с по кругу: хохочет, живот трясётся, кулак с цепью вверх."""
    t /= 2.0
    laugh = 0.5 - 0.5 * math.cos(2 * math.pi * 5 * t)
    lag = 0.5 - 0.5 * math.cos(2 * math.pi * (5 * t - 0.22))
    slow = sin(t)
    pose("root", move=(8 * slow, -10 + 8 * laugh))
    pose("spine", rot=2.2 + 0.8 * slow)
    pose("chest", rot=2.6 + 0.8 * slow, move=(0, 7 * laugh), scale=(1.02 + 0.012 * laugh, 1 + 0.01 * laugh))
    pose("belly", move=(5 * lag, 15 * lag - 5), scale=(1.02 + 0.03 * lag, 1.01 + 0.03 * lag))
    pose("head", rot=5 + 2.4 * laugh + 2 * slow, move=(0, 4 * laugh))
    pose("shoulder_r", rot=-9 - 2 * lag, move=(0, 6 * laugh))
    pose("fore_r", rot=5 + 2 * slow)
    pose("hand_r", rot=2 * slow)
    pose("pauldron", rot=-4 * lag, move=(0, 9 * lag))
    pose("shoulder_l", rot=40 + 5 * slow, move=(0, 8 + 6 * laugh))
    pose("fore_l", rot=44 + 6 * sin(t, 1, 0.12))
    pose("hand_l", rot=6 * sin(t, 1, 0.2))
    wave(t, pose)
    return {"face": "blink" if 0.15 < t < 0.62 else None, "hook_rot": 3 * sin(t, 1, 0.3), "loop_sway": 0.25 * sin(t, 2, 0.3)}


# Клип: секунды, каждый N-й кадр из 24 к/с, движение, рамка (x0, y0, x1, y1).
WIDE = (-1000, -640, 3400, 2420)
CLIPS = {"idle": (3.0, 2, idle, VIEW), "attack": (1.6, 1, attack, WIDE), "skill": (1.6, 1, ram, (-500, 0, 2100, 2420)),
         "ult": (2.2, 1, ult, (-560, 0, 2200, 2560)),
         "hit": (1.0, 1, hurt, (-560, 100, 1900, 2420)), "death": (2.0, 1, death, (-1100, 0, 2500, 2560)), "victory": (2.0, 1, victory, VIEW)}


def spin_z(at, deg, scale=1.0):
    """Поворот (и размер) вокруг точки рисунка."""
    p = px(*at)
    return Matrix.Translation(p) @ Matrix.Rotation(math.radians(deg), 4, "Z") @ Matrix.Diagonal((scale, scale, 1, 1)) @ Matrix.Translation(-p)


def build(clip):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    seconds, step, move, view = CLIPS[clip]
    total = round(seconds * FPS)
    scene.render.engine = next(e for e in ("BLENDER_EEVEE", "BLENDER_EEVEE_NEXT") if _engine(scene, e))
    scene.eevee.taa_render_samples = 16
    x0, y0, x1, y1 = view
    scene.render.resolution_x, scene.render.resolution_y = round((x1 - x0) * SCALE), round((y1 - y0) * SCALE)
    scene.render.film_transparent = True
    scene.render.fps = FPS
    scene.frame_start, scene.frame_end, scene.frame_step = 0, total - 1, step
    scene.view_settings.view_transform = "Standard"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = max(x1 - x0, y1 - y0) / 100.0
    cam.location = px((x0 + x1) / 2, (y0 + y1) / 2) + Vector((0, 0, 10))
    scene.collection.objects.link(cam)
    scene.camera = cam

    rig = skeleton()
    parts = {name: piece(name, z, bones, rig) for name, z, bones in PIECES}
    chain = links(76)
    armored = clip == "ult"
    plates = links(72, ARMOR_LINK, "plate") if armored else []
    dome = quad("shell", os.path.join(PARTS, "shell.png"), 10.2, 11.9) if armored else None
    bones, rest = rig.pose.bones, {b.name: b.matrix_local.copy() for b in rig.data.bones}
    delta = lambda b: bones[b].matrix @ rest[b].inverted()  # куда кость унесла рисунок
    at = lambda b, p: rig.matrix_world @ delta(b) @ px(*p)

    def pose(bone, rot=0.0, move=(0, 0), scale=(1, 1)):
        p = bones[bone]
        p.rotation_euler.z = math.radians(rot)
        # Сдвиг задан в осях рисунка (x вправо, y вверх), px → в осях кости.
        p.location = rest[bone].to_3x3().inverted() @ Vector((move[0] / 100, move[1] / 100, 0))
        p.scale = (scale[0], scale[1], 1)

    def limb(bone, a, b):
        """Поставить кость от точки до точки: поворот и длина."""
        a0, b0 = (px(*p) for p in BONES[bone][:2])
        turn = math.atan2((b - a).y, (b - a).x) - math.atan2((b0 - a0).y, (b0 - a0).x)
        bones[bone].matrix = (Matrix.Translation(a) @ Matrix.Rotation(turn, 4, "Z") @ rest[bone].to_3x3().to_4x4()
                              @ Matrix.Diagonal((1, (b - a).length / (b0 - a0).length, 1, 1)))

    def leg(side, foot, bend=0.0):
        """Ступня стоит или шагает; колено — посередине между тазом и ступнёй, в приседе — наружу."""
        dx, dy, turn = foot
        hip0, knee0 = (px(*p) for p in BONES["thigh_" + side][:2])
        ankle0 = px(*BONES["foot_" + side][0])
        shift = Vector((dx / 100, dy / 100, 0))
        hip = delta("root") @ hip0
        ankle = ankle0 + shift
        squeeze = (hip0 - ankle0).length - (hip - ankle).length
        knee = knee0 + 0.5 * (hip - hip0) + 0.5 * shift + Vector(((-0.45 if side == "r" else 0.45) * max(squeeze, 0), 0, 0))
        if bend > 0:  # бег: настоящий сгиб коленом вперёд
            l1, l2 = (hip0 - knee0).length, (knee0 - ankle0).length
            d = ankle - hip
            reach = min(d.length, (l1 + l2) * 0.999)
            along = (l1 * l1 - l2 * l2 + reach * reach) / (2 * reach)
            out = math.sqrt(max(l1 * l1 - along * along, 0))
            u = d.normalized()
            knee = knee.lerp(hip + u * along + Vector((-u.y, u.x, 0)) * out, bend)
        limb("thigh_" + side, hip, knee)
        limb("shin_" + side, knee, ankle)
        bones["foot_" + side].matrix = Matrix.Translation(shift) @ spin_z(BONES["foot_" + side][0], turn) @ rest["foot_" + side]

    track = []
    for f in range(0, total, step):
        x = move(f / FPS, pose)
        bpy.context.view_layer.update()
        leg("r", x.get("foot_r", (0, 0, 0)), x.get("bend", 0.0))
        leg("l", x.get("foot_l", (0, 0, 0)), x.get("bend", 0.0))
        held = delta("hand_r") @ spin_z(HOOK_GRIP, x["hook_rot"])
        ring0 = px(*HOOK_TO[0])
        z_hook, z_chain = 0.6, 0.3
        if "fly" in x:  # крюк летит по дуге к цели и обратно в руку
            home = held @ ring0
            goal = px(*x["to"])
            back = Vector((-7.6, 0, 0))  # в цель входит остриё, кольцо не долетает
            p = home.lerp(goal + back, x["fly"]) + Vector((0, x["arc"] / 100 * math.sin(math.pi * x["fly"]), 0))
            held = Matrix.Translation(p) @ Matrix.Rotation(math.radians(22 + x["spin"]), 4, "Z") @ Matrix.Translation(-ring0)
            z_hook = 1.2
        if x.get("behind"):
            z_hook = -0.2
        angle, slide, bounce = x.get("topple", (0, 0, 0))
        world = Matrix.Translation(Vector((slide / 100, bounce / 100, 0))) @ spin_z(HEEL, angle)
        rig.matrix_world = world
        for path in ("location", "rotation_euler"):
            rig.keyframe_insert(path, frame=f)
        held = world @ held
        if "toss" in x:
            k, height, roll = x["toss"]
            start, land = held @ ring0, px(*((900, 2400) if GAME else (1500, 2262)))
            p = start.lerp(land, k) + Vector((0, height, 0))
            now = math.degrees(held.to_euler().z)
            held = Matrix.Translation(p) @ Matrix.Rotation(math.radians(now + (21.5 - 360 - now) * roll), 4, "Z") @ Matrix.Translation(-ring0)
            z_hook = 1.1
        bones["hook"].matrix = world.inverted() @ held @ rest["hook"]
        parts["hook"].location.z = z_hook
        parts["hook"].keyframe_insert("location", index=2, frame=f)
        for p in bones:
            for path in ("rotation_euler", "location", "scale"):
                p.keyframe_insert(path, frame=f)

        ring, palm = (held @ ring0).to_2d(), at("hand_l", (1275, 1200)).to_2d()
        reach = (ring - palm).length
        slack = 1.02 if "fly" in x else 1.04
        if "haul" in x:  # цепь идёт через правую руку, если та её держит, и дальше в левую
            grip = at("hand_r", (340, 1570)).to_2d()
            if x.get("hand") != "open":
                n = lay(chain, hang(ring, grip, (ring - grip).length * 1.01))
                n = lay(chain, hang(grip, palm, (grip - palm).length * 1.06), n)
            else:
                n = lay(chain, hang(ring, palm, reach * 1.05))
        else:
            n = lay(chain, hang(ring, palm, max(reach * slack, 0.0 if slack < 1.03 else x.get("slack", 12.1)), x.get("sway", 0)))
        loop = x.get("loop", 6.6)
        if loop > 1.2:
            out_a, out_b = at("hand_l", (1262, 1225)).to_2d(), at("hand_l", (1395, 1120)).to_2d()
            n = lay(chain, hang(out_a, out_b, max(loop, (out_a - out_b).length * 1.05), x.get("loop_sway", 0), power=0.55), n)
        for i, o in enumerate(chain):
            o.hide_render = o.hide_viewport = i >= n
            o.location.z = z_chain + 0.001 * i + (0.08 if i % 2 else 0)
            for path in ("location", "rotation_euler", "hide_render", "hide_viewport"):
                o.keyframe_insert(path, frame=f)
        if armored:
            grown, wide = x["armor"]
            coils, step = [], LINK * ARMOR_LINK * 0.92
            for y, rx, tilt, bone in ARMOR:  # виток: спереди поверх рубахи, сзади — за спиной
                n_ring = round(2 * math.pi * math.sqrt((rx**2 + 95**2) / 2) / step / 2) * 2
                coils += [(y, rx, tilt, bone, 2 * math.pi * k / n_ring) for k in range(n_ring)]
            for i, o in enumerate(plates):
                on = i < round(grown * len(coils))
                if on:
                    y, rx, tilt, bone, a = coils[i]
                    a += math.pi + (wide - 1) * 5  # затягиваясь, цепь проворачивается
                    spot = lambda a: at(bone, (782 + rx * wide * math.cos(a), y - math.tan(math.radians(tilt)) * rx * wide * math.cos(a) + 95 * wide * math.sin(a)))
                    p, q = spot(a), spot(a + 0.05)
                    o.location.x, o.location.y = p.x, p.y
                    o.location.z = (0.42 if math.sin(a) > 0 else -0.15) + 0.0005 * i + (0.02 if i % 2 else 0)
                    o.rotation_euler.z = math.atan2(q.y - p.y, q.x - p.x) - math.pi / 2
                    # У края виток уходит за бок — звенья короче.
                    o.scale.y = 0.55 + 0.45 * abs(math.sin(a))
                o.hide_render = o.hide_viewport = not on
                for path in ("location", "rotation_euler", "scale", "hide_render", "hide_viewport"):
                    o.keyframe_insert(path, frame=f)
            fade, size = x["shell"]
            dome.location = at("root", (770, 1360)) + Vector((0, 0, 1.4))
            dome.scale = (size, size, 1)
            dome.color = (1, 1, 1, 0 if GAME else fade)
            for path in ("location", "scale", "color"):
                dome.keyframe_insert(path, frame=f)
        opened = x.get("hand") == "open" and parts["arm_r_open"]
        shown = {n: n == x["face"] or n in (x["face"] or ()) for n in ("blink", "roar", "grit")} | {"arm_r": not opened, "arm_r_open": bool(opened)}
        flying = GAME and "fly" in x
        for o in [parts["hook"]] + chain * flying:
            if o is parts["hook"] or flying:
                for path in ("hide_render", "hide_viewport"):
                    setattr(o, path, flying)
                    o.keyframe_insert(path, frame=f)
        for name, on in shown.items():
            if parts[name]:
                for path in ("hide_render", "hide_viewport"):  # и в рендере, и в окне Blender
                    setattr(parts[name], path, not on)
                    parts[name].keyframe_insert(path, frame=f)
        blade = held @ px(760, 1840)
        track.append({"t": f / FPS, "blade": [blade.x * 100, H - blade.y * 100], "glow": x.get("glow", 0),
                      "near": z_hook > 0, "fly": x.get("fly"), "palm": [palm.x * 100, H - palm.y * 100], "ring": [ring.x * 100, H - ring.y * 100]})
    scene["track"] = json.dumps(track)
    return scene


def _engine(scene, name):
    try:
        scene.render.engine = name
        return True
    except TypeError:
        return False


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    clip = args[0]
    if GAME:  # общая рамка у всех клипов, середина — тело
        seconds, step, move, _ = CLIPS[clip]
        CLIPS[clip] = (seconds, {"idle": 2, "ult": 2, "death": 2, "victory": 2}.get(clip, 1), move, (-590, 0, 2110, 2560))
    scene = build(clip)
    if "--save" in args:
        bpy.ops.file.pack_all()
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(PARTS, f"borg_{clip}.blend"))
        return
    out = os.path.join(PARTS, "game" if GAME else "render", clip)
    os.makedirs(out, exist_ok=True)
    if "--frame" in args:
        f = int(args[args.index("--frame") + 1])
        scene.frame_set(f)
        scene.render.filepath = os.path.join(out, f"test{f:03}.png")
        bpy.ops.render.render(write_still=True)
    else:
        scene.render.filepath = os.path.join(out, "f")
        bpy.ops.render.render(animation=True)
    json.dump({"fps": FPS / CLIPS[clip][1], "view": CLIPS[clip][3], "scale": SCALE, "track": json.loads(scene["track"])}, open(os.path.join(out, "meta.json"), "w"))


main()
