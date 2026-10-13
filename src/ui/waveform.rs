//! Waveform display with beat grid, hot cues, and playhead

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2, RichText};
use crate::audio::Deck;

pub struct WaveformView;

impl WaveformView {
    pub fn draw(ui: &mut Ui, deck: &Deck, height: f32) -> Option<egui::Response> {
        let available_width = ui.available_width();
        let (response, painter) = ui.allocate_painter(
            Vec2::new(available_width, height),
            Sense::click_and_drag(),
        );
        
        let rect = response.rect;
        let bg_color = Color32::from_gray(15);
        painter.rect_filled(rect, 4.0, bg_color);

        if deck.waveform_data.is_empty() {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Drop a track or click to load",
                egui::FontId::proportional(14.0),
                Color32::from_gray(100),
            );
            return Some(response);
        }

        // Draw waveform
        let wave_color = match deck.state {
            crate::audio::DeckState::Playing => Color32::from_rgb(0, 200, 255),
            crate::audio::DeckState::CueING => Color32::from_rgb(255, 200, 0),
            _ => Color32::from_rgb(100, 150, 200),
        };

        let mid_y = rect.center().y;
        let wave_height = rect.height() * 0.4;
        let data = &deck.waveform_data;
        let bar_width = rect.width() / data.len() as f32;

        for (i, &amp) in data.iter().enumerate() {
            let x = rect.left() + i as f32 * bar_width;
            let h = amp * wave_height;
            
            // Gradient color based on amplitude
            let intensity = (amp * 255.0) as u8;
            let color = Color32::from_rgb(
                (wave_color.r() as f32 * (0.3 + 0.7 * intensity as f32 / 255.0)) as u8,
                (wave_color.g() as f32 * (0.3 + 0.7 * intensity as f32 / 255.0)) as u8,
                (wave_color.b() as f32 * (0.5 + 0.5 * intensity as f32 / 255.0)) as u8,
            );
            
            painter.line_segment(
                [Pos2::new(x, mid_y - h), Pos2::new(x, mid_y + h)],
                Stroke::new(bar_width.max(1.0), color),
            );
        }

        // Draw beat grid
        if let Some(track) = &deck.track {
            let duration = track.duration_secs;
            for beat_time in &deck.beat_grid {
                let x = rect.left() + (*beat_time / duration) as f32 * rect.width();
                let is_downbeat = (deck.beat_grid.iter().position(|&t| t == *beat_time).unwrap_or(0) % 4) == 0;
                let beat_color = if is_downbeat {
                    Color32::from_rgba_premultiplied(255, 255, 255, 60)
                } else {
                    Color32::from_rgba_premultiplied(255, 255, 255, 25)
                };
                painter.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    Stroke::new(if is_downbeat { 1.5 } else { 0.5 }, beat_color),
                );
            }
        }

        // Draw hot cues
        for (i, hot_cue) in deck.hot_cues.iter().enumerate() {
            if let Some(pos) = hot_cue {
                if let Some(track) = &deck.track {
                    let x = rect.left() + (pos / track.duration_secs) as f32 * rect.width();
                    let cue_colors = [
                        Color32::from_rgb(255, 50, 50),
                        Color32::from_rgb(50, 255, 50),
                        Color32::from_rgb(50, 50, 255),
                        Color32::from_rgb(255, 255, 50),
                        Color32::from_rgb(255, 50, 255),
                        Color32::from_rgb(50, 255, 255),
                        Color32::from_rgb(200, 100, 50),
                        Color32::from_rgb(100, 200, 50),
                    ];
                    let color = cue_colors[i % 8];
                    painter.circle_filled(Pos2::new(x, rect.top() + 8.0), 5.0, color);
                    painter.text(
                        Pos2::new(x, rect.top() + 16.0),
                        egui::Align2::CENTER_CENTER,
                        format!("{}", i + 1),
                        egui::FontId::proportional(8.0),
                        Color32::WHITE,
                    );
                }
            }
        }

        // Draw active loop
        if let Some(loop_idx) = deck.active_loop {
            if loop_idx < deck.loops.len() {
                let lo = &deck.loops[loop_idx];
                if let Some(track) = &deck.track {
                    let x1 = rect.left() + (lo.start / track.duration_secs) as f32 * rect.width();
                    let x2 = rect.left() + (lo.end / track.duration_secs) as f32 * rect.width();
                    let loop_rect = Rect::from_min_max(
                        Pos2::new(x1, rect.top()),
                        Pos2::new(x2, rect.bottom()),
                    );
                    painter.rect_filled(loop_rect, 0.0, Color32::from_rgba_premultiplied(0, 200, 100, 40));
                    painter.rect_stroke(loop_rect, 0.0, Stroke::new(1.0, Color32::from_rgb(0, 200, 100)));
                }
            }
        }

        // Draw playhead
        if let Some(track) = &deck.track {
            let playhead_x = rect.left() + (deck.params.position / track.duration_secs) as f32 * rect.width();
            painter.line_segment(
                [Pos2::new(playhead_x, rect.top()), Pos2::new(playhead_x, rect.bottom())],
                Stroke::new(2.0, Color32::WHITE),
            );
            // Playhead triangle
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(playhead_x - 5.0, rect.top()),
                    Pos2::new(playhead_x + 5.0, rect.top()),
                    Pos2::new(playhead_x, rect.top() + 8.0),
                ],
                Color32::WHITE,
                Stroke::NONE,
            ));
        }

        // Time display
        if let Some(track) = &deck.track {
            let elapsed = deck.params.position;
            let remaining = track.duration_secs - elapsed;
            painter.text(
                Pos2::new(rect.right() - 5.0, rect.bottom() - 5.0),
                egui::Align2::RIGHT_BOTTOM,
                format!("-{:02}:{:02}", (remaining / 60.0) as i32, (remaining % 60.0) as i32),
                egui::FontId::proportional(12.0),
                Color32::from_gray(180),
            );
            painter.text(
                Pos2::new(rect.left() + 5.0, rect.bottom() - 5.0),
                egui::Align2::LEFT_BOTTOM,
                format!("{:02}:{:02}", (elapsed / 60.0) as i32, (elapsed % 60.0) as i32),
                egui::FontId::proportional(12.0),
                Color32::from_gray(180),
            );
        }

        // Click to seek
        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                if let Some(track) = &deck.track {
                    let rel_x = (pos.x - rect.left()) / rect.width();
                    let seek_time = rel_x as f64 * track.duration_secs;
                    // This would trigger a seek - handled by app
                }
            }
        }

        Some(response)
    }
}
