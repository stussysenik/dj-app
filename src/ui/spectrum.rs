//! Spectrum analyzer visualization

use egui::{Color32, Pos2, Rect, Vec2, Ui, Sense, Stroke};
use crate::audio::processor::SpectrumAnalyzer;

pub struct SpectrumView;

impl SpectrumView {
    pub fn draw(ui: &mut Ui, analyzer: &SpectrumAnalyzer, height: f32) {
        let available_width = ui.available_width();
        let (response, painter) = ui.allocate_painter(
            Vec2::new(available_width, height),
            Sense::hover(),
        );
        
        let rect = response.rect;
        painter.rect_filled(rect, 2.0, Color32::from_gray(12));

        let data = &analyzer.output;
        if data.is_empty() { return; }

        let bar_count = data.len().min(128);
        let bar_width = rect.width() / bar_count as f32;
        let gap = 1.0f32;

        for i in 0..bar_count {
            let idx = i * data.len() / bar_count;
            let magnitude = data[idx];
            
            let x = rect.left() + i as f32 * bar_width;
            let bar_height = magnitude * rect.height();
            let y_top = rect.bottom() - bar_height;

            // Color gradient: green -> yellow -> red based on frequency and magnitude
            let freq_ratio = i as f32 / bar_count as f32;
            let r = (magnitude * 255.0 * (0.5 + freq_ratio * 0.5)) as u8;
            let g = (255.0 * (1.0 - magnitude * 0.7) * (1.0 - freq_ratio * 0.3)) as u8;
            let b = (100.0 * (1.0 - freq_ratio)) as u8;
            let color = Color32::from_rgb(r, g, b);

            let bar_rect = Rect::from_min_size(
                Pos2::new(x + gap * 0.5, y_top),
                Vec2::new(bar_width - gap, bar_height),
            );
            painter.rect_filled(bar_rect, 1.0, color);
            
            // Peak hold line
            let peak_y = rect.bottom() - magnitude * rect.height();
            painter.line_segment(
                [Pos2::new(x + gap * 0.5, peak_y), Pos2::new(x + bar_width - gap * 0.5, peak_y)],
                Stroke::new(1.0, Color32::from_rgba_premultiplied(255, 255, 255, 150)),
            );
        }

        // Frequency labels
        let labels = ["50", "100", "500", "1k", "5k", "10k", "20k"];
        for (i, label) in labels.iter().enumerate() {
            let x = rect.left() + (i as f32 / labels.len() as f32) * rect.width();
            painter.text(
                Pos2::new(x, rect.bottom() - 2.0),
                egui::Align2::CENTER_BOTTOM,
                *label,
                egui::FontId::proportional(8.0),
                Color32::from_gray(80),
            );
        }
    }
}

/// Circular VU meter
pub struct VuMeter;

impl VuMeter {
    pub fn draw(ui: &mut Ui, level: f32, size: f32) {
        let (response, painter) = ui.allocate_painter(
            Vec2::new(size, size),
            Sense::hover(),
        );
        
        let rect = response.rect;
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.4;

        // Background arc
        let bg_stroke = Stroke::new(4.0, Color32::from_gray(30));
        painter.arc(center, radius, std::f32::consts::PI * 0.75, std::f32::consts::PI * 2.25, bg_stroke);

        // Level arc
        let level_color = if level > 0.9 {
            Color32::from_rgb(255, 30, 30)
        } else if level > 0.7 {
            Color32::from_rgb(255, 200, 0)
        } else {
            Color32::from_rgb(0, 200, 100)
        };
        
        let level_stroke = Stroke::new(4.0, level_color);
        let level_angle = std::f32::consts::PI * 0.75 + level * std::f32::consts::PI * 1.5;
        painter.arc(center, radius, std::f32::consts::PI * 0.75, level_angle, level_stroke);

        // Needle
        let needle_angle = std::f32::consts::PI * 0.75 + level * std::f32::consts::PI * 1.5;
        let needle_end = Pos2::new(
            center.x + needle_angle.cos() * radius * 0.9,
            center.y + needle_angle.sin() * radius * 0.9,
        );
        painter.line_segment([center, needle_end], Stroke::new(2.0, Color32::WHITE));

        // dB text
        let db = if level > 0.0 { 20.0 * level.log10() } else { -60.0 };
        painter.text(
            center + Vec2::new(0.0, radius * 0.3),
            egui::Align2::CENTER_CENTER,
            format!("{:.1}", db),
            egui::FontId::proportional(10.0),
            Color32::from_gray(200),
        );
    }
}

impl egui::Painter {
    fn arc(&self, center: Pos2, radius: f32, start_angle: f32, end_angle: f32, stroke: Stroke) {
        let segments = 32;
        let angle_range = end_angle - start_angle;
        let points: Vec<Pos2> = (0..=segments).map(|i| {
            let t = i as f32 / segments as f32;
            let angle = start_angle + t * angle_range;
            Pos2::new(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            )
        }).collect();
        self.line(points, stroke);
    }
}
