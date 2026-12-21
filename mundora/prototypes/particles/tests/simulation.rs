use particles::{Emitter, Particle, Shape, Spawn, Update, depth_indices, station};

#[test]
fn rate_carries_fractions_and_adds_one_shot_bursts() {
    let spawn = Spawn { rate: 3., lifetime: [4.; 2], ..Spawn::default() };
    let mut emitter = Emitter::new(spawn, 7);
    let mut pool = [Particle::default(); 16];
    let params = Update { dt: 0.25, ..Update::default() };
    let counts = [2, 0, 1, 0].map(|burst| emitter.step(&mut pool, &params, burst));
    assert_eq!(counts, [2, 1, 2, 1]);
    assert_eq!(pool.iter().filter(|p| p.alive()).count(), 6);
}

#[test]
fn decimal_timestep_emits_one_per_step() {
    let spawn = Spawn { rate: 100., ..Spawn::default() };
    let mut emitter = Emitter::new(spawn, 1);
    let params = Update { dt: 0.01, ..Update::default() };
    let mut pool = [Particle::default(); 128];
    for _ in 0..100 {
        assert_eq!(emitter.step(&mut pool, &params, 0), 1);
    }
    emitter.spawn.rate = 0.;
    assert_eq!(emitter.step(&mut pool, &params, 0), 0);
}

#[test]
fn sixty_frames_keep_fractional_rate() {
    let mut emitter = Emitter::new(Spawn { rate: 17.5, ..Spawn::default() }, 1);
    let mut pool = [Particle::default(); 64];
    let mut count = 0;
    for frame in 1..=120 {
        count += emitter.step(&mut pool, &Update::default(), 0);
        if frame == 60 {
            assert_eq!(count, 17);
        }
    }
    assert_eq!(count, 35);
}

#[test]
fn zero_dt_allows_an_immediate_burst_but_no_motion() {
    let mut pool = [Particle::default(); 2];
    let mut emitter = Emitter::new(Spawn::default(), 0);
    let params = Update { dt: 0., ..Update::default() };
    assert_eq!(emitter.step(&mut pool, &params, 2), 2);
    let snapshot = pool;
    assert_eq!(emitter.step(&mut pool, &params, 0), 0);
    assert_eq!(pool, snapshot);
}

#[test]
fn saturated_pool_drops_overflow_and_reuses_expiring_slot() {
    let mut pool = [Particle::default(); 1];
    let mut emitter = Emitter::new(Spawn::default(), 0);
    let params = Update { dt: 0.5, ..Update::default() };
    assert_eq!(emitter.step(&mut pool, &params, u32::MAX), 1);
    assert_eq!(emitter.step(&mut pool, &params, 1), 0);
    assert_eq!(pool[0].age, 0.5);
    assert_eq!(emitter.step(&mut pool, &params, 0), 0);
    assert!(!pool[0].alive());
    assert_eq!(pool[0].age, pool[0].lifetime);
    assert_eq!(emitter.step(&mut pool, &params, 1), 1);
    emitter.step(&mut pool, &params, 0);
    emitter.spawn.origin = [1., 2., 3.];
    assert_eq!(emitter.step(&mut pool, &params, 1), 1);
    assert_eq!(pool[0].age, 0.);
    assert_eq!(pool[0].position, emitter.spawn.origin);
    assert_eq!(pool[0].velocity, [0.; 3]);
}

#[test]
fn color_and_size_interpolate_both_segments_and_clamp() {
    let params = Update {
        sizes: [0., 4., 2.],
        colors: [[2., 0., 0., 0.], [0., 1., 0., 1.], [0., 0., 1., 0.]],
        dt: 0.25,
        ..Update::default()
    };
    assert_eq!(params.sample(-1.), (params.colors[0], 0.));
    assert_eq!(params.sample(0.25), ([1., 0.5, 0., 0.5], 2.));
    assert_eq!(params.sample(0.5), (params.colors[1], 4.));
    assert_eq!(params.sample(0.75), ([0., 0.5, 0.5, 0.5], 3.));
    assert_eq!(params.sample(2.), (params.colors[2], 2.));
    let mut pool = [Particle::default()];
    Emitter::new(Spawn::default(), 0).emit(&mut pool, &params, 1);
    for i in 0..4 {
        assert_eq!((pool[0].color, pool[0].size), params.sample(i as f32 * 0.25));
        params.apply(&mut pool);
    }
    assert!(!pool[0].alive());
}

#[test]
fn gravity_drag_and_bounce_affect_only_incoming_normal_on_contact() {
    let params = Update {
        dt: 0.5,
        gravity: [0., -8., 0.],
        drag: 2.,
        ground_y: 1.,
        restitution: 0.5,
        ..Update::default()
    };
    let mut pool = [Particle {
        lifetime: 2.,
        position: [0., 1.5, 0.],
        velocity: [4., -2., -2.],
        ..Particle::default()
    }];
    params.apply(&mut pool);
    assert_eq!(pool[0].velocity, [2., 1.5, -1.]);
    assert_eq!(pool[0].position, [1., 1., -0.5]);
    pool[0].position[1] = 0.;
    pool[0].velocity[1] = 6.;
    params.apply(&mut pool);
    assert_eq!(pool[0].position[1], 1.);
    assert_eq!(pool[0].velocity[1], 1.);
}

#[test]
fn negative_noise_coordinates_use_floor_and_new_age() {
    let mut pool = [Particle {
        lifetime: 1.,
        position: [0., -0.625, 0.],
        ..Particle::default()
    }];
    let params = Update {
        dt: 0.125,
        turbulence: 2.,
        gravity: [0.; 3],
        ..Update::default()
    };
    params.apply(&mut pool);
    assert_eq!(pool[0].velocity[0], -0.25);
    assert_eq!(pool[0].position[0], -0.03125);
    assert!(pool[0].position[1] < 0.);
}

#[test]
fn seed_replays_spawning_motion_and_recycling() {
    fn replay(seed: u64) -> Vec<Particle> {
        let (mut spawn, update) = station::sparks();
        spawn.rate = 20.;
        let mut emitter = Emitter::new(spawn, seed);
        let mut pool = [Particle::default(); 32];
        let mut frames = Vec::new();
        for i in 0..180 {
            emitter.step(&mut pool, &update, if i % 60 == 0 { 12 } else { 0 });
            frames.extend_from_slice(&pool);
        }
        frames
    }
    assert_eq!(replay(0), replay(0));
    assert_ne!(replay(0), replay(1));
}

#[test]
fn spawn_samples_stay_in_volume_and_velocity_ranges() {
    for shape in [
        Shape::Point,
        Shape::Sphere { radius: 2. },
        Shape::Box { half_extents: [2., 3., 4.] },
        Shape::Cone { radius: 2., height: 4. },
    ] {
        let spawn = Spawn {
            shape,
            origin: [1., 2., 3.],
            lifetime: [1., 3.],
            velocity_min: [-1., 1., 0.],
            velocity_max: [1., 5., 0.],
            ..Spawn::default()
        };
        let mut pool = vec![Particle::default(); 1024];
        let mut emitter = Emitter::new(spawn, 42);
        assert_eq!(emitter.emit(&mut pool, &Update::default(), 1024), 1024);
        let mut sum_y = 0.;
        let mut sum_radius_sq = 0.;
        for p in pool {
            let [x, y, z] = std::array::from_fn(|i| p.position[i] - spawn.origin[i]);
            let r2 = x * x + y * y + z * z;
            sum_y += y;
            sum_radius_sq += r2;
            match shape {
                Shape::Point => assert_eq!(p.position, spawn.origin),
                Shape::Sphere { .. } => assert!(r2 <= 4.),
                Shape::Box { .. } => assert!(x.abs() <= 2. && y.abs() <= 3. && z.abs() <= 4.),
                Shape::Cone { .. } => assert!((0.0..=4.0).contains(&y) && x * x + z * z <= y * y / 4.),
            }
            assert!((1.0..=3.0).contains(&p.lifetime));
            assert!((-1.0..=1.0).contains(&p.velocity[0]));
            assert!((1.0..=5.0).contains(&p.velocity[1]));
            assert_eq!(p.velocity[2], 0.);
        }
        // E[h] = 3H/4 in the cone, E[r²] = 3R²/5 in the ball.
        match shape {
            Shape::Cone { .. } => assert!((sum_y / 1024. - 3.).abs() < 0.1),
            Shape::Sphere { .. } => assert!((sum_radius_sq / 1024. - 2.4).abs() < 0.12),
            _ => {}
        }
    }
}

#[test]
fn depth_uses_view_axis_skips_dead_and_breaks_ties_by_slot() {
    let mut pool = [[100., 0., -2.], [1., 0., -4.], [2., 0., -4.], [0., 0., -8.]]
        .map(|position| Particle { position, lifetime: 1., ..Particle::default() });
    pool[3].age = 1.;
    let order = depth_indices(&pool, [0., 0., 1.], [0., 0., -1.]);
    assert_eq!(order, [1, 2, 0]);
    assert_eq!(depth_indices(&pool, [0.; 3], [1., 0., 0.]), [0, 2, 1]);
}

#[test]
fn all_station_presets_run_for_ten_seconds() {
    for (spawn, params) in [station::steam(), station::sparks(), station::rain(), station::snow()] {
        let mut pool = vec![Particle::default(); 1200];
        let mut emitter = Emitter::new(spawn, 123);
        let mut count = 0;
        for frame in 0..600 {
            let burst = if frame == 0 && spawn.rate == 0. { 48 } else { 0 };
            count += emitter.step(&mut pool, &params, burst);
        }
        assert_eq!(count, (spawn.rate * 10.) as u32 + if spawn.rate == 0. { 48 } else { 0 });
        for p in pool {
            assert!(p.position.iter().all(|x| x.is_finite()));
            assert!(p.age <= p.lifetime);
            if params.restitution >= 0. {
                assert!(p.position[1] >= params.ground_y);
            }
        }
    }
}
