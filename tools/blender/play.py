"""Показать сцену в окне Blender: вид из камеры, цвета как в рендере, анимация по кругу.

  blender art/2d/borg/puppet/borg_<клип>.blend -P tools/blender/play.py
"""
import bpy

bpy.context.preferences.view.show_splash = False
bpy.context.preferences.use_preferences_save = False  # настройки пользователя не трогаем


def show():
    win = bpy.context.window_manager.windows[0]
    area = max((a for a in win.screen.areas), key=lambda a: a.width * a.height)
    area.type = "VIEW_3D"
    space = area.spaces.active
    space.region_3d.view_perspective = "CAMERA"
    space.shading.type = "RENDERED"
    space.overlay.show_overlays = False
    bpy.context.scene.render.film_transparent = False
    world = bpy.context.scene.world or bpy.data.worlds.new("фон")
    bpy.context.scene.world = world
    world.color = (0.03, 0.07, 0.19)
    region = next(r for r in area.regions if r.type == "WINDOW")
    with bpy.context.temp_override(window=win, area=area, region=region):
        bpy.ops.view3d.view_center_camera()
        if not win.screen.is_animation_playing:
            bpy.ops.screen.animation_play()


bpy.app.timers.register(show, first_interval=1.5)
