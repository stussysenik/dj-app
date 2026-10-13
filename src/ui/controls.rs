//! Deck control panel - EQ, effects, transport, pitch

use egui::{Ui, RichText, Slider, Color32, Vec2, Sense, Stroke, Pos2, Rect, Align2};
use crate::audio::Deck;

pub struct DeckControls;

impl DeckControls {
    pub fn draw(ui: &mut Ui, deck: &mut Deck, label: &str) {
        ui.vertical(|ui| {
            // Header
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(16).strong().color(Color32::from_rgb(0, 200, 255)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let state_text = match deck.state {
                        crate::audio::DeckState::Playing => "▶ PLAYING",
                        crate::audio::DeckState::CueING => "⏸ CUE",
                        crate::audio::DeckState::Stopped => "⏹ STOPPED",
                        crate::audio::DeckState::Loaded => "● LOADED",
                        crate::audio::DeckState::Empty => "○ EMPTY",
                    };
                    let state_color = match deck.state {
                        crate::audio::DeckState::Playing => Color32::from_rgb(0, 255, 100),
                        crate::audio::DeckState::CueING => Color32::from_rgb(255, 200, 0),
                        _ => Color32::from_gray(150),
                    };
                    ui.label(RichText::new(state_text).color(state_color).monospace());
                });
            });

            ui.separator();

            // Track info
            if let Some(track) = &deck.track {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&track.path).monospace().size(11).color(Color32::from_gray(160)));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("BPM: {:.1}", deck.params.bpm)).monospace().size(14).strong());
                    ui.label(RichText::new(format!("Pitch: {:+.1}%", deck.params.pitch * 100.0)).monospace().size(12));
                    ui.label(RichText::new(format!("Time: {:.1}s", deck.params.position)).monospace().size(12));
                });
            }

            ui.add_space(4.0);

            // Transport controls
            ui.horizontal(|ui| {
                let btn_size = Vec2::new(40.0, 30.0);
                
                if ui.add(egui::Button::new(RichText::new("⏮").size(14)).min_size(btn_size)).clicked() {
                    deck.set_position(0.0);
                }
                if ui.add(egui::Button::new(RichText::new("▶").size(14).color(Color32::GREEN)).min_size(btn_size)).clicked() {
                    deck.play();
                }
                if ui.add(egui::Button::new(RichText::new("⏸").size(14).color(Color32::YELLOW)).min_size(btn_size)).clicked() {
                    deck.cue();
                }
                if ui.add(egui::Button::new(RichText::new("⏹").size(14).color(Color32::RED)).min_size(btn_size)).clicked() {
                    deck.pause();
                }
                
                ui.separator();
                
                // Hot cues
                for i in 0..4 {
                    let cue_color = if deck.hot_cues[i].is_some() {
                        Color32::from_rgb(255, 100 + i as u8 * 40, 50)
                    } else {
                        Color32::from_gray(60)
                    };
                    if ui.add(egui::Button::new(
                        RichText::new(format!("C{}", i + 1)).size(10).color(cue_color)
                    ).min_size(Vec2::new(30.0, 25.0))).clicked() {
                        if deck.hot_cues[i].is_some() {
                            deck.jump_hot_cue(i);
                        } else {
                            deck.set_hot_cue(i);
                        }
                    }
                }
            });

            ui.add_space(4.0);

            // Pitch slider
            ui.horizontal(|ui| {
                ui.label(RichText::new("PITCH").size(10).color(Color32::from_gray(150)));
                let mut pitch = deck.params.pitch;
                if ui.add(Slider::new(&mut pitch, -0.5..=0.5).show_value(false).thickness(12.0)).changed() {
                    deck.set_pitch(pitch);
                }
                ui.label(RichText::new(format!("{:+.1}%", pitch * 100.0)).monospace().size(11));
                if ui.add(egui::Button::new("⟳").small()).clicked() {
                    deck.set_pitch(0.0);
                }
            });

            ui.add_space(4.0);

            // Volume slider
            ui.horizontal(|ui| {
                ui.label(RichText::new("VOL").size(10).color(Color32::from_gray(150)));
                ui.add(Slider::new(&mut deck.params.volume, 0.0..=1.0).show_value(false).thickness(12.0));
                ui.label(RichText::new(format!("{:.0}%", deck.params.volume * 100.0)).monospace().size(11));
            });

            ui.add_space(4.0);

            // EQ Section
            ui.label(RichText::new("EQ").size(10).color(Color32::from_gray(150)));
            ui.horizontal(|ui| {
                // Low
                ui.vertical(|ui| {
                    ui.label(RichText::new("HI").size(9).color(Color32::from_gray(120)));
                    let mut high = deck.params.eq_high;
                    if ui.add(Slider::new(&mut high, -1.0..=1.0).vertical().show_value(false).thickness(10.0)).changed() {
                        deck.params.eq_high = high;
                    }
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new("MID").size(9).color(Color32::from_gray(120)));
                    let mut mid = deck.params.eq_mid;
                    if ui.add(Slider::new(&mut mid, -1.0..=1.0).vertical().show_value(false).thickness(10.0)).changed() {
                        deck.params.eq_mid = mid;
                    }
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new("LO").size(9).color(Color32::from_gray(120)));
                    let mut low = deck.params.eq_low;
                    if ui.add(Slider::new(&mut low, -1.0..=1.0).vertical().show_value(false).thickness(10.0)).changed() {
                        deck.params.eq_low = low;
                    }
                });
                
                ui.separator();
                
                // Filter
                ui.vertical(|ui| {
                    ui.label(RichText::new("FILTER").size(9).color(Color32::from_gray(120)));
                    ui.add(Slider::new(&mut deck.params.filter, 0.0..=1.0).vertical().show_value(false).thickness(10.0));
                    ui.label(RichText::new(if deck.params.filter < 0.4 { "LP" } else if deck.params.filter > 0.6 { "HP" } else { "OFF" }).size(8));
                });
            });

            ui.add_space(4.0);

            // Loop controls
            ui.horizontal(|ui| {
                ui.label(RichText::new("LOOP").size(10).color(Color32::from_gray(150)));
                for beats in [1.0, 2.0, 4.0, 8.0, 16.0] {
                    if ui.add(egui::Button::new(
                        RichText::new(format!("{:.0}", beats)).size(10)
                    ).min_size(Vec2::new(30.0, 22.0))).clicked() {
                        deck.set_loop(beats);
                    }
                }
                if ui.add(egui::Button::new(RichText::new("✕").size(10).color(Color32::RED)).min_size(Vec2::new(25.0, 22.0))).clicked() {
                    deck.clear_loop();
                }
            });

            ui.add_space(4.0);

            // Load button
            if ui.add(egui::Button::new(
                RichText::new("📂 Load Track").size(12)
            ).min_size(Vec2::new(ui.available_width(), 28.0))).clicked() {
                // File dialog would be triggered by app
            }
        });
    }
}

/// Crossfader and master controls
pub struct MixerSection;

impl MixerSection {
    pub fn draw(ui: &mut Ui, crossfader: &mut f32, master_vol: &mut f32) {
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("MASTER").size(12).strong().color(Color32::from_gray(150)));
            ui.add_space(4.0);
            
            // Master volume
            ui.add(Slider::new(master_vol, 0.0..=1.0).vertical().show_value(true));
            ui.label(RichText::new("VOL").size(9).color(Color32::from_gray(120)));
            
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            
            // Crossfader
            ui.label(RichText::new("CROSSFADER").size(10).color(Color32::from_gray(150)));
            ui.add(Slider::new(crossfader, 0.0..=1.0).show_value(false));
            ui.horizontal(|ui| {
                ui.label(RichText::new("A").size(10).color(Color32::from_rgb(0, 200, 255)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("B").size(10).color(Color32::from_rgb(255, 100, 50)));
                });
            });
        });
    }
}
