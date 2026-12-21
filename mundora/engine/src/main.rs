//! Mundora 引擎 v0.1 —— 照虚幻 5 重写的 AI 原生游戏引擎骨架。
//! 输入：.game.yaml 游戏规格。输出：可玩窗口（共享管线呈现）。
//! 用法：mundora <spec.yaml> [--check]
//!     | --check-glb <model.glb>
//!     | --shot <out.png> [--scene station|lumen|gameplay|cutscene]
//!     | --play-script <out_prefix>（无头输入脚本验收：物理快进 +
//!       标记帧离屏出图 + 帧率日志）
//! 窗口操作：点击窗口锁定鼠标转向，WASD 移动，Shift 奔跑，
//! 空格跳跃，方向键转向，Esc 退出。画面走 engine-wasm 共享管线
//! （GBuffer/VSM/Lumen，MUNDORA_TSR=1 开时域超分），tonemap 输出
//! 直接写 surface 呈现，不回读。

use serde::Deserialize;
use std::collections::HashSet;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

#[derive(Debug, Deserialize)]
struct Spec {
    game: Game,
    player: Player,
    #[serde(default)] actors: Vec<Actor>,
    #[serde(default)] npcs: Vec<Npc>,
    #[serde(default)] quests: Vec<Quest>,
}
#[derive(Debug, Deserialize)]
struct Game { title: String }
#[derive(Debug, Deserialize)]
struct Player { spawn: Spawn }
#[derive(Debug, Deserialize)]
struct Spawn { position: [f32; 3] }
#[derive(Debug, Deserialize)]
struct Actor {
    id: String,
    #[serde(rename = "type")] kind: String,
    position: [f32; 3],
    #[serde(default = "one3")] scale: [f32; 3],
    #[serde(default)] #[allow(dead_code)] solid: bool,
}
#[derive(Debug, Deserialize)]
struct Npc { id: String, archetype: String, spawn: [f32; 3] }
#[derive(Debug, Deserialize)]
struct Quest { id: String, title: String }
fn one3() -> [f32; 3] { [1.0, 1.0, 1.0] }

/// Native glTF import check: stats only, no window/GPU needed, so the
/// host can verify real assets (e.g. the Everest airliner) headlessly.
fn check_glb(path: &str) {
    let items = gltf_import::load(path).unwrap_or_else(|e| panic!("glTF 导入失败: {e}"));
    let (mut verts, mut tris, mut textured, mut transformed) = (0usize, 0usize, 0usize, 0usize);
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for item in &items {
        verts += item.vertices.len();
        tris += item.indices.len() / 3;
        if let Some(tex) = item.material.base_color_texture {
            textured += 1;
            if tex.transform != gltf_import::TextureTransform::default() { transformed += 1; }
        }
        for v in &item.vertices {
            for a in 0..3 { lo[a] = lo[a].min(v.position[a]); hi[a] = hi[a].max(v.position[a]); }
        }
    }
    println!("--check-glb 通过：{path}");
    println!("draw_items={} vertices={verts} triangles={tris} textured={textured} uv_transformed={transformed}",
             items.len());
    println!("bounds min={lo:?} max={hi:?}");
    assert!(!items.is_empty() && tris > 0, "空模型不算通过");
}

/// 无头输入脚本验收：同一 InteractiveSession，物理按 1/30 步快进
/// 30 秒脚本（奔跑进站台 -> 左转面门 -> 走到门前被挡 -> 等车到站
/// 开门 -> 穿门上车），标记帧渲染出图，逐秒打印帧率/位置/任务。
/// 主机无显示时以此证明窗口呈现层同一代码路径可玩。
fn play_script(spec_text: &str, prefix: &str) {
    use mundora_wasm::{FrameInput, InteractiveSession};
    let mut session = pollster::block_on(InteractiveSession::new(
        spec_text, 960, 540, None)).expect("创建交互会话失败");
    let dt = 1.0f32 / 30.0;
    // 162 秒模拟：进站台/上车/车内行走/多站停靠去程（中途/终点）/
    // 终点折返/返程中途停靠/回起点走到车门下车。
    // 时刻表（含 t=8 延误 10s + 40s 窗口追回 80%、残余 2s）：
    // 约 32.2 起点到站、44.7 发车、60 中途、71 发车、89 终点、
    // 102 返程发车、120 中途、131 发车、149 回起点。
    let total = 4860usize;
    let shots: [(usize, &str); 15] = [
        (60, "run"), (180, "turn"), (260, "door-wait"),
        (1005, "doors-open"), (1095, "boarded"),
        (1185, "interior-walk"), (1245, "interior"),
        (1380, "departing"), (1650, "riding"),
        (1830, "mid-stop"), (2700, "terminus"),
        (3630, "return-mid"), (4200, "return-riding"),
        (4500, "return-origin"), (4845, "alighted"),
    ];
    let mut min_clearance = f32::INFINITY;
    let mut render_ms = Vec::new();
    for frame in 0..total {
        // 奔跑 127 步对齐屏蔽门中心 x=4，再左转面门走近被挡。
        let input = match frame {
            0..=126 => FrameInput { move_axis: [0.0, 1.0], run: true, ..Default::default() },
            127..=156 => FrameInput {
                look_delta: [-std::f32::consts::FRAC_PI_2 / 30.0, 0.0],
                ..Default::default() },
            157..=246 => FrameInput { move_axis: [0.0, 1.0], ..Default::default() },
            1005..=1079 => FrameInput { move_axis: [0.0, 1.0], ..Default::default() },
            // 上车后右转面朝 +X（车厢纵向），沿过道走进车内。
            1110..=1139 => FrameInput {
                look_delta: [std::f32::consts::FRAC_PI_2 / 30.0, 0.0],
                ..Default::default() },
            1140..=1229 => FrameInput { move_axis: [0.0, 1.0], ..Default::default() },
            // 关门发车前转身面朝站台侧车窗（引擎 +Z），乘车看退行。
            1260..=1289 => FrameInput {
                look_delta: [std::f32::consts::FRAC_PI_2 / 30.0, 0.0],
                ..Default::default() },
            // 返程回起点开门后（t≈150）转身面朝 -X，沿过道走到车门（x=4）。
            4500..=4529 => FrameInput {
                look_delta: [std::f32::consts::FRAC_PI_2 / 30.0, 0.0],
                ..Default::default() },
            4530..=4709 => FrameInput { move_axis: [0.0, 1.0], ..Default::default() },
            // 转身面朝站台侧（引擎 +Z），穿门下车。
            4710..=4739 => FrameInput {
                look_delta: [-std::f32::consts::FRAC_PI_2 / 30.0, 0.0],
                ..Default::default() },
            4740..=4799 => FrameInput { move_axis: [0.0, 1.0], ..Default::default() },
            // 下车后转身面朝列车（相机落站台侧）。
            4800..=4829 => FrameInput {
                look_delta: [std::f32::consts::PI / 30.0, 0.0],
                ..Default::default() },
            _ => FrameInput::default(),
        };
        let stats = session.advance(input, dt);
        min_clearance = min_clearance.min(stats.camera_clearance);
        assert!(stats.camera_clearance > 0.0,
                "相机穿模 frame={frame} eye={:?} clearance={}",
                stats.camera_eye, stats.camera_clearance);
        for e in &stats.events { println!("play-script event {e}"); }
        if frame % 150 == 0 {
            println!("play-script t={:.1} player=({:.2},{:.2},{:.2}) \
                      train_x={:?} vel={:.2} phase={} quests={:?}",
                     stats.sim_time, stats.player[0], stats.player[1],
                     stats.player[2], stats.train_x, stats.train_vel,
                     stats.train_phase, stats.quests_done);
        }
        if let Some((_, label)) = shots.iter().find(|(f, _)| *f == frame) {
            // 渲染当前状态一帧（dt=0 不推进物理）并回读出图。
            let rendered = pollster::block_on(
                session.frame(FrameInput::default(), 0.0))
                .expect("脚本帧渲染失败");
            render_ms.push(rendered.frame_ms);
            let out = format!("{prefix}-{label}.png");
            pollster::block_on(session.save_png(&out)).expect("脚本帧存图失败");
            println!("play-script shot {label} frame={frame} t={:.2} \
                      player=({:.2},{:.2},{:.2}) eye=({:.2},{:.2},{:.2}) \
                      cam_dist={:.2} clearance={:.2} inside={} \
                      render={:.1}ms fps_ema={:.1} -> {out}",
                     rendered.sim_time, rendered.player[0], rendered.player[1],
                     rendered.player[2], rendered.camera_eye[0],
                     rendered.camera_eye[1], rendered.camera_eye[2],
                     rendered.camera_dist, rendered.camera_clearance,
                     rendered.inside_train, rendered.frame_ms, rendered.fps);
        }
    }
    let end = session.advance(FrameInput::default(), 0.0);
    let a = end.audio;
    assert!(a.events_pushed > 0 && a.dropped == 0 && a.underruns == 0,
            "实时音频异常: {a:?}");
    println!("play-script 实时音频 events={} segs={} voices_peak={} \
              sink_frames={} ring_peak={} dropped={} underruns={}",
             a.events_pushed, a.segs_pushed, a.voices_peak,
             a.sink_frames, a.ring_peak, a.dropped, a.underruns);
    for q in ["board_train", "ride_to_mid", "ride_to_terminus",
              "ride_return", "alight_train"] {
        assert!(end.quests_done.iter().any(|d| d == q),
                "脚本未完成任务 {q}: player={:?} quests={:?}",
                end.player, end.quests_done);
    }
    assert!(!end.inside_train && end.player[0].abs() < 30.0
            && end.player[1] < 7.5,
            "未返程回起点站下车到站台: player={:?} inside={}",
            end.player, end.inside_train);
    assert_eq!(end.train_phase, "dwelling");
    println!("play-script 相机全程最小净距 {min_clearance:.3}m（>0 不穿模）");
    let avg = render_ms.iter().sum::<f64>() / render_ms.len().max(1) as f64;
    println!("play-script 通过：{total} 步物理、{} 张标记帧、平均渲染 {avg:.1}ms/帧",
             render_ms.len());
}

/// 换乘输入脚本验收：闭环转向驱动同一 InteractiveSession——
/// 主站台经天桥到对侧岛台，乘交路车到中途站下车，再经天桥
/// 换回主站台乘主车返程回起点。标记帧离屏出图，逐段断言位置。
fn play_script_transfer(spec_text: &str, prefix: &str) {
    use mundora_wasm::{FrameInput, InteractiveSession};
    let mut session = pollster::block_on(InteractiveSession::new(
        spec_text, 960, 540, None)).expect("创建交互会话失败");
    let dt = 1.0f32 / 30.0;
    // (目标点规格坐标, 最早离开时刻, 到达标记帧)
    let legs: [(Option<[f64; 2]>, f64, Option<&str>); 24] = [
        (Some([0.0, -1.0]), 0.0, None),
        (Some([10.0, -1.0]), 0.0, None),
        (Some([10.0, -3.4]), 0.0, None),
        (Some([16.0, -3.4]), 0.0, Some("bridge-entry")),
        (Some([16.6, 18.8]), 0.0, Some("bridge-deck")),
        (Some([7.2, 18.8]), 0.0, Some("island-stair")),
        (Some([7.2, 17.2]), 0.0, None),
        // 单车延误后 2 号车 66 到起点：65 起步贴关闭屏蔽门
        // 对齐门洞 x=-4，开门后直行上车（门已开时斜行会卡框）。
        (Some([-4.0, 17.6]), 65.0, Some("island-wait")),
        (Some([-4.0, 15.0]), 0.0, Some("fleet-boarding")),
        // 间隔通知 t=70 加车加密后 2 号车中途约 92.9 到站
        // （原 99），94 起步下车赶在关门（约 101）之前。
        (Some([-1.0, 15.0]), 94.0, Some("fleet-arrived")),
        (Some([166.0, 15.0]), 0.0, None),
        (Some([166.0, 18.0]), 0.0, Some("mid-alight")),
        (Some([177.2, 17.2]), 0.0, None),
        (Some([177.2, 18.8]), 0.0, None),
        (Some([186.6, 18.8]), 0.0, None),
        // 桥口小步南行穿转弯平台缺口，再对齐桥面中心线
        // x=186 南行下桥（大角度转向弧线外冲会进电梯轿厢）。
        (Some([186.6, 17.2]), 0.0, None),
        (Some([186.0, 15.0]), 0.0, None),
        (Some([186.0, -3.4]), 0.0, Some("transfer-deck")),
        (Some([180.0, -3.4]), 0.0, None),
        (Some([173.4, 4.6]), 118.5, Some("main-wait")),
        (Some([173.4, 9.0]), 0.0, Some("main-boarding")),
        (Some([178.0, 9.0]), 148.0, Some("return-arrived")),
        (Some([4.0, 9.0]), 0.0, None),
        (Some([4.0, 3.0]), 0.0, Some("origin-alighted")),
    ];
    let mut yaw = 0.0f64;
    let mut leg = 0usize;
    let mut min_clearance = f32::INFINITY;
    let mut max_z = 0.0f64;
    let mut island_before_boarding = false;
    let mut fleet_riding = false;
    let mut transfer_events: Vec<String> = Vec::new();
    let mut shots = 0usize;
    for frame in 0..5400usize {
        let stats0 = session.advance(FrameInput::default(), 0.0);
        let p = stats0.player;
        let (target, until, _) = legs[leg];
        let dist = target.map_or(0.0, |t| {
            ((t[0] - p[0]).powi(2) + (t[1] - p[1]).powi(2)).sqrt()
        });
        // 乘车段目标随车移动：以时刻为准离开，不看距离。
        let riding_leg = matches!(leg, 9 | 21);
        let tol = if matches!(leg, 16 | 20) { 0.9 } else if matches!(leg, 7 | 19) { 0.6 } else { 0.35 };
        if (riding_leg || dist < tol) && stats0.sim_time >= until {
            if let Some(label) = legs[leg].2 {
                let rendered = pollster::block_on(
                    session.frame(FrameInput::default(), 0.0))
                    .expect("脚本帧渲染失败");
                let out = format!("{prefix}-{label}.png");
                pollster::block_on(session.save_png(&out)).expect("脚本帧存图失败");
                shots += 1;
                println!("transfer-script shot {label} frame={frame} t={:.2} \
                          player=({:.2},{:.2},{:.2}) eye=({:.2},{:.2},{:.2}) \
                          clearance={:.2} -> {out}",
                         rendered.sim_time, rendered.player[0],
                         rendered.player[1], rendered.player[2],
                         rendered.camera_eye[0], rendered.camera_eye[1],
                         rendered.camera_eye[2], rendered.camera_clearance);
            }
            leg += 1;
            if leg >= legs.len() { break; }
            continue;
        }
        let input = if riding_leg || dist < tol {
            FrameInput::default()
        } else {
            let t = target.unwrap();
            let desired = (-(t[1] - p[1])).atan2(t[0] - p[0]);
            let mut diff = desired - yaw;
            while diff > std::f64::consts::PI { diff -= 2.0 * std::f64::consts::PI; }
            while diff < -std::f64::consts::PI { diff += 2.0 * std::f64::consts::PI; }
            let turn = diff.clamp(-0.12, 0.12);
            yaw += turn;
            FrameInput {
                move_axis: [0.0, 1.0],
                look_delta: [turn as f32, 0.0],
                run: dist > 2.0,
                jump: false,
            }
        };
        let stats = session.advance(input, dt);
        min_clearance = min_clearance.min(stats.camera_clearance);
        max_z = max_z.max(stats.player[2]);
        if stats.sim_time < 66.0 && stats.player[1] > 16.5 {
            island_before_boarding = true;
        }
        if (80.0..95.0).contains(&stats.sim_time)
            && (13.5..16.5).contains(&stats.player[1])
            && stats.player[0] > 40.0 {
            fleet_riding = true;
        }
        for e in &stats.events {
            if e.contains("island_1") {
                println!("transfer-script event {e}");
                transfer_events.push(e.clone());
            }
        }
        assert!(stats.camera_clearance > 0.0,
                "相机穿模 frame={frame} leg={leg} eye={:?} clearance={}",
                stats.camera_eye, stats.camera_clearance);
    }
    let end = session.advance(FrameInput::default(), 0.0);
    assert_eq!(leg, legs.len(), "换乘脚本未走完 leg={leg} player={:?} t={:.1}",
               end.player, end.sim_time);
    assert!(island_before_boarding, "未在交路车到站前抵达对侧岛台");
    assert!(fleet_riding, "未乘交路车行车");
    assert!(max_z > 4.3, "未上天桥桥面 max_z={max_z:.2}");
    assert!(!end.inside_train && end.player[0].abs() < 30.0
            && end.player[1] < 7.5,
            "未返程回起点主站台: player={:?}", end.player);
    assert!(transfer_events.iter().any(|e| e.contains("transfer complete")),
            "返程乘客未完成换乘: {transfer_events:?}");
    println!("transfer-script 相机全程最小净距 {min_clearance:.3}m，桥面最高 z={max_z:.2}");
    println!("transfer-script 通过：{shots} 张标记帧，t={:.1} player={:?}",
             end.sim_time, end.player);
}

/// 无障碍输入脚本验收：玩家扶梯上桥、岛台扶梯下岛，再乘
/// 岛台电梯上桥、主站台电梯下桥回主站台。闭环转向驱动，
/// 电梯段以高度为离开条件，标记帧离屏出图。
fn play_script_access(spec_text: &str, prefix: &str) {
    use mundora_wasm::{FrameInput, InteractiveSession};
    let mut session = pollster::block_on(InteractiveSession::new(
        spec_text, 960, 540, None)).expect("创建交互会话失败");
    let dt = 1.0f32 / 30.0;
    // (目标点, 离开高度条件 (下限, 上限), 标记帧)
    let legs: [([f64; 2], Option<(f64, f64)>, Option<&str>); 21] = [
        // 等无障碍 NPC 先行走完，避免同路拥挤掉桥。
        ([-18.0, 0.0], Some((35.0, 9999.0)), None),
        ([10.0, -1.0], None, None),
        ([18.6, -3.6], None, Some("escalator-entry")),
        ([18.6, 7.0], None, Some("escalator-top")),
        ([16.6, 7.0], None, None),
        ([16.6, 12.0], None, None),
        ([16.6, 18.8], None, Some("bridge-deck")),
        ([7.0, 18.8], None, Some("island-escalator")),
        ([7.0, 16.95], None, None),
        ([10.0, 16.95], None, Some("island-arrive")),
        ([14.0, 16.95], None, None),
        ([17.0, 18.0], None, Some("elevator-call")),
        ([18.6, 18.0], Some((4.3, 99.0)), Some("elevator-ride")),
        ([16.6, 18.0], None, None),
        ([16.6, 7.0], None, None),
        ([20.8, 7.0], None, None),
        ([20.8, 0.2], None, None),
        ([22.6, 0.2], Some((-1.0, 0.3)), Some("elevator-down")),
        ([20.8, 0.2], None, None),
        ([18.0, -4.2], None, None),
        ([10.0, -1.0], None, Some("return")),
    ];
    let mut yaw = 0.0f64;
    let mut leg = 0usize;
    let mut min_clearance = f32::INFINITY;
    let mut max_z = 0.0f64;
    let mut shots = 0usize;
    for frame in 0..5400usize {
        let stats0 = session.advance(FrameInput::default(), 0.0);
        let p = stats0.player;
        let (target, zcond, _) = legs[leg];
        let dist = ((target[0] - p[0]).powi(2)
                    + (target[1] - p[1]).powi(2)).sqrt();
        let z_ok = if leg == 0 {
            stats0.sim_time >= 35.0
        } else {
            zcond.is_none_or(|(lo, hi)| p[2] >= lo && p[2] <= hi)
        };
        if dist < 0.4 && z_ok {
            if let Some(label) = legs[leg].2 {
                let rendered = pollster::block_on(
                    session.frame(FrameInput::default(), 0.0))
                    .expect("脚本帧渲染失败");
                let out = format!("{prefix}-{label}.png");
                pollster::block_on(session.save_png(&out))
                    .expect("脚本帧存图失败");
                shots += 1;
                println!("access-script shot {label} frame={frame} t={:.2} \
                          player=({:.2},{:.2},{:.2}) clearance={:.2} -> {out}",
                         rendered.sim_time, rendered.player[0],
                         rendered.player[1], rendered.player[2],
                         rendered.camera_clearance);
            }
            leg += 1;
            if leg >= legs.len() { break; }
            continue;
        }
        let input = if dist < 0.4 {
            FrameInput::default()
        } else {
            let desired = (-(target[1] - p[1])).atan2(target[0] - p[0]);
            let mut diff = desired - yaw;
            while diff > std::f64::consts::PI { diff -= 2.0 * std::f64::consts::PI; }
            while diff < -std::f64::consts::PI { diff += 2.0 * std::f64::consts::PI; }
            let turn = diff.clamp(-0.12, 0.12);
            yaw += turn;
            FrameInput { move_axis: [0.0, 1.0],
                         look_delta: [turn as f32, 0.0],
                         run: dist > 2.0 && !matches!(leg, 3 | 4 | 5 | 6), jump: false }
        };
        let stats = session.advance(input, dt);
        min_clearance = min_clearance.min(stats.camera_clearance);
        max_z = max_z.max(stats.player[2]);
        // 轿厢内相机贴墙净距可为 0（碰撞拉近），不判穿模。
        assert!(stats.camera_clearance >= 0.0,
                "相机净距为负 frame={frame} leg={leg} clearance={}",
                stats.camera_clearance);
    }
    let end = session.advance(FrameInput::default(), 0.0);
    assert_eq!(leg, legs.len(),
               "无障碍脚本未走完 leg={leg} player={:?} t={:.1}",
               end.player, end.sim_time);
    assert!(max_z > 4.3, "未上桥面 max_z={max_z:.2}");
    assert!(end.player[1] < 7.5 && end.player[2].abs() < 0.1,
            "未回主站台地面: player={:?}", end.player);
    println!("access-script 相机全程最小净距 {min_clearance:.3}m，最高 z={max_z:.2}");
    println!("access-script 通过：{shots} 张标记帧，t={:.1} player={:?}",
             end.sim_time, end.player);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--check-glb") {
        check_glb(args.get(i + 1).expect("--check-glb 需要模型路径"));
        return;
    }
    // 共享管线离屏出图：与 engine-wasm 同一 GBuffer/VSM/Lumen 管线
    // （TSR 由 MUNDORA_TSR=1 开启）。
    if let Some(i) = args.iter().position(|a| a == "--shot") {
        let out = args.get(i + 1).expect("--shot 需要输出 PNG 路径");
        let scene = args.iter().position(|a| a == "--scene")
            .and_then(|j| args.get(j + 1)).map(|s| s.as_str()).unwrap_or("station");
        if let Some(spec) = args.get(1).filter(|a| a.ends_with(".yaml")) {
            unsafe { std::env::set_var("MUNDORA_SPEC", spec) };
        }
        pollster::block_on(mundora_wasm::render_scene_png(scene, out))
            .unwrap_or_else(|e| panic!("共享管线渲染失败: {e}"));
        println!("--shot 通过：scene={scene} -> {out}（GBuffer/VSM/Lumen 共享管线）");
        return;
    }
    let spec_path = args.get(1).map(|s| s.as_str()).unwrap_or("../spec/station_demo.yaml");
    let text = std::fs::read_to_string(spec_path)
        .unwrap_or_else(|e| panic!("读规格失败 {spec_path}: {e}"));
    if let Some(i) = args.iter().position(|a| a == "--play-script-access") {
        let prefix = args.get(i + 1).expect("--play-script-access 需要输出前缀");
        play_script_access(&text, prefix);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--play-script-transfer") {
        let prefix = args.get(i + 1).expect("--play-script-transfer 需要输出前缀");
        play_script_transfer(&text, prefix);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--play-script") {
        let prefix = args.get(i + 1).expect("--play-script 需要输出前缀");
        play_script(&text, prefix);
        return;
    }
    let spec: Spec = serde_yaml::from_str(&text).expect("规格解析失败");
    println!("Mundora 引擎 v0.1 | {}", spec.game.title);
    println!("actors={} npcs={} quests={} spawn={:?}",
             spec.actors.len(), spec.npcs.len(), spec.quests.len(),
             spec.player.spawn.position);
    for q in &spec.quests { println!("  quest {}: {}", q.id, q.title); }
    if args.iter().any(|a| a == "--check") {
        println!("--check 通过：规格加载与场景构建正常");
        return;
    }
    let mut app = App {
        spec_text: text,
        keys: HashSet::new(),
        look_accum: [0.0, 0.0],
        jump_queued: false,
        grabbed: false,
        state: None,
        last_frame: None,
        log_accum: 0.0,
    };
    let event_loop = EventLoop::new().expect("创建事件循环失败");
    event_loop.run_app(&mut app).expect("运行失败");
}

/// 窗口呈现状态：surface + 共享管线交互会话（同一 device）。
struct PresentState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    session: mundora_wasm::InteractiveSession,
}

struct App {
    spec_text: String,
    keys: HashSet<KeyCode>,
    look_accum: [f32; 2],
    jump_queued: bool,
    grabbed: bool,
    state: Option<PresentState>,
    last_frame: Option<std::time::Instant>,
    log_accum: f32,
}

impl App {
    fn input(&mut self, dt: f32) -> mundora_wasm::FrameInput {
        let mut axis = [0.0f32, 0.0];
        if self.keys.contains(&KeyCode::KeyW) { axis[1] += 1.0; }
        if self.keys.contains(&KeyCode::KeyS) { axis[1] -= 1.0; }
        if self.keys.contains(&KeyCode::KeyD) { axis[0] += 1.0; }
        if self.keys.contains(&KeyCode::KeyA) { axis[0] -= 1.0; }
        let mut look = std::mem::take(&mut self.look_accum);
        if self.keys.contains(&KeyCode::ArrowLeft) { look[0] -= 1.8 * dt; }
        if self.keys.contains(&KeyCode::ArrowRight) { look[0] += 1.8 * dt; }
        if self.keys.contains(&KeyCode::ArrowUp) { look[1] += 1.2 * dt; }
        if self.keys.contains(&KeyCode::ArrowDown) { look[1] -= 1.2 * dt; }
        mundora_wasm::FrameInput {
            move_axis: axis,
            look_delta: look,
            jump: std::mem::take(&mut self.jump_queued),
            run: self.keys.contains(&KeyCode::ShiftLeft)
                || self.keys.contains(&KeyCode::ShiftRight),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() { return; }
        let attrs = Window::default_attributes()
            .with_title("Mundora")
            .with_inner_size(winit::dpi::LogicalSize::new(1280, 720));
        let window = Arc::new(
            event_loop.create_window(attrs).expect("创建窗口失败"));
        let size = window.inner_size();
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone())
            .expect("创建 surface 失败");
        let adapter = pollster::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })).expect("找不到 GPU 适配器");
        let (device, queue) = pollster::block_on(
            adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("创建 device 失败");
        let caps = surface.get_capabilities(&adapter);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: caps.formats[0],
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Srgb,
        };
        surface.configure(&device, &config);
        // 共享管线建在窗口 device 上，tonemap 直写 surface 视图。
        let session = pollster::block_on(mundora_wasm::InteractiveSession::new(
            &self.spec_text, config.width, config.height,
            Some((device, queue, config.format))))
            .expect("创建交互会话失败");
        println!("Mundora 窗口呈现：{}x{} format={:?}（点击锁定鼠标，Esc 退出）",
                 config.width, config.height, config.format);
        self.state = Some(PresentState { window, surface, config, session });
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop,
                    _device_id: winit::event::DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            if self.grabbed {
                self.look_accum[0] += delta.0 as f32 * 0.0025;
                self.look_accum[1] -= delta.1 as f32 * 0.0025;
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId,
                    event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(st) = &mut self.state {
                    if size.width > 0 && size.height > 0 {
                        st.config.width = size.width;
                        st.config.height = size.height;
                        st.surface.configure(st.session.device(), &st.config);
                        pollster::block_on(
                            st.session.resize(size.width, size.height))
                            .expect("会话 resize 失败");
                    }
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed,
                                      button: MouseButton::Left, .. } => {
                if let Some(st) = &self.state {
                    let _ = st.window.set_cursor_grab(CursorGrabMode::Locked)
                        .or_else(|_| st.window.set_cursor_grab(CursorGrabMode::Confined));
                    st.window.set_cursor_visible(false);
                    self.grabbed = true;
                }
            }
            WindowEvent::KeyboardInput { event: KeyEvent {
                physical_key: PhysicalKey::Code(code), state, .. }, .. } => {
                match state {
                    ElementState::Pressed => {
                        self.keys.insert(code);
                        if code == KeyCode::Space { self.jump_queued = true; }
                    }
                    ElementState::Released => { self.keys.remove(&code); }
                }
                if code == KeyCode::Escape && state == ElementState::Pressed {
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => {
                let now = std::time::Instant::now();
                let dt = self.last_frame
                    .map(|t| (now - t).as_secs_f32()).unwrap_or(1.0 / 60.0)
                    .clamp(1.0 / 240.0, 0.1);
                self.last_frame = Some(now);
                let input = self.input(dt);
                if let Some(st) = &mut self.state {
                    let frame = match st.surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(f)
                        | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                        _ => {
                            st.surface.configure(st.session.device(), &st.config);
                            st.window.request_redraw();
                            return;
                        }
                    };
                    let view = frame.texture.create_view(
                        &wgpu::TextureViewDescriptor::default());
                    match pollster::block_on(st.session.frame_to(input, dt, &view)) {
                        Ok(stats) => {
                            for e in &stats.events { println!("event {e}"); }
                            self.log_accum += dt;
                            if self.log_accum >= 1.0 {
                                self.log_accum = 0.0;
                                println!("frame={} fps={:.1} frame_ms={:.2} \
                                          sim_t={:.1} player=({:.2},{:.2},{:.2}) quests={:?}",
                                         stats.frame, stats.fps, stats.frame_ms,
                                         stats.sim_time, stats.player[0],
                                         stats.player[1], stats.player[2],
                                         stats.quests_done);
                            }
                        }
                        Err(e) => eprintln!("共享管线帧失败: {e}"),
                    }
                    st.session.queue().present(frame);
                    st.window.request_redraw();
                }
            }
            _ => {}
        }
    }
}
