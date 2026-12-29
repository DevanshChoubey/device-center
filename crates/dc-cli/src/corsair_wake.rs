//! The CLI can wait when the worker refuses to write during the wake cooldown.

use std::io::Write as _;
use std::time::{Duration, Instant};

use dc_api::ApiError;

/// Retry only a cooldown reported before a change was sent. The worker checks again on the
/// next request, so another sleep cannot let the command skip the quiet period.
pub(crate) fn after_wake<T>(
    mut request: impl FnMut() -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let started = Instant::now();
    let budget = Duration::from_secs(31);
    let mut announced = false;
    loop {
        match request() {
            Err(ApiError::CorsairCoolingDown { remaining })
                if !remaining.is_zero()
                    && remaining <= budget.saturating_sub(started.elapsed()) =>
            {
                if !announced {
                    let _ = writeln!(
                        std::io::stderr().lock(),
                        "Waiting for the 30-second Corsair safety period after wake."
                    );
                    announced = true;
                }
                std::thread::sleep(remaining);
            }
            result => return result,
        }
    }
}
