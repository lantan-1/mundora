//! Procedural test meshes (icosphere / UV sphere / cube / grid plane).
//! These exist so tests and the demo need no external assets.

use crate::Mesh;
use std::collections::HashMap;

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

/// Subdivided icosahedron projected onto a sphere.
/// Triangle count is `20 * 4^subdivisions` (subdiv 4 = 5120, subdiv 5 = 20480).
pub fn icosphere(radius: f32, subdivisions: u32) -> Mesh {
    let t = (1.0 + 5.0f32.sqrt()) / 2.0;
    let mut vertices: Vec<[f32; 3]> = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ]
    .iter()
    .map(|v| {
        let n = normalize(*v);
        [n[0] * radius, n[1] * radius, n[2] * radius]
    })
    .collect();

    let mut triangles: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    for _ in 0..subdivisions {
        let mut midpoint_cache: HashMap<(u32, u32), u32> = HashMap::new();
        let mut next: Vec<[u32; 3]> = Vec::with_capacity(triangles.len() * 4);
        for tri in &triangles {
            let mut mid = [0u32; 3];
            for e in 0..3 {
                let a = tri[e];
                let b = tri[(e + 1) % 3];
                let key = if a < b { (a, b) } else { (b, a) };
                mid[e] = *midpoint_cache.entry(key).or_insert_with(|| {
                    let pa = vertices[a as usize];
                    let pb = vertices[b as usize];
                    let n = normalize([
                        (pa[0] + pb[0]) * 0.5,
                        (pa[1] + pb[1]) * 0.5,
                        (pa[2] + pb[2]) * 0.5,
                    ]);
                    vertices.push([n[0] * radius, n[1] * radius, n[2] * radius]);
                    (vertices.len() - 1) as u32
                });
            }
            let [a, b, c] = *tri;
            let [ab, bc, ca] = mid;
            next.push([a, ab, ca]);
            next.push([b, bc, ab]);
            next.push([c, ca, bc]);
            next.push([ab, bc, ca]);
        }
        triangles = next;
    }

    Mesh {
        vertices,
        triangles,
    }
}

/// Latitude/longitude sphere. Poles are duplicated per sector (standard UV layout).
pub fn uv_sphere(radius: f32, stacks: u32, sectors: u32) -> Mesh {
    let mut vertices = Vec::new();
    for i in 0..=stacks {
        let phi = std::f32::consts::PI * i as f32 / stacks as f32;
        for j in 0..=sectors {
            let theta = 2.0 * std::f32::consts::PI * j as f32 / sectors as f32;
            vertices.push([
                radius * phi.sin() * theta.cos(),
                radius * phi.cos(),
                radius * phi.sin() * theta.sin(),
            ]);
        }
    }
    let stride = sectors + 1;
    let mut triangles = Vec::new();
    for i in 0..stacks {
        for j in 0..sectors {
            let a = i * stride + j;
            let b = a + stride;
            triangles.push([a, b, a + 1]);
            triangles.push([a + 1, b, b + 1]);
        }
    }
    Mesh {
        vertices,
        triangles,
    }
}

/// Axis-aligned cube with 8 shared vertices, 12 triangles, centered at origin.
pub fn cube(size: f32) -> Mesh {
    let h = size * 0.5;
    let vertices = vec![
        [-h, -h, -h],
        [h, -h, -h],
        [h, h, -h],
        [-h, h, -h],
        [-h, -h, h],
        [h, -h, h],
        [h, h, h],
        [-h, h, h],
    ];
    let triangles = vec![
        [0, 2, 1],
        [0, 3, 2], // -z
        [4, 5, 6],
        [4, 6, 7], // +z
        [0, 1, 5],
        [0, 5, 4], // -y
        [3, 7, 6],
        [3, 6, 2], // +y
        [0, 4, 7],
        [0, 7, 3], // -x
        [1, 2, 6],
        [1, 6, 5], // +x
    ];
    Mesh {
        vertices,
        triangles,
    }
}

/// Flat grid in the XZ plane (`cells` x `cells` quads, open boundary).
/// Useful for exercising boundary locking on a non-closed mesh.
pub fn grid_plane(size: f32, cells: u32) -> Mesh {
    let mut vertices = Vec::new();
    for iz in 0..=cells {
        for ix in 0..=cells {
            vertices.push([
                size * (ix as f32 / cells as f32 - 0.5),
                0.0,
                size * (iz as f32 / cells as f32 - 0.5),
            ]);
        }
    }
    let stride = cells + 1;
    let mut triangles = Vec::new();
    for iz in 0..cells {
        for ix in 0..cells {
            let a = iz * stride + ix;
            let b = a + stride;
            triangles.push([a, b, a + 1]);
            triangles.push([a + 1, b, b + 1]);
        }
    }
    Mesh {
        vertices,
        triangles,
    }
}
