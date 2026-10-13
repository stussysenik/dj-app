//! Utility functions and helpers

use std::time::{Instant, DeltaTime};

/// FPS counter for performance monitoring
pub struct FpsCounter {
    frames: Vec<Instant>,
}

impl FpsCounter {
    pub fn new() -> Self {
        Self { frames: Vec::with_capacity(120) }
    }

    pub fn tick(&mut self) {
        self.frames.push(Instant::now());
        // Keep last 2 seconds
        let cutoff = Instant::now() - std::time::Duration::from_secs(2);
        self.frames.retain(|&t| t > cutoff);
    }

    pub fn fps(&self) -> f64 {
        if self.frames.len() < 2 { return 0.0; }
        let duration = self.frames.last().unwrap().duration_since(*self.frames.first().unwrap());
        (self.frames.len() - 1) as f64 / duration.as_secs_f64()
    }
}

impl Default for FpsCounter {
    fn default() -> Self {
        Self::new()
    }
}

/// Format time as MM:SS.ms
pub fn format_time(seconds: f64) -> String {
    let mins = (seconds / 60.0) as i32;
    let secs = (seconds % 60.0) as i32;
    let ms = ((seconds % 1.0) * 100.0) as i32;
    format!("{:02}:{:02}.{:02}", mins, secs, ms)
}

/// Generate a color from a hue value (0-360)
pub fn hue_color(hue: f32, saturation: f32, value: f32) -> egui::Color32 {
    let c = value * saturation;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = value - c;
    
    let (r, g, b) = match (hue / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    
    egui::Color32::from_rgb(
        ((r + m) * 255.0) as u8,
        ((g + m) * 255.0) as u8,
        ((b + m) * 255.0) as u8,
    )
}
