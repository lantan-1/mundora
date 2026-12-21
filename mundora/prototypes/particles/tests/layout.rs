use particles::{Particle, Update};
use std::mem::{align_of, offset_of, size_of};

#[test]
fn storage_stride_offsets_and_little_endian_round_trip() {
    assert_eq!((size_of::<Particle>(), align_of::<Particle>()), (64, 16));
    assert_eq!(offset_of!(Particle, position), 0);
    assert_eq!(offset_of!(Particle, age), 12);
    assert_eq!(offset_of!(Particle, velocity), 16);
    assert_eq!(offset_of!(Particle, lifetime), 28);
    assert_eq!(offset_of!(Particle, color), 32);
    assert_eq!(offset_of!(Particle, size), 48);
    assert_eq!(offset_of!(Particle, phase), 52);
    assert_eq!(offset_of!(Particle, reserved), 56);

    let p = Particle {
        position: [0., 1., 2.],
        age: 3.,
        velocity: [4., 5., 6.],
        lifetime: 7.,
        color: [8., 9., 10., 11.],
        size: 12.,
        phase: 13.,
        reserved: [14., 15.],
    };
    let bytes = p.to_le_bytes();
    for (i, word) in bytes.chunks_exact(4).enumerate() {
        assert_eq!(word, (i as f32).to_le_bytes());
    }
    assert_eq!(Particle::from_le_bytes(&bytes), p);
    assert!(!Particle::from_le_bytes(&[0; 64]).alive());
}

#[test]
fn uniform_offsets_and_color_array_stride() {
    assert_eq!((size_of::<Update>(), align_of::<Update>()), (96, 16));
    assert_eq!(offset_of!(Update, gravity), 0);
    assert_eq!(offset_of!(Update, drag), 12);
    assert_eq!(offset_of!(Update, turbulence), 16);
    assert_eq!(offset_of!(Update, frequency), 20);
    assert_eq!(offset_of!(Update, ground_y), 24);
    assert_eq!(offset_of!(Update, restitution), 28);
    assert_eq!(offset_of!(Update, sizes), 32);
    assert_eq!(offset_of!(Update, dt), 44);
    assert_eq!(offset_of!(Update, colors), 48);

    let params = Update {
        gravity: [0., 1., 2.],
        drag: 3.,
        turbulence: 4.,
        frequency: 5.,
        ground_y: 6.,
        restitution: 7.,
        sizes: [8., 9., 10.],
        dt: 11.,
        colors: [[12., 13., 14., 15.], [16., 17., 18., 19.], [20., 21., 22., 23.]],
    };
    for (i, word) in params.to_le_bytes().chunks_exact(4).enumerate() {
        assert_eq!(word, (i as f32).to_le_bytes());
    }
}
