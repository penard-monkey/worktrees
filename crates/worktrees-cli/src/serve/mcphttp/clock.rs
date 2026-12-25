//! The clock of the sign-in's time limits. `std::time::Instant` stands still
//! while a Mac sleeps, so ten minutes could last a night; this one does not.

use std::ops::Add;
use std::time::Duration;

/// A moment since the computer started, asleep or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment(Duration);

#[cfg(target_os = "macos")]
const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC;
#[cfg(not(target_os = "macos"))]
const CLOCK: libc::clockid_t = libc::CLOCK_BOOTTIME;

impl Moment {
    pub fn now() -> Moment {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: a clock id the platform defines, and a timespec of our own.
        let rc = unsafe { libc::clock_gettime(CLOCK, &mut t) };
        assert_eq!(rc, 0, "the OS has no such clock");
        Moment(Duration::new(t.tv_sec as u64, t.tv_nsec as u32))
    }

    pub fn saturating_duration_since(self, earlier: Moment) -> Duration {
        self.0.saturating_sub(earlier.0)
    }
}

impl Add<Duration> for Moment {
    type Output = Moment;
    fn add(self, d: Duration) -> Moment {
        Moment(self.0 + d)
    }
}

#[cfg(test)]
impl std::ops::Sub<Duration> for Moment {
    type Output = Moment;
    fn sub(self, d: Duration) -> Moment {
        Moment(self.0 - d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against what the OS says of its start, which a sleep does not move.
    /// Tells them apart only on a computer that has slept.
    #[test]
    fn it_runs_while_the_computer_sleeps() {
        #[cfg(target_os = "macos")]
        let up = {
            let mut t = libc::timeval { tv_sec: 0, tv_usec: 0 };
            let mut len = std::mem::size_of_val(&t);
            // SAFETY: a NUL-ended name, and a buffer of the length given.
            let rc = unsafe { libc::sysctlbyname(c"kern.boottime".as_ptr(), (&mut t as *mut libc::timeval).cast(), &mut len, std::ptr::null_mut(), 0) };
            assert_eq!(rc, 0);
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() - t.tv_sec as f64
        };
        #[cfg(not(target_os = "macos"))]
        let up: f64 = std::fs::read_to_string("/proc/uptime").unwrap().split(' ').next().unwrap().parse().unwrap();
        let ours = Moment::now().0.as_secs_f64();
        assert!((up - ours).abs() < 60.0, "up {up} s, and this clock says {ours}");
    }
}
