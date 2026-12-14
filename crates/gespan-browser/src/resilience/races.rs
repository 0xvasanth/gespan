//! Connection attempts racing the switch, played in a fixed order with the
//! host's pause points: a stale attempt keeps neither the link a newer
//! attempt opened nor the state the switch set.
use super::*;
use crate::attempt::Pause;

/// Waits until `count` connection attempts have ended, stale ones included.
fn attempts_ended(world: &World, count: u64) {
    assert!(
        wait_until(Duration::from_secs(5), || world.host.attempt().ended
            >= count),
        "the attempts never ended"
    );
}

/// Whether `work` finishes within `wait` (it may be blocked on purpose).
fn finishes(work: &thread::JoinHandle<()>, wait: Duration) -> bool {
    wait_until(wait, || work.is_finished())
}

#[test]
fn a_late_close_never_closes_the_newer_link() {
    let world = World::start(|_| {});
    world.host.set_toggle(false);
    // Attempt A opens the link and stops before its stale check.
    let (reached, release) = world.host.pauses.arm(Pause::Opened);
    world.host.set_toggle(true);
    reached.recv_timeout(Duration::from_secs(5)).unwrap();
    // Off closes A's link; On starts attempt B, which opens its own.
    world.host.set_toggle(false);
    world.host.set_toggle(true);
    world.wait_state(ConnectionState::Connected);
    assert!(world.host.link().is_open());
    // A goes on, finds itself stale and closes only what it opened.
    release.send(()).unwrap();
    attempts_ended(&world, 2);
    assert!(
        world.host.link().is_open(),
        "the stale attempt closed the newer link"
    );
    assert_eq!(world.host.connection().state, ConnectionState::Connected);
}

#[test]
fn a_stale_attempt_never_overwrites_off() {
    let world = World::start(|_| {});
    world.host.set_toggle(false);
    // The attempt stops inside its first report, after deciding to report.
    // Everything reading the state waits while the report holds its lock,
    // so both switches run on threads of their own.
    let (reached, release) = world.host.pauses.arm(Pause::Reporting);
    let toggle = |on: bool| {
        let host = world.host.clone();
        thread::spawn(move || host.set_toggle(on))
    };
    let on = toggle(true);
    reached.recv_timeout(Duration::from_secs(5)).unwrap();
    let off = toggle(false);
    // Off waits for the report it races: unguarded, it would pass it.
    assert!(
        !finishes(&off, Duration::from_millis(500)),
        "Off ran during the report"
    );
    release.send(()).unwrap();
    on.join().unwrap();
    off.join().unwrap();
    attempts_ended(&world, 1);
    assert_eq!(world.host.connection().state, ConnectionState::Off);
    assert!(!world.host.link().is_open());
}
