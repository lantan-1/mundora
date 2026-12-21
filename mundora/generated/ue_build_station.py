# 由 LuluForge compile_spec.py 生成，勿手改。源规格见 spec/。
# 在 UE5 编辑器 Python 环境执行（Python Editor Script Plugin）。
import unreal

sub = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)

def spawn(cls, label, pos_m, yaw_deg=0.0, scale=None):
    loc = unreal.Vector(pos_m[0] * 100, pos_m[1] * 100, pos_m[2] * 100)
    rot = unreal.Rotator(0.0, yaw_deg, 0.0)
    actor = sub.spawn_actor_from_class(cls, loc, rot)
    actor.set_actor_label(label)
    if scale:
        actor.set_actor_scale3d(unreal.Vector(*scale))
    return actor

def spawn_mesh(label, mesh_path, pos_m, scale):
    actor = spawn(unreal.StaticMeshActor, label, pos_m, scale=scale)
    mesh = unreal.load_asset(mesh_path)
    if mesh:
        actor.static_mesh_component.set_static_mesh(mesh)
    else:
        unreal.log_warning(f"[LuluForge] 网格缺失，先用空 Actor 占位: {mesh_path}")
    return actor


# 关卡: 城际快线车站（垂直切片灰盒）

spawn_mesh('platform_floor', '/Game/Meshes/SM_PlatformFloor', [0, 0, -0.1], [60, 12, 0.2])  # static_mesh
spawn_mesh('track_bed', '/Game/Meshes/SM_TrackBed', [0, 9, -1.2], [60, 6, 0.2])  # static_mesh
spawn_mesh('platform_edge_wall', '/Game/Meshes/SM_Wall', [0, -6, 2], [60, 0.4, 4])  # static_mesh
spawn_mesh('screen_door_01', '/Game/Meshes/SM_ScreenDoor', [-4, 5.6, 1.1], [2, 0.15, 2.2])  # interactable
spawn_mesh('screen_door_02', '/Game/Meshes/SM_ScreenDoor', [4, 5.6, 1.1], [2, 0.15, 2.2])  # interactable
spawn_mesh('train_01', '/Game/Meshes/SM_Train8Car', [-80, 9, 0], [1, 1, 1])  # vehicle
spawn_mesh('sign_board_01', '/Game/Meshes/SM_SignBoard', [0, 0, 3.2], [8, 0.2, 1])  # static_mesh

_sun = spawn(unreal.DirectionalLight, 'sun_main', [0, 0, 50])
_sun.light_component.set_intensity(3.0)
_pt = spawn(unreal.PointLight, 'platform_fill_01', [-15, 0, 4.5])
_pt.light_component.set_intensity(800)
_pt = spawn(unreal.PointLight, 'platform_fill_02', [15, 0, 4.5])
_pt.light_component.set_intensity(800)

spawn(unreal.PlayerStart, 'PlayerStart', [-18, 0, 0], yaw_deg=0)

# NPC/任务/交互为数据驱动配置，M2 由 C++ 套件库读取规格注入，此处仅留清单：
# npc passenger_a archetype=commuter patrol=[[-10, 3, 0], [-4, 4.5, 0], [-4, 3, 0]]
# npc passenger_b archetype=commuter patrol=[[12, 2, 0], [4, 4.5, 0], [4, 2, 0]]
# npc staff_a archetype=station_staff patrol=[[0, -3, 0], [0, 4, 0]]
# quest reach_platform depends_on=[] objective={'kind': 'reach_zone', 'zone': [0, 0, 0], 'radius': 20}
# quest wait_train depends_on=['reach_platform'] objective={'kind': 'vehicle_arrived', 'vehicle_ref': 'train_01'}
# quest board_train depends_on=['wait_train'] objective={'kind': 'enter_vehicle', 'vehicle_ref': 'train_01'}

unreal.log('[LuluForge] 关卡生成完成')
