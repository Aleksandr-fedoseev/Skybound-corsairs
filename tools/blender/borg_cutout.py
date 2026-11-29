"""Перекладка Борга: куски рисунка на плоскостях, шарниры — пустышки, удар ближнего боя.

В Blender: exec(open("tools/blender/borg_cutout.py").read()) — сцена «BorgCutout».
Фоном: blender -b -P tools/blender/borg_cutout.py -- render — кадры в art/2d/borg/rig/render/.

Куски (art/2d/borg/rig/p_*.png) — во всю рамку заготовки ref.png (900×1600): тело без правой
руки, плечо с наплечником, предплечье с кулаком и крюком, цепь из кулака. 1 единица = 100 px.
"""
import math
import os
import sys

import bpy

try:
    ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
except NameError:  # exec() в живом Blender — путь от рабочей папки проекта
    ROOT = os.getcwd()
if not os.path.isdir(os.path.join(ROOT, "art")):
    ROOT = "/home/marcipan/Документы/GitHub/skybound-corsairs"
RIG = os.path.join(ROOT, "art/2d/borg/rig")
W, H = 900, 1600
FPS = 24

# Шарниры в пикселях рамки: тело качается у ног, рука — в плече и локте, цепь — у кулака.
PIVOTS = {
    "body": (470, 1440),
    "shoulder": (240, 560),
    "elbow": (150, 790),
    "chain": (240, 955),
    "wrist": (300, 875),
}
PIECES = [("body", "p_body.png", 0.0), ("shoulder", "p_upper.png", 0.02),
          ("elbow", "p_lower.png", 0.03), ("chain", "p_chain.png", 0.025),
          ("wrist", "p_hook.png", 0.028)]
PARENT = {"body": None, "shoulder": "body", "elbow": "shoulder", "chain": "elbow", "wrist": "elbow"}

# Удар сверху: (кадр, плечо°, локоть°, кисть°, наклон тела°, рост тела ×). Плюс — против часовой.
# Рука идёт по кругу по часовой: вниз → назад → над головой → обрушивается вперёд-вниз и
# проходит дальше вниз-назад в стойку; крюк в кулаке отстаёт и в ударе смотрит остриём вниз.
KEYS = [
    (1, 0, 0, 0, 0, 1.0),
    (4, -60, 20, 25, 2, 1.01),        # пошёл назад
    (8, -150, 45, 45, 5, 1.03),       # замах над головой, тело откинулось
    (10, -160, 50, 50, 6, 1.03),      # пик
    (12, -259, -55, -70, -9, 0.95),   # удар: рука вперёд почти горизонтально, крюк вниз-вперёд
    (13, -268, -60, -82, -10, 0.94),  # перехлёст
    (18, -262, -57, -76, -8, 0.96),   # держит у цели
    (28, -360, 0, 0, 0, 1.0),         # проходит вниз в стойку
]
LAST = 30


def px(x, y):
    return (x / 100.0, (H - y) / 100.0)


def material(name, path):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    for n in list(nt.nodes):
        nt.nodes.remove(n)
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(path, check_existing=True)
    tex.image.reload()  # кусок могли перерезать — не брать старый из памяти
    tex.interpolation = "Linear"
    emit = nt.nodes.new("ShaderNodeEmission")
    clear = nt.nodes.new("ShaderNodeBsdfTransparent")
    mix = nt.nodes.new("ShaderNodeMixShader")
    nt.links.new(tex.outputs["Color"], emit.inputs["Color"])
    nt.links.new(tex.outputs["Alpha"], mix.inputs["Fac"])
    nt.links.new(clear.outputs[0], mix.inputs[1])
    nt.links.new(emit.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], out.inputs["Surface"])
    try:
        mat.surface_render_method = "BLENDED"
    except (AttributeError, TypeError):
        mat.blend_method = "BLEND"
    return mat


def card(name, path, z):
    """Плоскость во всю рамку с куском рисунка."""
    mesh = bpy.data.meshes.new(name)
    w, h = W / 100.0, H / 100.0
    mesh.from_pydata([(0, 0, z), (w, 0, z), (w, h, z), (0, h, z)], [], [(0, 1, 2, 3)])
    uv = mesh.uv_layers.new()
    for i, co in enumerate([(0, 0), (1, 0), (1, 1), (0, 1)]):
        uv.data[i].uv = co
    mesh.materials.append(material(name, path))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def build():
    scene = bpy.data.scenes.get("BorgCutout") or bpy.data.scenes.new("BorgCutout")
    bpy.context.window.scene = scene if bpy.context.window else None
    for o in list(scene.collection.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    scene.render.engine = "BLENDER_EEVEE" if "BLENDER_EEVEE" in [
        i.identifier for i in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items] else scene.render.engine
    scene.render.resolution_x, scene.render.resolution_y = W, H
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.render.fps = FPS
    scene.frame_start, scene.frame_end = 1, LAST
    scene.view_settings.view_transform = "Standard"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"

    joints = {}
    for name in ["body", "shoulder", "elbow", "chain", "wrist"]:
        e = bpy.data.objects.new("J_" + name, None)
        e.empty_display_size = 0.3
        scene.collection.objects.link(e)
        joints[name] = e
    # Шарниры: мировое положение = точка рамки; иерархия тело → плечо → локоть → цепь.
    for name, e in joints.items():
        x, y = px(*PIVOTS[name])
        parent = PARENT[name]
        if parent:
            e.parent = joints[parent]
            px0, py0 = px(*PIVOTS[parent])
            e.location = (x - px0, y - py0, 0)
        else:
            e.location = (x, y, 0)
    bpy.context.view_layer.update()
    for name, file, z in PIECES:
        obj = card("P_" + name, os.path.join(RIG, file), z)
        obj.parent = joints[name]
        obj.matrix_parent_inverse = joints[name].matrix_world.inverted()

    cam_data = bpy.data.cameras.new("Cam")
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = H / 100.0
    cam = bpy.data.objects.new("Cam", cam_data)
    cam.location = (W / 200.0, H / 200.0, 10)
    scene.collection.objects.link(cam)
    scene.camera = cam

    animate(joints)
    return scene


def animate(joints):
    prev = 0.0
    for frame, sh, el, wr, lean, tall in KEYS:
        joints["shoulder"].rotation_euler = (0, 0, math.radians(sh))
        joints["elbow"].rotation_euler = (0, 0, math.radians(el))
        joints["wrist"].rotation_euler = (0, 0, math.radians(wr))
        joints["body"].rotation_euler = (0, 0, math.radians(lean))
        joints["body"].scale = (2.0 - tall, tall, 1)
        # Цепь висит вниз: гасит поворот руки (к ближайшему углу), отставая на четверть рывка.
        arm = sh + el + lean
        norm = lambda a: (a + 180.0) % 360.0 - 180.0
        chain = norm(-arm) + 0.25 * norm(prev - arm)
        prev = arm
        joints["chain"].rotation_euler = (0, 0, math.radians(chain))
        for name in ("shoulder", "elbow", "chain", "wrist"):
            joints[name].keyframe_insert("rotation_euler", index=2, frame=frame)
        joints["body"].keyframe_insert("rotation_euler", index=2, frame=frame)
        joints["body"].keyframe_insert("scale", frame=frame)


def render(scene):
    out = os.path.join(RIG, "render")
    os.makedirs(out, exist_ok=True)
    scene.render.filepath = os.path.join(out, "f")
    bpy.ops.render.render(animation=True, scene=scene.name)


scene = build()
if "render" in sys.argv:
    render(scene)
print("BorgCutout готов:", [o.name for o in scene.collection.objects])
