pub const COMMON:&str=include_str!("../../art/shaders/common.glsl");
pub const WORLD:&str=include_str!("../../art/shaders/world.vert");
pub const SHADOW:&str=include_str!("../../art/shaders/shadow.frag");
pub const PIXEL:&str=include_str!("../../art/shaders/world.frag");
pub const SKY:&str=include_str!("../../art/shaders/sky.frag");
pub const FULL:&str=include_str!("../../art/shaders/full.vert");
pub const POST:&str=include_str!("../../art/shaders/post.frag");
pub const HUD_V:&str=include_str!("../../art/shaders/hud.vert");
pub const HUD_F:&str=include_str!("../../art/shaders/hud.frag");
pub fn make(es:bool)->[(String,String);5]{
 let header=if es{"#version 300 es\nprecision highp float;\nprecision highp int;\n"}else{"#version 330 core\n"};
 [(format!("{header}#define DEPTH_PASS\n{WORLD}"),format!("{header}{SHADOW}")),
 (format!("{header}{FULL}"),format!("{header}{COMMON}{SKY}")),
 (format!("{header}{WORLD}"),format!("{header}{COMMON}{PIXEL}")),
 (format!("{header}{FULL}"),format!("{header}{COMMON}{POST}")),
 (format!("{header}{HUD_V}"),format!("{header}{HUD_F}"))]
}
pub fn noise_bytes()->Vec<u8>{let mut t=Vec::with_capacity(256*256*4);for i in 0..256*256{let v=super::math::hash(i^0x5135da);t.extend([v as u8,(v>>8)as u8,(v>>16)as u8,255]);}t}

