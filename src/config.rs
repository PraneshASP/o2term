use std::time::Duration;

pub const BASE_URL: &str = "https://api.o2.app";
pub const MAX_TAPE: usize = 60;
pub const UI_FPS: Duration = Duration::from_millis(33); // ~30fps
pub const POLL_KEYS: Duration = Duration::from_millis(50);
pub const REFRESH_EVERY: Duration = Duration::from_millis(900);
pub const DEPTH_LEVELS: usize = 18;
pub const NUM_DECIMALS: usize = 3;
pub const PRICE_DECIMALS: usize = 4;
pub const DISPLAY_SCALE: f64 = 1_000_000_000.0;
