#!/usr/bin/env python3
"""冻结测试外部生成器：只产出规格 YAML，不碰引擎内核。
便利店与药店共用同一布局函数，改造 = 改参数表（招牌/货品/分区/任务文案）。
店铺置于 x=200：引擎 build_scene 无条件在原点叠加硬编码车站装饰，
偏移是规格层唯一避开办法（缺口清单 G1）。
"""
import sys, yaml

OX = 200.0  # 店铺中心 x（避开原点车站装饰）

def actor(aid, typ, x, y, z, sx, sy, sz, solid=True, tris=12, **kw):
    a = dict(id=aid, type=typ, mesh=f"/Game/Meshes/SM_{aid}",
             position=[OX + x, y, z], scale=[sx, sy, sz],
             triangles=tris, solid=solid)
    a.update(kw)
    return a

def build(cfg):
    A = []
    # 地面/屋顶/墙（front y=-5 留 2.4m 门洞）
    A.append(actor("platform_floor", "static_mesh", 0, 0, -0.1, 16, 12, 0.2))
    A.append(actor("roof_slab", "static_mesh", 0, 0, 3.6, 15, 11, 0.3, solid=False))
    A.append(actor("wall_back", "static_mesh", 0, 5, 1.7, 14, 0.3, 3.4))
    A.append(actor("wall_left", "static_mesh", -7, 0, 1.7, 0.3, 10, 3.4))
    A.append(actor("wall_right", "static_mesh", 7, 0, 1.7, 0.3, 10, 3.4))
    A.append(actor("wall_front_l", "static_mesh", -4.1, -5, 1.7, 5.8, 0.3, 3.4))
    A.append(actor("wall_front_r", "static_mesh", 4.1, -5, 1.7, 5.8, 0.3, 3.4))
    A.append(actor("wall_front_top", "static_mesh", 0, -5, 3.0, 2.4, 0.3, 1.2, solid=False))
    # 自动门：两扇感应门面板（interactable slide_open 为规格唯一门动作；
    # 引擎只在列车停靠时滑开屏蔽门，无列车永不滑，故 solid=False 保通行，
    # 门动画缺口见报告 G2）
    for i, dx in enumerate((-0.6, 0.6)):
        A.append(actor(f"auto_door_{i}", "interactable", dx, -5, 1.2,
                       1.2, 0.08, 2.4, solid=False, tris=24,
                       interaction=dict(action="slide_open", trigger="proximity",
                                        quest_ref="enter_store")))
    # 招牌（id 含 sign 是规格层唯一自发光通道，颜色硬编码深蓝，G3）
    A.append(actor("sign_storefront", "prop", 0, -5.3, 3.1, 6, 0.15, 0.9, solid=False))
    A.append(actor("sign_emergency_exit", "prop", 0, -4.8, 2.7, 1.2, 0.1, 0.35, solid=False))
    # 货架三排 + 商品（小盒阵列；颜色/材质规格不可指定，G3）
    goods = cfg["goods"]  # 每排货品名
    for r, ry in enumerate((-1.5, 0.8, 3.1)):
        # 背板+立柱（整盒货架会吞掉商品，首轮截图实证）
        A.append(actor(f"shelf_{r}_frame", "static_mesh", -2.5, ry + 0.28, 0.9, 7, 0.08, 1.8))
        A.append(actor(f"shelf_{r}_post_l", "static_mesh", -5.95, ry, 0.9, 0.1, 0.6, 1.8))
        A.append(actor(f"shelf_{r}_post_r", "static_mesh", 0.95, ry, 0.9, 0.1, 0.6, 1.8))
        for lvl, lz in enumerate((0.45, 0.95, 1.45)):
            A.append(actor(f"shelf_{r}_board_{lvl}", "prop", -2.5, ry, lz,
                           7, 0.7, 0.05, solid=False))
            for k in range(10):
                A.append(actor(f"goods_{goods[r]}_{lvl}_{k}", "prop",
                               -5.6 + k * 0.68, ry, lz + 0.18,
                               0.4, 0.4, 0.32, solid=False))
    # 冰柜/冷藏柜（右墙一排，玻璃门用 interactable 青色近似）
    A.append(actor(cfg["cold_id"], "static_mesh", 6.2, 1.5, 1.0, 1.0, 6, 2.0))
    for k in range(4):
        A.append(actor(f"cold_door_{k}", "interactable", 5.65, -0.4 + k * 1.3, 1.0,
                       0.08, 1.1, 1.7, solid=False, tris=24,
                       interaction=dict(action="open", trigger="proximity")))
    # 收银台 + 收银机 + 购物篮堆
    A.append(actor("checkout_counter", "static_mesh", 4.2, -3.6, 0.55, 3.2, 0.9, 1.1))
    A.append(actor("checkout_register", "prop", 4.8, -3.6, 1.3, 0.6, 0.5, 0.45, solid=False))
    A.append(actor("sign_checkout", "prop", 4.2, -3.6, 2.4, 2.0, 0.1, 0.5, solid=False))
    A.append(actor("basket_stack", "prop", 1.8, -4.2, 0.4, 0.6, 0.6, 0.8))
    # 照明灯管（sign 自发光近似）+ 应急灯（停电场景靠 cutscene 公告表达，G4）
    for i, ly in enumerate((-3, 0, 3)):
        A.append(actor(f"sign_ceiling_light_{i}", "prop", 0, ly, 3.4,
                       8, 0.4, 0.08, solid=False))
    A.append(actor("sign_emergency_lamp", "prop", -6.7, 4.7, 2.9, 0.5, 0.15, 0.3, solid=False))
    A.append(actor("sign_emergency_lamp_2", "prop", 6.7, -4.7, 2.9, 0.5, 0.15, 0.3, solid=False))
    if cfg.get("extra"):
        A += cfg["extra"]()

    quests = [
        dict(id="enter_store", title=cfg["q_enter"], depends_on=[],
             objective=dict(kind="reach_zone", zone=[OX, -3.5, 0], radius=1.6)),
        dict(id="shop_goods", title=cfg["q_shop"], depends_on=["enter_store"],
             objective=dict(kind="reach_zone", zone=[OX - 2.5, -0.35, 0], radius=1.4)),
        dict(id="checkout", title=cfg["q_checkout"], depends_on=["shop_goods"],
             objective=dict(kind="reach_zone", zone=[OX + 4.2, -2.4, 0], radius=1.3)),
        dict(id="leave_store", title=cfg["q_leave"], depends_on=["checkout"],
             objective=dict(kind="reach_zone", zone=[OX, -8.5, 0], radius=1.8)),
    ]
    return dict(
        spec_version="0.1",
        game=dict(title=cfg["title"], genre="third_person", target_fps=60),
        budget=dict(max_triangles=3000000, max_draw_calls=1500, max_dynamic_lights=24),
        player=dict(spawn=dict(position=[OX, -9, 0], yaw_deg=90),
                    controller="third_person_default"),
        actors=A,
        # lights 规格可写且校验，但引擎 Spec 结构不解析 lights（G4）
        lights=[dict(id="store_main", type="point", position=[OX, 0, 3.2],
                     intensity=900, dynamic=True),
                dict(id="emergency_light", type="point", position=[OX - 6.5, 4.5, 2.9],
                     intensity=120, dynamic=True)],
        npcs=[dict(id="customer_a", archetype="commuter", spawn=[OX - 4, -2.6, 0],
                   patrol=[[OX - 4, -2.6, 0], [OX - 4, 2.0, 0], [OX + 2, 2.0, 0]]),
              dict(id="customer_b", archetype="commuter", spawn=[OX + 3, 3.8, 0],
                   patrol=[[OX + 3, 3.8, 0], [OX + 3, -1.5, 0]]),
              dict(id="clerk", archetype="station_staff", spawn=[OX + 4.2, -4.4, 0],
                   patrol=[[OX + 4.2, -4.4, 0], [OX + 5.2, -4.4, 0]])],
        quests=quests,
        cutscene=dict(
            duration=30,
            camera=[dict(time=0, position=[OX, -13, 3.2], look_at=[OX, -4, 1.2], fov_deg=65),
                    dict(time=10, position=[OX - 5.5, -3.5, 2.4], look_at=[OX + 2, 1, 1.0], fov_deg=60),
                    dict(time=20, position=[OX + 5.5, 3.5, 2.6], look_at=[OX - 3, -2, 1.0], fov_deg=60),
                    dict(time=30, position=[OX, -10, 2.2], look_at=[OX, -5, 1.4], fov_deg=62)],
            events=[dict(time=2, kind="announcement", text=cfg["ann_welcome"]),
                    dict(time=14, kind="announcement", text=cfg["ann_power"]),
                    dict(time=22, kind="announcement", text=cfg["ann_checkout"])]),
    )

CONVENIENCE = dict(
    title="深夜便利店（冻结测试）", goods=["snack", "drink", "daily"],
    cold_id="freezer_row",
    q_enter="走进便利店", q_shop="到货架前选购商品",
    q_checkout="到收银台结账", q_leave="离开便利店",
    ann_welcome="欢迎光临，深夜便利店",
    ann_power="停电了，应急灯已亮起，请不要慌张",
    ann_checkout="请到收银台结账")

def pharmacy_extra():
    # 药店改造增量：处方柜台隔断、药品阴凉柜、血压测量角
    return [actor("rx_counter_glass", "interactable", -5.5, 4.2, 1.4, 2.6, 0.08, 1.6,
                  solid=False, tris=24,
                  interaction=dict(action="open", trigger="proximity")),
            actor("bp_station", "prop", 6.3, -4.2, 0.55, 0.9, 0.7, 1.1),
            actor("sign_rx", "prop", -5.5, 4.6, 2.6, 2.2, 0.1, 0.6, solid=False)]

PHARMACY = dict(
    title="深夜药店（便利店改造）", goods=["otc", "vitamin", "care"],
    cold_id="medicine_fridge",
    q_enter="走进药店", q_shop="到药品货架前选药",
    q_checkout="到收银台结账取药", q_leave="离开药店",
    ann_welcome="欢迎光临，深夜药店，执业药师在岗",
    ann_power="停电了，应急灯已亮起，冷藏药品请勿开柜",
    ann_checkout="请到收银台结账，处方药请出示处方",
    extra=pharmacy_extra)

if __name__ == "__main__":
    for name, cfg in (("convenience_store", CONVENIENCE), ("pharmacy", PHARMACY)):
        spec = build(cfg)
        path = f"spec/{name}.yaml"
        with open(path, "w", encoding="utf-8") as f:
            yaml.safe_dump(spec, f, allow_unicode=True, sort_keys=False)
        print(path, "actors=", len(spec["actors"]))
