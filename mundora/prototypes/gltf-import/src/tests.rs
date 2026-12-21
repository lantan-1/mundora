use super::*;

const TRIANGLE: &str = r#"{
    "asset":{"version":"2.0"},
    "buffers":[{"byteLength":42}],
    "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":6}],
    "accessors":[
        {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
        {"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}
    ],
    "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],
    "nodes":[{"mesh":0}],"scenes":[{"nodes":[0]}],"scene":0
}"#;

fn triangle() -> Vec<u8> {
    let positions = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.];
    let mut bytes: Vec<_> = positions.into_iter().flat_map(f32::to_le_bytes).collect();
    bytes.extend([0u16, 1, 2].into_iter().flat_map(u16::to_le_bytes));
    bytes
}

fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut bytes = b"glTF\x02\0\0\0\0\0\0\0".to_vec();
    for (tag, data, padding) in [(b"JSON", json.as_bytes(), b' '), (b"BIN\0", bin, 0)] {
        let len = data.len().next_multiple_of(4);
        bytes.extend((len as u32).to_le_bytes());
        bytes.extend(tag);
        bytes.extend(data);
        bytes.resize(bytes.len() + len - data.len(), padding);
    }
    let size = bytes.len() as u32;
    bytes[8..12].copy_from_slice(&size.to_le_bytes());
    bytes
}

fn near(actual: [f32; 3], expected: [f32; 3]) {
    for (a, b) in actual.into_iter().zip(expected) {
        assert!((a - b).abs() < 1e-5, "{actual:?} != {expected:?}");
    }
}

#[test]
fn minimal_glb_u16_and_bin_padding() {
    let items = from_bytes(&glb(TRIANGLE, &triangle())).unwrap();
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item.indices, [0, 1, 2]);
    assert_eq!(item.vertices.len(), 3);
    assert_eq!(item.vertices[1].position, [1., 0., 0.]);
    assert_eq!(item.vertices[2].position, [0., 1., 0.]);
    assert_eq!(item.vertices[0].normal, None);
    assert_eq!(item.vertices[0].texcoord_0, None);
}

#[test]
fn default_material_with_and_without_material_index() {
    let doc = TRIANGLE.replace(
        r#""indices":1"#,
        r#""indices":1},{"attributes":{"POSITION":0},"material":0"#,
    ).replace(r#""meshes":"#, r#""materials":[{"pbrMetallicRoughness":{}}],"meshes":"#);
    let items = from_bytes(&glb(&doc, &triangle())).unwrap();
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(item.indices, [0, 1, 2]);
        assert_eq!(item.material.base_color_factor, [1.; 4]);
        assert_eq!(item.material.metallic, 1.);
        assert_eq!(item.material.roughness, 1.);
        assert_eq!(item.material.base_color_texture, None);
    }
}

#[test]
fn select_scene_compose_trs_and_column_major_matrix() {
    let doc = TRIANGLE.split_once(r#""nodes":"#).unwrap().0.to_owned() + r#"
        "nodes":[
            {"translation":[10,3,0],"rotation":[0,0,0.70710678,0.70710678],
             "scale":[2,3,4],"children":[1]},
            {"matrix":[1,0,0,0,0,1,0,0,0,0,1,0,1,2,3,1],"mesh":0},
            {"mesh":0},{"translation":[0,0,-5],"mesh":0}
        ],"scenes":[{"nodes":[2]},{"nodes":[0,3]}],"scene":1}"#;
    let items = from_bytes(&glb(&doc, &triangle())).unwrap();
    assert_eq!(items.len(), 2);
    near(items[0].vertices[0].position, [4., 5., 12.]);
    near(items[0].vertices[1].position, [4., 7., 12.]);
    near(items[0].vertices[2].position, [1., 5., 12.]);
    near(items[1].vertices[0].position, [0., 0., -5.]);
}

#[test]
fn interleaved_attributes_mirror_normal_matrix_and_pbr() {
    let doc = r#"{
        "asset":{"version":"2.0"},
        "buffers":[{"byteLength":100}],
        "bufferViews":[{"buffer":0,"byteOffset":4,"byteLength":96,"byteStride":32}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"},
            {"bufferView":0,"byteOffset":12,"componentType":5126,"count":3,"type":"VEC3"},
            {"bufferView":0,"byteOffset":24,"componentType":5126,"count":3,"type":"VEC2"}
        ],
        "meshes":[{"primitives":[
            {"attributes":{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2},"material":0}
        ]}],
        "nodes":[{"scale":[-2,1,3],"mesh":0}],
        "textures":[{"source":0},{"source":0}],"images":[{"uri":"albedo.png"}],
        "materials":[{"pbrMetallicRoughness":{
            "baseColorFactor":[0.1,0.2,0.3,0.4],"metallicFactor":2e-1,
            "roughnessFactor":0.7,"baseColorTexture":{"index":1}
        }}]
    }"#;
    let mut bytes = vec![0; 4];
    let n = std::f32::consts::FRAC_1_SQRT_2;
    for [x, y, z, u, v] in [[0.,0.,0.,0.,0.], [0.,0.,1.,1.,0.], [1.,-1.,0.,0.,1.]] {
        bytes.extend([x, y, z, n, n, 0., u, v].into_iter().flat_map(f32::to_le_bytes));
    }
    let item = from_bytes(&glb(doc, &bytes)).unwrap().remove(0);
    assert_eq!(item.indices, [0, 2, 1]);
    assert_eq!(item.vertices[2].position, [-2., -1., 0.]);
    assert_eq!(item.vertices[2].texcoord_0, Some([0., 1.]));
    near(item.vertices[1].normal.unwrap(), [-0.4472136, 0.8944272, 0.]);
    assert_eq!(item.material.base_color_factor, [0.1, 0.2, 0.3, 0.4]);
    assert_eq!(item.material.metallic, 0.2);
    assert_eq!(item.material.roughness, 0.7);
    assert_eq!(item.material.base_color_texture, Some(TextureRef { index: 1, tex_coord: 0, transform: TextureTransform::default() }));
}

#[test]
fn embedded_base64_u32() {
    let doc = TRIANGLE.replace(r#""byteLength":42"#,
        r#""byteLength":48,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAAAAAAAAIAAAABAAAA""#)
        .replace(r#""byteLength":6"#, r#""byteLength":12"#)
        .replace("5123", "5125");
    let items = from_bytes(doc.as_bytes()).unwrap();
    assert_eq!(items[0].indices, [0, 2, 1]);
    assert_eq!(items[0].vertices[1].position, [1., 0., 0.]);
}

#[test]
fn external_file_and_second_inline_buffer() {
    let doc = TRIANGLE.replace(r#"{"byteLength":42}"#, r#"
        {"byteLength":36,"uri":"tri%20pos.bin"},
        {"byteLength":6,"uri":"data:application/gltf-buffer;base64,AAABAAIA"}"#)
        .replace(r#""buffer":0,"byteOffset":36"#, r#""buffer":1"#);
    assert!(from_bytes(doc.as_bytes()).is_err());
    let dir = std::env::temp_dir().join(format!("gltf-import-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("tri.gltf");
    fs::write(&path, doc).unwrap();
    fs::write(dir.join("tri pos.bin"), &triangle()[..36]).unwrap();
    let result = load(path);
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(result.unwrap(), from_bytes(&glb(TRIANGLE, &triangle())).unwrap());
}

#[test]
fn rejects_truncated_glb_and_bad_chunks() {
    let bytes = glb(TRIANGLE, &triangle());
    for len in 0..bytes.len() {
        assert!(from_bytes(&bytes[..len]).is_err(), "prefix length {len}");
    }
    for (offset, word) in [(4, 1), (12, u32::MAX), (12, 3), (16, 0)] {
        let mut bad = bytes.clone();
        bad[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
        assert!(from_bytes(&bad).is_err());
    }
    assert!(from_bytes(&glb(TRIANGLE, &triangle()[..40])).is_err());
}

#[test]
fn rejects_bad_offsets_counts_and_out_of_range_index() {
    for (old, new) in [
        (r#""byteLength":36"#, r#""byteLength":35"#),
        (r#""byteOffset":36"#, r#""byteOffset":4294967295"#),
        (r#""count":3"#, r#""count":4294967295"#),
        (r#""bufferView":0"#, r#""bufferView":0,"byteOffset":4"#),
        ("5126", "5123"),
        ("5123", "5121"),
        (r#""indices":1"#, r#""mode":5,"indices":1"#),
    ] {
        assert!(from_bytes(&glb(&TRIANGLE.replace(old, new), &triangle())).is_err(), "{new}");
    }
    let mut bad = triangle();
    bad[40] = 3;
    assert!(from_bytes(&glb(TRIANGLE, &bad)).is_err());
    bad[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    bad[40] = 2;
    assert!(from_bytes(&glb(TRIANGLE, &bad)).is_err());
}

#[test]
fn rejects_cycles_and_invalid_node_transforms() {
    for node in [
        r#"{"children":[0]}"#,
        r#"{"children":[1]}"#,
        r#"{"rotation":[0,0,0,0]}"#,
        r#"{"translation":[0,0,0],"matrix":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]}"#,
    ] {
        let doc = TRIANGLE.replace(r#"{"mesh":0}"#, node);
        assert!(from_bytes(&glb(&doc, &triangle())).is_err());
    }
    let cycle = br#"{"asset":{"version":"2.0"},"nodes":[{"children":[1]},{"children":[0]}]}"#;
    assert!(from_bytes(cycle).is_err());
}

#[test]
fn json_strings_numbers_and_depth_limit() {
    let j = json::parse(br#"{"name":"\u7ad9\n\ud83d\ude82","v":-1.2e+2}"#).unwrap();
    assert_eq!(j.field("name").unwrap().string().unwrap(), "站\n🚂");
    assert_eq!(j.field("v").unwrap().float().unwrap(), -120.);
    for bad in [r#""\ud800""#, r#""\udfff""#, "1.", "-01", "3e", "[1,]", "null false"] {
        assert!(json::parse(bad.as_bytes()).is_err(), "{bad}");
    }
    assert!(json::parse(&[b'['; 200]).is_err());
}

#[test]
fn base64_padding_and_errors() {
    let doc = |s: &str| format!(
        r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":1,"uri":"data:;base64,{s}"}}]}}"#
    );
    for good in ["AA==", "AQI=", "+/8="] {
        assert!(from_bytes(doc(good).as_bytes()).is_ok());
    }
    for bad in ["", "A", "A===", "AA?=", "A=Q=", "AB=="] {
        assert!(from_bytes(doc(bad).as_bytes()).is_err());
    }
}

#[test]
fn u32_index_above_u16_range_survives_flattening() {
    let count = 65_537;
    let mut bin = vec![0; count * 12];
    bin[..36].copy_from_slice(&triangle()[..36]);
    bin[(count - 1) * 12..].copy_from_slice(&triangle()[24..36]);
    let offset = bin.len();
    bin.extend([0u32, 1, 65_536].into_iter().flat_map(u32::to_le_bytes));
    let doc = TRIANGLE
        .replace(r#""byteLength":42"#, &format!(r#""byteLength":{}"#, bin.len()))
        .replace(r#""byteLength":36"#, &format!(r#""byteLength":{offset}"#))
        .replace(r#""byteOffset":36"#, &format!(r#""byteOffset":{offset}"#))
        .replace(r#""byteLength":6"#, r#""byteLength":12"#)
        .replacen(r#""count":3"#, &format!(r#""count":{count}"#), 1)
        .replace("5123", "5125");
    let items = from_bytes(&glb(&doc, &bin)).unwrap();
    assert_eq!(items[0].indices, [0, 1, 65_536]);
    assert_eq!(items[0].vertices[65_536].position, [0., 1., 0.]);
}

#[test]
fn khr_texture_transform_parsed_and_other_required_extensions_rejected() {
    let doc = TRIANGLE
        .replace(r#""asset":{"version":"2.0"}"#,
            r#""asset":{"version":"2.0"},"extensionsUsed":["KHR_texture_transform"],"extensionsRequired":["KHR_texture_transform"]"#)
        .replace(r#""indices":1"#, r#""indices":1,"material":0"#)
        .replace(r#""meshes":"#, r#""textures":[{"source":0}],"images":[{"uri":"a.png"}],
            "materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0,"extensions":
                {"KHR_texture_transform":{"offset":[0.25,0.5],"rotation":1.5707963,"scale":[2,0.5]}}}}}],
            "meshes":"#);
    let item = from_bytes(&glb(&doc, &triangle())).unwrap().remove(0);
    let tex = item.material.base_color_texture.unwrap();
    assert_eq!(tex.transform.offset, [0.25, 0.5]);
    assert_eq!(tex.transform.scale, [2., 0.5]);
    // offset + R(90deg) * (scale * [1,1]) = [0.25-0.5, 0.5+2]
    let uv = tex.transform.apply([1., 1.]);
    assert!((uv[0] + 0.25).abs() < 1e-5 && (uv[1] - 2.5).abs() < 1e-5, "{uv:?}");
    let bad = doc.replace("KHR_texture_transform\"]", "KHR_draco_mesh_compression\"]");
    assert!(from_bytes(&glb(&bad, &triangle())).is_err());
    let slot = doc.replace(r#""pbrMetallicRoughness":{"baseColorTexture""#,
        r#""normalTexture":{"index":0,"extensions":{"KHR_texture_transform":{"scale":[3,3]}}},"emissiveFactor":[0.1,0.2,0.3],"pbrMetallicRoughness":{"baseColorTexture""#);
    let item = from_bytes(&glb(&slot, &triangle())).unwrap().remove(0);
    assert_eq!(item.material.normal_texture.unwrap().transform.scale, [3., 3.]);
    assert_eq!(item.material.emissive_factor, [0.1, 0.2, 0.3]);
}

// --- Skinning: JOINTS_0/WEIGHTS_0/skins/inverseBindMatrices ---

/// Two-joint skinned triangle. `joints`/`weights` payloads and their
/// accessor JSON are supplied by the caller to cover component types.
fn skinned_glb(joints: &[u8], joints_acc: &str, weights: &[u8], weights_acc: &str,
               ibm_count: usize) -> Vec<u8> {
    let mut bin: Vec<u8> = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.]
        .into_iter().flat_map(f32::to_le_bytes).collect(); // 36B positions
    let joints_off = bin.len();
    bin.extend(joints);
    while bin.len() % 4 != 0 { bin.push(0); }
    let weights_off = bin.len();
    bin.extend(weights);
    while bin.len() % 4 != 0 { bin.push(0); }
    let ibm_off = bin.len();
    for i in 0..ibm_count {
        // Column-major translation (0,-i,0): elements 12..15.
        let mut m = [0f32; 16];
        m[0] = 1.; m[5] = 1.; m[10] = 1.; m[15] = 1.; m[13] = -(i as f32);
        bin.extend(m.into_iter().flat_map(f32::to_le_bytes));
    }
    let doc = format!(r#"{{
        "asset":{{"version":"2.0"}},
        "buffers":[{{"byteLength":{total}}}],
        "bufferViews":[
            {{"buffer":0,"byteLength":36}},
            {{"buffer":0,"byteOffset":{joints_off},"byteLength":{jlen}}},
            {{"buffer":0,"byteOffset":{weights_off},"byteLength":{wlen}}},
            {{"buffer":0,"byteOffset":{ibm_off},"byteLength":{ibmlen}}}],
        "accessors":[
            {{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}},
            {joints_acc}, {weights_acc},
            {{"bufferView":3,"componentType":5126,"count":{ibm_count},"type":"MAT4"}}],
        "meshes":[{{"primitives":[{{"attributes":
            {{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2}}}}]}}],
        "skins":[{{"name":"rig","joints":[0,1],"skeleton":0,"inverseBindMatrices":3}}],
        "nodes":[
            {{"name":"hip","translation":[0,1,0],"children":[1]}},
            {{"name":"knee","translation":[0,-1,0]}},
            {{"translation":[10,0,0],"mesh":0,"skin":0}}],
        "scenes":[{{"nodes":[0,2]}}],"scene":0
    }}"#, total = bin.len(), jlen = joints.len(), wlen = weights.len(),
        ibmlen = ibm_count * 64);
    glb(&doc, &bin)
}

fn float_weights() -> Vec<u8> {
    [1f32, 0., 0., 0., 0.25, 0.75, 0., 0., 0., 1., 0., 0.]
        .into_iter().flat_map(f32::to_le_bytes).collect()
}

#[test]
fn skinned_ubyte_joints_float_weights_and_ibm() {
    let joints = [0u8, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0];
    let bytes = skinned_glb(&joints,
        r#"{"bufferView":1,"componentType":5121,"count":3,"type":"VEC4"}"#,
        &float_weights(),
        r#"{"bufferView":2,"componentType":5126,"count":3,"type":"VEC4"}"#, 2);
    let scene = from_bytes_skinned(&bytes).unwrap();
    assert_eq!(scene.skins.len(), 1);
    let skin = &scene.skins[0];
    assert_eq!(skin.name.as_deref(), Some("rig"));
    assert_eq!(skin.joints, [0, 1]);
    assert_eq!(skin.skeleton, Some(0));
    assert_eq!(skin.inverse_bind_matrices.len(), 2);
    assert_eq!(skin.inverse_bind_matrices[1][13], -1.);
    assert_eq!(scene.nodes[1].parent, Some(0));
    assert_eq!(scene.nodes[0].children, [1]);
    assert_eq!(scene.nodes[2].skin, Some(0));
    let item = &scene.items[0];
    // Bind space: the mesh node's +10 x translation is NOT baked.
    assert_eq!(item.item.vertices[1].position, [1., 0., 0.]);
    let sk = item.skinning.as_ref().unwrap();
    assert_eq!(sk.skin, Some(0));
    assert_eq!(sk.joints, [[0; 8], [0, 1, 0, 0, 0, 0, 0, 0], [1, 0, 0, 0, 0, 0, 0, 0]]);
    assert_eq!(sk.weights[1], [0.25, 0.75, 0., 0., 0., 0., 0., 0.]);
    // Legacy API still works and returns the bind pose.
    assert_eq!(from_bytes(&bytes).unwrap()[0].vertices[1].position, [1., 0., 0.]);
}

#[test]
fn skinned_ushort_joints_normalized_ubyte_weights() {
    let joints: Vec<u8> = [0u16, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0]
        .into_iter().flat_map(u16::to_le_bytes).collect();
    let weights = [255u8, 0, 0, 0, 64, 191, 0, 0, 0, 255, 0, 0];
    let bytes = skinned_glb(&joints,
        r#"{"bufferView":1,"componentType":5123,"count":3,"type":"VEC4"}"#,
        &weights,
        r#"{"bufferView":2,"componentType":5121,"count":3,"type":"VEC4","normalized":true}"#, 2);
    let sk = from_bytes_skinned(&bytes).unwrap().items.remove(0).skinning.unwrap();
    assert_eq!(sk.joints[2], [1, 0, 0, 0, 0, 0, 0, 0]);
    assert!((sk.weights[1][0] - 64. / 255.).abs() < 1e-6);
    assert!((sk.weights[1].iter().sum::<f32>() - 1.).abs() < 1e-6);
}

#[test]
fn skinned_rejects_bad_skin_data() {
    let joints_acc = r#"{"bufferView":1,"componentType":5121,"count":3,"type":"VEC4"}"#;
    let weights_acc = r#"{"bufferView":2,"componentType":5126,"count":3,"type":"VEC4"}"#;
    let good_joints = [0u8, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0];
    // Joint index 2 outside the 2-joint skin.
    let mut bad = good_joints; bad[0] = 2;
    assert!(from_bytes_skinned(&skinned_glb(&bad, joints_acc, &float_weights(), weights_acc, 2)).is_err());
    // Zero-sum weights.
    assert!(from_bytes_skinned(&skinned_glb(&good_joints, joints_acc, &[0u8; 48], weights_acc, 2)).is_err());
    // IBM count != joint count.
    assert!(from_bytes_skinned(&skinned_glb(&good_joints, joints_acc, &float_weights(), weights_acc, 1)).is_err());
    // JOINTS_0 without WEIGHTS_0, and a skin joint node out of range.
    let bytes = skinned_glb(&good_joints, joints_acc, &float_weights(), weights_acc, 2);
    let text = String::from_utf8_lossy(&bytes).into_owned();
    assert!(text.contains("JOINTS_0")); // fixture sanity; JSON edits below rebuild via glb()
    let doc_joints_only = r#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":0}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":0}}]}]}"#;
    assert!(from_bytes(doc_joints_only.as_bytes()).is_err());
    let doc_bad_skin = r#"{"asset":{"version":"2.0"},"skins":[{"joints":[7]}],
        "nodes":[{"children":[]}]}"#;
    assert!(from_bytes_skinned(doc_bad_skin.as_bytes()).is_err());
    let doc_dup = r#"{"asset":{"version":"2.0"},"skins":[{"joints":[0,0]}],"nodes":[{}]}"#;
    assert!(from_bytes_skinned(doc_dup.as_bytes()).is_err());
}

#[test]
fn alpha_mode_and_cutoff_parsed() {
    let with_mat = |mat: &str| {
        TRIANGLE.replace(r#""indices":1"#, r#""indices":1,"material":0"#)
            .replace(r#""meshes":"#, &format!(r#""materials":[{mat}],"meshes":"#))
    };
    // 缺省 OPAQUE + cutoff 0.5。
    let item = from_bytes(&glb(&with_mat("{}"), &triangle())).unwrap().remove(0);
    assert_eq!(item.material.alpha_mode, AlphaMode::Opaque);
    assert_eq!(item.material.alpha_cutoff, 0.5);
    let item = from_bytes(&glb(&with_mat(
        r#"{"alphaMode":"MASK","alphaCutoff":0.25}"#), &triangle()))
        .unwrap().remove(0);
    assert_eq!(item.material.alpha_mode, AlphaMode::Mask);
    assert_eq!(item.material.alpha_cutoff, 0.25);
    let item = from_bytes(&glb(&with_mat(
        r#"{"alphaMode":"BLEND"}"#), &triangle())).unwrap().remove(0);
    assert_eq!(item.material.alpha_mode, AlphaMode::Blend);
    // 未知 mode / cutoff 越界报错，不静默当不透明。
    assert!(from_bytes(&glb(&with_mat(
        r#"{"alphaMode":"DITHER"}"#), &triangle())).is_err());
    assert!(from_bytes(&glb(&with_mat(
        r#"{"alphaMode":"MASK","alphaCutoff":1.5}"#), &triangle())).is_err());
}

#[test]
fn double_sided_parsed() {
    let with_mat = |mat: &str| {
        TRIANGLE.replace(r#""indices":1"#, r#""indices":1,"material":0"#)
            .replace(r#""meshes":"#, &format!(r#""materials":[{mat}],"meshes":"#))
    };
    // 缺省单面（glTF doubleSided 缺省 false）。
    let item = from_bytes(&glb(&with_mat("{}"), &triangle())).unwrap().remove(0);
    assert!(!item.material.double_sided);
    let item = from_bytes(&glb(&with_mat(
        r#"{"doubleSided":true}"#), &triangle())).unwrap().remove(0);
    assert!(item.material.double_sided);
    let item = from_bytes(&glb(&with_mat(
        r#"{"doubleSided":false,"alphaMode":"BLEND"}"#), &triangle()))
        .unwrap().remove(0);
    assert!(!item.material.double_sided);
    // 非布尔报错，不静默当单面。
    assert!(from_bytes(&glb(&with_mat(
        r#"{"doubleSided":"yes"}"#), &triangle())).is_err());
    assert!(from_bytes(&glb(&with_mat(
        r#"{"doubleSided":1}"#), &triangle())).is_err());
}

#[test]
fn skinned_joints1_eight_influences() {
    // 8 关节 skin，顶点 1 的影响横跨 JOINTS_0/1 两组；
    // 顶点 2 第二组全零权重（关节下标为填充值不校验）。
    let mut bin: Vec<u8> = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.]
        .into_iter().flat_map(f32::to_le_bytes).collect();
    let mut offs = Vec::new();
    let mut push = |bin: &mut Vec<u8>, bytes: &[u8]| {
        while bin.len() % 4 != 0 { bin.push(0); }
        offs.push((bin.len(), bytes.len()));
        bin.extend_from_slice(bytes);
    };
    push(&mut bin, &[0, 1, 2, 3, 0, 1, 2, 3, 4, 5, 6, 7]); // JOINTS_0
    let w0: Vec<u8> = [0.4f32, 0.3, 0.2, 0.1, 0.125, 0.125, 0.125, 0.125,
                       0.25, 0.25, 0.25, 0.25]
        .into_iter().flat_map(f32::to_le_bytes).collect();
    push(&mut bin, &w0); // WEIGHTS_0
    push(&mut bin, &[4, 5, 6, 7, 4, 5, 6, 7, 99, 99, 99, 99]); // JOINTS_1
    let w1: Vec<u8> = [0f32, 0., 0., 0., 0.125, 0.125, 0.125, 0.125,
                       0., 0., 0., 0.]
        .into_iter().flat_map(f32::to_le_bytes).collect();
    push(&mut bin, &w1); // WEIGHTS_1
    let views: Vec<String> = std::iter::once(r#"{"buffer":0,"byteLength":36}"#.to_string())
        .chain(offs.iter().map(|(o, l)|
            format!(r#"{{"buffer":0,"byteOffset":{o},"byteLength":{l}}}"#)))
        .collect();
    let doc = format!(r#"{{
        "asset":{{"version":"2.0"}},
        "buffers":[{{"byteLength":{total}}}],
        "bufferViews":[{}],
        "accessors":[
            {{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}},
            {{"bufferView":1,"componentType":5121,"count":3,"type":"VEC4"}},
            {{"bufferView":2,"componentType":5126,"count":3,"type":"VEC4"}},
            {{"bufferView":3,"componentType":5121,"count":3,"type":"VEC4"}},
            {{"bufferView":4,"componentType":5126,"count":3,"type":"VEC4"}}],
        "meshes":[{{"primitives":[{{"attributes":
            {{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2,
              "JOINTS_1":3,"WEIGHTS_1":4}}}}]}}],
        "skins":[{{"joints":[0,1,2,3,4,5,6,7]}}],
        "nodes":[{{}},{{}},{{}},{{}},{{}},{{}},{{}},{{}},
                 {{"mesh":0,"skin":0}}],
        "scenes":[{{"nodes":[8]}}],"scene":0
    }}"#, views.join(","), total = bin.len());
    let sk = from_bytes_skinned(&glb(&doc, &bin)).unwrap()
        .items.remove(0).skinning.unwrap();
    assert_eq!(sk.joints[1], [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(sk.weights[1], [0.125; 8]);
    assert!((sk.weights[0].iter().sum::<f32>() - 1.).abs() < 1e-6);
    // JOINTS_1 无 WEIGHTS_1 / JOINTS_2 报错，不静默丢影响。
    let lone = doc.replace(r#","WEIGHTS_1":4"#, "");
    assert!(from_bytes_skinned(&glb(&lone, &bin)).is_err());
    let two = doc.replace(r#""JOINTS_1":3"#, r#""JOINTS_2":3"#);
    assert!(from_bytes_skinned(&glb(&two, &bin)).is_err());
}
