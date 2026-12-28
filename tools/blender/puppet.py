"""Кукла героя: части рисунка на гнущихся сетках, скелет, оружие на костях; движения — ключами.

  python3 tools/sprites/puppet_parts.py ren                        # части в art/2d/ren/puppet/
  blender -b -P tools/blender/puppet.py -- ren attack [--frame N]  # кадры в art/2d/ren/puppet/frames/attack/
  blender -b -P tools/blender/puppet.py -- ren attack --save       # сцена .blend — открыть и посмотреть

Герой описан в tools/blender/heroes/<герой>.py: кости, части, клипы. Борг — отдельно (borg_puppet.py):
у него цепь и крюк. Координаты — пиксели рисунка 1512×2688 (y вниз); 1 единица Blender = 100 px.
"""
import importlib.util
import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
W, H = 1512, 2688
FPS = 24
SCALE = float(os.environ.get("PUPPET_SCALE", 0.4))
CELL = 24  # клетка сетки, px
TRAIL_STEPS, TRAIL_DT = 14, 1 / 150  # шлейф клинка: сколько положений назад и через сколько секунд


def px(x, y):
    return Vector((x / 100.0, (H - y) / 100.0, 0.0))


def material(name, path=None):
    """Картинка (или цвет вершин) без света; прозрачность умножается на альфу объекта."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    new = nt.nodes.new
    out, emit, clear, mix = (new("ShaderNode" + n) for n in ("OutputMaterial", "Emission", "BsdfTransparent", "MixShader"))
    if path:
        src = new("ShaderNodeTexImage")
        src.image = bpy.data.images.load(path)
        src.extension = "CLIP"
    else:
        src = new("ShaderNodeVertexColor")
        src.layer_name = "col"
    info, mul = new("ShaderNodeObjectInfo"), new("ShaderNodeMath")
    mul.operation = "MULTIPLY"
    nt.links.new(src.outputs["Color"], emit.inputs["Color"])
    nt.links.new(src.outputs["Alpha"], mul.inputs[0])
    nt.links.new(info.outputs["Alpha"], mul.inputs[1])
    nt.links.new(mul.outputs[0], mix.inputs["Fac"])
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


class Puppet:
    def __init__(self, hero, name):
        self.hero, self.dir = hero, os.path.join(ROOT, "art/2d", name, "puppet")
        self.rig = self.skeleton()
        self.bones = self.rig.pose.bones
        self.rest = {b.name: b.matrix_local.copy() for b in self.rig.data.bones}
        self.parts = {p[0]: self.piece(*p) for p in hero.PIECES}
        self.world = Matrix.Identity(4)

    def skeleton(self):
        arm = bpy.data.armatures.new("rig")
        rig = bpy.data.objects.new("rig", arm)
        bpy.context.scene.collection.objects.link(rig)
        bpy.context.view_layer.objects.active = rig
        bpy.ops.object.mode_set(mode="EDIT")
        for name, (a, b, parent) in self.hero.BONES.items():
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

    def weights(self, pts, bones):
        """Вес точки падает с расстоянием до кости; жёсткие и мягкие места — tune() героя."""
        d = np.stack([seg_dist(pts, *self.hero.BONES[b][:2]) for b in bones], 1) + 10.0
        w = d ** -5.0
        w /= w.sum(1, keepdims=True)
        for bone, k in self.hero.tune(pts, bones).items():  # доля 0…1, которую кость забирает целиком
            if bone in bones:
                i = bones.index(bone)
                w *= (1 - k)[:, None]
                w[:, i] += k
        w[w < 0.01] = 0
        return w / w.sum(1, keepdims=True)

    def piece(self, name, z, bones, fit=None):
        """Часть: картинка на сетке. `fit` — ((x,y),(x,y)) → ((x,y),(x,y)): предмет, нарисованный отдельно."""
        file = (fit or {}).get("image", name)
        path = os.path.join(self.dir, file + ".png")
        if not os.path.exists(path):
            print("НЕТ ЧАСТИ", path)
            return None
        mat = material(name, path)
        img = next(n for n in mat.node_tree.nodes if n.type == "TEX_IMAGE").image
        iw, ih = img.size
        flat = np.empty(iw * ih * 4, np.float32)  # не img.pixels[:]: список чисел занимал бы сотни мегабайт
        img.pixels.foreach_get(flat)
        alpha = flat.reshape(ih, iw, 4)[::-1, :, 3].copy()
        del flat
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
        if fit:
            (a0, a1), (b0, b1) = np.array(fit["from"], float), np.array(fit["to"], float)
            va, vb = complex(*(a1 - a0)), complex(*(b1 - b0))
            c = ((src[:, 0] - a0[0]) + 1j * (src[:, 1] - a0[1]))
            c = (c / va).conj() * vb if fit.get("flip") else c * (vb / va)
            pts = np.stack([c.real + b0[0], c.imag + b0[1]], 1)
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([tuple(px(*p)) for p in pts], [], faces)
        uv = mesh.uv_layers.new()
        for loop in mesh.loops:
            x, y = src[loop.vertex_index]
            uv.data[loop.index].uv = (x / iw, 1 - y / ih)
        mesh.materials.append(mat)
        obj = bpy.data.objects.new(name, mesh)
        obj.parent = self.rig
        obj.location.z = z
        bpy.context.scene.collection.objects.link(obj)
        w = np.ones((len(pts), 1)) if len(bones) == 1 else self.weights(pts, bones)
        for i, b in enumerate(bones):
            group = obj.vertex_groups.new(name=b)
            for v in np.nonzero(w[:, i])[0]:
                group.add([int(v)], float(w[v, i]), "REPLACE")
        mod = obj.modifiers.new("rig", "ARMATURE")
        mod.object = self.rig
        return obj

    def delta(self, b):
        return self.bones[b].matrix @ self.rest[b].inverted()  # куда кость унесла рисунок

    def at(self, bone, p):
        return self.world @ self.delta(bone) @ px(*p)

    def pose(self, bone, rot=0.0, move=(0, 0), scale=(1, 1)):
        """Поворот в градусах (плюс — против часовой), сдвиг в осях рисунка (x вправо, y вверх), px."""
        p = self.bones[bone]
        p.rotation_euler.z = math.radians(rot)
        p.location = self.rest[bone].to_3x3().inverted() @ Vector((move[0] / 100, move[1] / 100, 0))
        p.scale = (scale[0], scale[1], 1)

    def limb(self, bone, a, b):
        """Поставить кость от точки до точки: поворот и длина."""
        a0, b0 = (px(*p) for p in self.hero.BONES[bone][:2])
        turn = math.atan2((b - a).y, (b - a).x) - math.atan2((b0 - a0).y, (b0 - a0).x)
        self.bones[bone].matrix = (Matrix.Translation(a) @ Matrix.Rotation(turn, 4, "Z") @ self.rest[bone].to_3x3().to_4x4()
                                   @ Matrix.Diagonal((1, (b - a).length / (b0 - a0).length, 1, 1)))

    def leg(self, side, foot, bend):
        """Ступня стоит, где поставлена (dx, dy, поворот); колено сгибается само: `bend` 1 — вперёд, −1 — назад."""
        dx, dy, turn = foot
        B = self.hero.BONES
        hip0, knee0 = (px(*p) for p in B["thigh_" + side][:2])
        ankle0 = px(*B["foot_" + side][0])
        shift = Vector((dx / 100, dy / 100, 0))
        hip, ankle = self.delta("root") @ hip0, ankle0 + shift
        l1, l2 = (hip0 - knee0).length, (knee0 - ankle0).length
        d = ankle - hip
        rest_len = (ankle0 - hip0).length
        # Прямо стоящая нога сохраняет рисунок; укороченная — сгибается по-настоящему.
        lazy = knee0 + 0.5 * (hip - hip0) + 0.5 * shift
        reach = min(d.length, (l1 + l2) * 0.999)
        along = (l1 * l1 - l2 * l2 + reach * reach) / (2 * reach)
        out = math.sqrt(max(l1 * l1 - along * along, 0))
        u = d.normalized()
        knee = hip + u * along + Vector((-u.y, u.x, 0)) * out * (1 if bend >= 0 else -1)
        k = min(1.0, max(0.0, 1 - d.length / rest_len) * 9) * min(1.0, abs(bend))
        knee = lazy.lerp(knee, k)
        self.limb("thigh_" + side, hip, knee)
        self.limb("shin_" + side, knee, ankle)
        self.bones["foot_" + side].matrix = Matrix.Translation(shift) @ spin_z(B["foot_" + side][0], turn) @ self.rest["foot_" + side]

    def apply(self, move, t):
        """Поставить всю куклу в момент t; возвращает, что вернул клип."""
        for b in self.bones:
            b.rotation_euler, b.location, b.scale = (0, 0, 0), (0, 0, 0), (1, 1, 1)
        x = move(t, self.pose) or {}
        up = bpy.context.view_layer.update
        up()
        for side, default in (("r", self.hero.BEND[0]), ("l", self.hero.BEND[1])):
            self.leg(side, x.get("foot_" + side, (0, 0, 0)), x.get("bend_" + side, default))
        angle, slide, rise = x.get("topple", (0, 0, 0))
        self.world = Matrix.Translation(Vector((slide / 100, rise / 100, 0))) @ spin_z(x.get("pivot", self.hero.HEEL), angle)
        sx = x.get("turn", 1.0)  # разворот вокруг вертикали: 1 — лицом, 0 — ребром, −1 — зеркально
        if sx != 1.0:
            c = px(*self.hero.AXIS)
            sx = math.copysign(max(abs(sx), 0.12), sx)
            self.world = self.world @ Matrix.Translation(c) @ Matrix.Diagonal((sx, 1, 1, 1)) @ Matrix.Translation(-c)
        if "slide" in x:  # вся фигура вместе с опорной ступнёй
            self.world = Matrix.Translation(Vector((x["slide"] / 100, 0, 0))) @ self.world
        if "stretch" in x:  # растянуть на рывке, сплющить на ударе: вокруг точки опоры, с наклоном оси
            kx, ky, tilt = x["stretch"]
            c, turn = px(*x.get("pivot", self.hero.HEEL)), Matrix.Rotation(math.radians(tilt), 4, "Z")
            self.world = (self.world @ Matrix.Translation(c) @ turn @ Matrix.Diagonal((kx, ky, 1, 1)) @ turn.inverted()
                          @ Matrix.Translation(-c))
        self.rig.matrix_world = self.world
        up()
        for side, (bone, point, k, bend) in x.get("grab", {}).items():
            if k > 0.001:
                self.grab(side, bone, point, k, bend)
        # Выпавший предмет: своё место и поворот, не за рукой. (кость, точка хвата, x, y, угол, доля)
        for bone, (grip, to, deg, k) in x.get("loose", {}).items():
            m = self.delta(bone)
            now = math.degrees(m.to_euler().z)
            p = (self.world @ m @ px(*grip)).lerp(px(*to), k) if k < 1 else px(*to)
            m = Matrix.Translation(p) @ Matrix.Rotation(math.radians(now + (deg - now) * k), 4, "Z") @ Matrix.Translation(-px(*grip))
            self.bones[bone].matrix = self.world.inverted() @ m @ self.rest[bone]
        up()
        if "swing" in x:
            self.swing(*self.hero.BALL[:4], *x["swing"], self.hero.BALL[4])
            up()
        return x

    def grab(self, side, bone, point, k, bend):
        """Рука сама тянется к точке на предмете (вторая рука на рукояти): `k` — доля, `bend` — куда локоть."""
        up_name, fore_name, palm = self.hero.ARMS[side]
        B, update = self.hero.BONES, bpy.context.view_layer.update
        s0, e0, p0 = px(*B[up_name][0]), px(*B[fore_name][0]), px(*palm)
        a = self.bones[up_name].head.copy()
        goal = (self.delta(fore_name) @ p0).lerp(self.delta(bone) @ px(*point), k)
        l1, l2 = (e0 - s0).length, (p0 - e0).length
        d = goal - a
        reach = min(max(d.length, abs(l1 - l2) * 1.02), (l1 + l2) * 0.999)
        u = d.normalized()
        along = (l1 * l1 - l2 * l2 + reach * reach) / (2 * reach)
        elbow = a + u * along + Vector((-u.y, u.x, 0)) * math.sqrt(max(l1 * l1 - along * along, 0)) * bend
        for name, start, r0, r1, to in ((up_name, a, s0, e0, elbow), (fore_name, elbow, e0, p0, goal)):
            turn = math.atan2((to - start).y, (to - start).x) - math.atan2((r1 - r0).y, (r1 - r0).x)
            self.bones[name].matrix = Matrix.Translation(start) @ Matrix.Rotation(turn, 4, "Z") @ self.rest[name].to_3x3().to_4x4()
            update()

    def swing(self, ball, bone, ring, grip, theta, length, floor):
        """Груз на цепи: на расстоянии `length` от кольца рукояти под углом `theta`; ниже палубы не уходит."""
        a = self.at(bone, ring)
        u = Vector((math.cos(math.radians(theta)), math.sin(math.radians(theta)), 0))
        p = a + u * length / 100
        radius, ear = getattr(self.hero, "BALL_SIZE", (1.3, 1.9))  # радиус шара и расстояние от ушка до середины
        p.y = max(p.y, (H - floor) / 100 + radius - ear * u.y)
        deg = math.degrees(math.atan2((p - a).y, (p - a).x)) + 90
        m = Matrix.Translation(p) @ Matrix.Rotation(math.radians(deg), 4, "Z") @ Matrix.Translation(-px(*grip))
        self.bones[ball].matrix = self.world.inverted() @ m @ self.rest[ball]


def hang(a, b, length, n=60):
    """Провисшая цепь нужной длины между точками."""
    a, b = np.array(a), np.array(b)
    t = np.linspace(0, 1, n)[:, None]
    lo, hi = 0.0, 12.0
    for _ in range(24):
        sag = (lo + hi) / 2
        p = a + (b - a) * t + np.array([0, -sag]) * 4 * t * (1 - t)
        lo, hi = (sag, hi) if np.linalg.norm(np.diff(p, axis=0), axis=1).sum() < length else (lo, sag)
    return p


class Chain:
    """Звенья от кольца рукояти до груза (рисунок звеньев — от цепи Борга)."""

    def __init__(self, spec):
        self.a, self.b, self.length, self.size, self.z = spec
        self.step = 0.56 * self.size
        mats = [material(f"link{k}", os.path.join(ROOT, f"art/2d/borg/puppet/link_{k}.png")) for k in ("face", "edge")]
        self.items = []
        for i in range(math.ceil(self.length / 100 / self.step) + 2):
            w, h = ((0.225, 0.385), (0.106, 0.385))[i % 2]
            w, h = w * self.size, h * self.size
            mesh = bpy.data.meshes.new(f"link{i}")
            mesh.from_pydata([(-w, -h, 0), (w, -h, 0), (w, h, 0), (-w, h, 0)], [], [(0, 1, 2, 3)])
            uv = mesh.uv_layers.new()
            for k, c in enumerate([(0, 0), (1, 0), (1, 1), (0, 1)]):
                uv.data[k].uv = c
            mesh.materials.append(mats[i % 2])
            o = bpy.data.objects.new(f"link{i:02}", mesh)
            bpy.context.scene.collection.objects.link(o)
            self.items.append(o)

    def lay(self, pup, f, z):
        # Кольцо рукояти на каждом рисунке в своём месте: HANDLE разворота.
        a, b = pup.at(*getattr(pup.hero, "HANDLE", self.a)).to_2d(), pup.at(*self.b).to_2d()
        path = hang(a, b, max(self.length / 100, (a - b).length * 1.005))
        d = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
        spots = np.arange(self.step / 2, d[-1], self.step)
        for i, o in enumerate(self.items):
            if i < len(spots):
                s = spots[i]
                x, y = (np.interp(s, d, path[:, k]) for k in (0, 1))
                dx, dy = (np.interp(s + 0.05, d, path[:, k]) - np.interp(s - 0.05, d, path[:, k]) for k in (0, 1))
                o.location = (x, y, (self.z if z is None else z) + 0.001 * i + (0.02 if i % 2 else 0))
                o.rotation_euler.z = math.atan2(dy, dx) - math.pi / 2
                o.keyframe_insert("location", frame=f)
                o.keyframe_insert("rotation_euler", frame=f)
            key_visible(o, i < len(spots), f)


def spin_z(at, deg):
    p = px(*at)
    return Matrix.Translation(p) @ Matrix.Rotation(math.radians(deg), 4, "Z") @ Matrix.Translation(-p)


def ribbon(name, pairs, color, z, mask=None, strands=None):
    """Шлейф: лента по следу (основание, остриё) от свежего к старому; гаснет к хвосту и к рукояти."""
    n = len(pairs)
    verts, cols, faces = [], [], []
    rows = strands or ((0.0, 0.0), (0.45, 0.25), (0.9, 0.95), (1.0, 0.55))
    m = len(rows)
    for i, (a, b) in enumerate(pairs):
        k = (1 - i / (n - 1)) ** 1.5
        for f, al in rows:
            p = a.lerp(b, f)
            verts.append((p.x, p.y, 0))
            hot = 0.6 * k * al
            cols.append([c + (1 - c) * hot for c in color[:3]] + [k * al * color[3]])
    for i in range(n - 1):
        if mask and not mask[i]:
            continue
        for j in range(m - 1):
            q = i * m + j
            faces.append((q, q + 1, q + m + 1, q + m))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    layer = mesh.color_attributes.new("col", "FLOAT_COLOR", "POINT")
    for i, c in enumerate(cols):
        layer.data[i].color = c
    mesh.materials.append(bpy.data.materials.get("trail") or material("trail"))
    o = bpy.data.objects.new(name, mesh)
    o.location.z = z
    bpy.context.scene.collection.objects.link(o)
    return o


def bodies(hero):
    """Развороты корпуса: у каждого свой рисунок и скелет. Нет BODIES — корпус один, сам герой."""
    return {"stand": hero} | getattr(hero, "BODIES", {})


def body_at(plan, t):
    """Какой разворот стоит в момент t: план — [(с какой секунды, разворот), …]."""
    name = "stand"
    for start, body in plan:
        if t >= start - 1e-3:
            name = body
    return name


def key_visible(o, on, f):
    for path in ("hide_render", "hide_viewport"):
        setattr(o, path, not on)
        o.keyframe_insert(path, frame=f)


def build(name, clip):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, "tools/blender/heroes", name + ".py"))
    sys.path.insert(0, os.path.join(ROOT, "tools/blender"))
    hero = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(hero)
    scene = bpy.context.scene
    seconds, step, move, *plan = hero.CLIPS[clip]
    plan = plan[0] if plan else [(0, "stand")]
    total = round(seconds * FPS)
    for e in ("BLENDER_EEVEE", "BLENDER_EEVEE_NEXT"):
        try:
            scene.render.engine = e
            break
        except TypeError:
            pass
    scene.eevee.taa_render_samples = 16
    x0, y0, x1, y1 = hero.VIEW
    r = scene.render
    r.resolution_x, r.resolution_y = round((x1 - x0) * SCALE), round((y1 - y0) * SCALE)
    r.film_transparent, r.fps = True, FPS
    r.image_settings.file_format, r.image_settings.color_mode = "PNG", "RGBA"
    scene.view_settings.view_transform = "Standard"
    scene.frame_start, scene.frame_end, scene.frame_step = 0, total - 1, step
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = max(x1 - x0, y1 - y0) / 100.0
    cam.location = px((x0 + x1) / 2, (y0 + y1) / 2) + Vector((0, 0, 20))
    scene.collection.objects.link(cam)
    scene.camera = cam

    used = {b for _, b in plan}
    pups = {b: Puppet(spec, name) for b, spec in bodies(hero).items() if b in used}
    pup = None
    chain = Chain(hero.CHAIN) if hasattr(hero, "CHAIN") else None
    track = []
    for f in range(0, total, step):
        t = f / FPS
        now = body_at(plan, t)
        pup = pups[now]
        body = pup.hero
        x = pup.apply(move, t)
        trails = {}
        for tag, strength in x.get("trail", {}).items():  # след клинка за последние мгновения
            if strength > 0.02:
                bone, base, tip, color = hero.TRAILS[tag]
                trails[tag] = (color[:3] + (color[3] * strength,), bone, base, tip, [])
        if trails:
            steps, dt = getattr(hero, "TRAIL", (TRAIL_STEPS, TRAIL_DT))
            for k in range(steps):  # шлейф тянется и через смену разворота
                back = max(0.0, t - k * dt)
                past = pups[body_at(plan, back)]
                past.apply(move, back)
                for tag, (_, bone, base, tip, path) in trails.items():
                    # Кость — своя у каждого разворота: в стойке клинок может быть на груди, в ударе — на руке.
                    own, base, tip, _ = getattr(past.hero, "TRAILS", hero.TRAILS)[tag]
                    path.append((past.at(own, base), past.at(own, tip)))
            x = pup.apply(move, t)
            for tag, (color, *_, path) in trails.items():
                o = ribbon(f"trail_{tag}_{f}", path, color, 1.3, None, getattr(hero, "STRANDS", None))
                key_visible(o, False, f - step)
                key_visible(o, True, f)
                key_visible(o, False, f + step)
        if x.get("swirl", (0, 0))[1] > 0.02:  # кольцо клинков в круговом ударе: перед телом и за ним
            head, strength = x["swirl"]
            cx, cy, big, flat = hero.SWIRL
            arc = [math.radians(head - 200 * k / 40) for k in range(41)]
            spot = lambda a, q: px(cx + big * q * math.cos(a), cy + big * q * flat * math.sin(a))
            pairs = [(spot(a, 0.62), spot(a, 1.0)) for a in arc]
            for side, z in ((1, 1.4), (-1, -1.5)):  # sin > 0 — ближняя половина (ниже на экране)
                o = ribbon(f"swirl{side}_{f}", pairs, hero.SWIRL_COLOR[:3] + (strength,), z, [math.sin(a) * side >= 0 for a in arc])
                key_visible(o, False, f - step)
                key_visible(o, True, f)
                key_visible(o, False, f + step)
        if chain:
            chain.lay(pup, f, x.get("chain_z"))
        for path in ("location", "rotation_euler", "scale"):
            pup.rig.keyframe_insert(path, frame=f)
            for p in pup.bones:
                p.keyframe_insert(path, frame=f)
        for other, idle_pup in pups.items():
            if other != now:
                for o in idle_pup.parts.values():
                    if o:
                        key_visible(o, False, f)
        show = set(body.DEFAULT) | set(x.get("show", ()))
        show -= set(x.get("hide", ()))
        for part, o in pup.parts.items():
            if o is None:
                continue
            key_visible(o, part in show, f)
            z = x.get("z", {}).get(part, dict((p[0], p[1]) for p in body.PIECES)[part])
            o.location.z = z
            o.keyframe_insert("location", index=2, frame=f)
            o.color = (1, 1, 1, x.get("alpha", {}).get(part, 1.0))
            o.keyframe_insert("color", frame=f)
        spots = {n: pup.at(b, q) for n, (b, q) in getattr(body, "TRACK", {}).items()}
        track.append({"t": t} | {n: [round(p.x * 100, 1), round(H - p.y * 100, 1)] for n, p in spots.items()})
    for action in bpy.data.actions:  # между ключами — без плавных догадок Blender
        for curve in _curves(action):
            for k in curve.keyframe_points:
                k.interpolation = "LINEAR"
    return scene, hero, track, pup.dir


def _curves(action):
    if hasattr(action, "fcurves"):
        return list(action.fcurves)
    return [c for layer in action.layers for s in layer.strips for bag in s.channelbags for c in bag.fcurves]


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    name, clip = args[:2]
    scene, hero, track, folder = build(name, clip)
    if "--save" in args:
        bpy.ops.file.pack_all()
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, f"{name}_{clip}.blend"))
        return
    if "--frame" in args:
        out = os.path.join(folder, "test")
        for f in args[args.index("--frame") + 1].split(","):
            scene.frame_set(int(f))
            scene.render.filepath = os.path.join(out, f"{clip}_{int(f):03}.png")
            bpy.ops.render.render(write_still=True)
        return
    out = os.path.join(folder, "frames", clip)
    os.makedirs(out, exist_ok=True)
    for old in os.listdir(out):
        os.remove(os.path.join(out, old))
    scene.render.filepath = os.path.join(out, "")
    bpy.ops.render.render(animation=True)
    seconds, step = hero.CLIPS[clip][:2]
    meta = {"packed": True, "pingpong": False, "fps": FPS / step, "view": hero.VIEW, "scale": SCALE, "track": track}
    if clip not in ("idle", "victory", "wounded"):
        meta["seconds"] = seconds
    json.dump(meta, open(os.path.join(out, "meta.json"), "w"))


main()
