use animation::*;

fn motion(start: f32, end: f32) -> Clip {
    let translation = Track::new(
        vec![(0.0, [start; 3]), (2.0, [end; 3])],
        Interpolation::Linear,
    ).unwrap();
    let joint = JointTrack { translation: Some(translation), ..JointTrack::default() };
    Clip::new(2.0, Playback::Once, vec![joint]).unwrap()
}

fn edge(from: usize, to: usize, when: Condition, duration: f32) -> Transition {
    Transition { from, to, when, duration }
}

fn check(pose: Pose, expected: f32) {
    assert!((pose[0].translation[0] - expected).abs() < 1e-5, "{pose:?} vs {expected}");
}

#[test]
fn idle_walk_run_interpolates_only_adjacent_speed_samples() -> Result<()> {
    let idle = motion(0.0, 0.0);
    let walk = motion(10.0, 12.0);
    let run = motion(40.0, 44.0);
    let space = BlendSpace1D::new(vec![(0.0, &idle), (2.0, &walk), (6.0, &run)])?;
    let rest = [Trs::default()];
    for (speed, value) in [
        (-1.0, 0.0), (0.0, 0.0), (1.0, 5.5), (2.0, 11.0),
        (3.0, 18.75), (6.0, 42.0), (7.0, 42.0),
    ] {
        check(space.sample(&rest, 1.0, speed)?, value);
    }
    Ok(())
}

#[test]
fn bidirectional_speed_transitions_and_hysteresis() -> Result<()> {
    use Condition::*;
    let idle = motion(0.0, 0.0);
    let walk = motion(10.0, 10.0);
    let run = motion(30.0, 30.0);
    let states = vec![
        State { name: "idle", motion: Motion::Clip(&idle) },
        State { name: "walk", motion: Motion::Clip(&walk) },
        State { name: "run", motion: Motion::Clip(&run) },
    ];
    let edges = vec![
        edge(0, 1, SpeedAtLeast(0.5), 0.5),
        edge(1, 2, SpeedAtLeast(4.0), 0.25),
        edge(2, 1, SpeedBelow(3.5), 0.25),
        edge(1, 0, SpeedBelow(0.25), 0.0),
    ];
    let mut machine = StateMachine::new(states, edges, 0)?;
    let rest = [Trs::default()];
    check(machine.tick(&rest, 0.4, 1.0)?, 0.0);
    check(machine.tick(&rest, 0.5, 0.25)?, 5.0);
    assert_eq!(machine.current().name, "idle");
    let (target, weight) = machine.transition().unwrap();
    assert_eq!((target.name, weight), ("walk", 0.5));
    check(machine.tick(&rest, 5.0, 0.25)?, 10.0);
    assert_eq!(machine.current().name, "walk");
    assert!(machine.transition().is_none());
    check(machine.tick(&rest, 4.0, 0.125)?, 20.0);
    check(machine.tick(&rest, 4.0, 0.125)?, 30.0);
    assert_eq!(machine.current().name, "run");
    check(machine.tick(&rest, 3.5, 1.0)?, 30.0);
    check(machine.tick(&rest, 3.0, 0.25)?, 10.0);
    check(machine.tick(&rest, 0.0, 0.0)?, 0.0);
    assert_eq!(machine.current().name, "idle");
    Ok(())
}

#[test]
fn both_clocks_advance_and_target_keeps_overshoot() -> Result<()> {
    let idle = motion(0.0, 2.0);
    let walk = motion(10.0, 14.0);
    let run = motion(20.0, 28.0);
    let moving = BlendSpace1D::new(vec![(1.0, &walk), (3.0, &run)])?;
    let states = vec![
        State { name: "idle", motion: Motion::Clip(&idle) },
        State { name: "moving", motion: Motion::BlendSpace(moving) },
    ];
    let edges = vec![edge(0, 1, Condition::SpeedAtLeast(1.0), 0.5)];
    let mut machine = StateMachine::new(states, edges, 0)?;
    let rest = [Trs::default()];
    check(machine.tick(&rest, 0.0, 0.5)?, 0.5);
    // Source at 0.75s, target at 0.25s: (0.75 + (10.5 + 21) / 2) / 2.
    check(machine.tick(&rest, 2.0, 0.25)?, 8.25);
    check(machine.tick(&rest, 2.0, 0.5)?, 17.25);
    check(machine.tick(&rest, 2.0, 0.25)?, 18.0);
    Ok(())
}

#[test]
fn rejects_bad_graph_and_frame_input_without_advancing_time() -> Result<()> {
    let idle = motion(0.0, 2.0);
    let states = || vec![State { name: "idle", motion: Motion::Clip(&idle) }];
    let bad = edge(0, 1, Condition::SpeedBelow(1.0), 0.5);
    assert!(StateMachine::new(states(), vec![bad], 0).is_err());
    assert!(StateMachine::new(states(), vec![], 1).is_err());
    assert!(BlendSpace1D::new(vec![(1.0, &idle), (1.0, &idle)]).is_err());
    let mut machine = StateMachine::new(states(), vec![], 0)?;
    let rest = [Trs::default()];
    assert!(machine.tick(&rest, 0.0, -0.25).is_err());
    assert!(machine.tick(&rest, f32::NAN, 0.25).is_err());
    assert!(machine.tick(&[], 0.0, 0.25).is_err());
    check(machine.tick(&rest, 0.0, 0.25)?, 0.25);
    Ok(())
}
