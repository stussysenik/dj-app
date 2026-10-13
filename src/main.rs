//! Main DJ Application - Full-featured DJ software with visual displays

mod audio;
mod ui;
mod utils;

use eframe::App;
use egui::{Context, ViewportCommand, Style, Visuals, Color32, Stroke, Window, RichText, Vec2, TextureId};
use std::sync::Arc;
use parking_lot::Mutex;

use audio::{Deck, DeckState, SpectrumAnalyzer};
use ui::{WaveformView, SpectrumView, VuMeter, DeckControls, MixerSection};
use utils::FpsCounter;

/// Shared state between UI and audio threads
struct SharedState {
    decks: [Deck; 2],
    crossfader: f32,
    master_volume: f32,
    spectrum_a: SpectrumAnalyzer,
    spectrum_b: SpectrumAnalyzer,
    master_spectrum: SpectrumAnalyzer,
}

impl SharedState {
    fn new() -> Self {
        Self {
            decks: [Deck::new(), Deck::new()],
            crossfader: 0.5,
            master_volume: 0.8,
            spectrum_a: SpectrumAnalyzer::new(2048),
            spectrum_b: SpectrumAnalyzer::new(2048),
            master_spectrum: SpectrumAnalyzer::new(2048),
        }
    }
}

/// Main DJ Application
pub struct DjApp {
    shared: Arc<Mutex<SharedState>>,
    fps_counter: FpsCounter,
    show_load_dialog_a: bool,
    show_load_dialog_b: bool,
    load_path_a: String,
    load_path_b: String,
    deck_a_level: f32,
    deck_b_level: f32,
    master_level: f32,
    // Audio output buffer for visualization
    viz_buffer_a: Vec<f32>,
    viz_buffer_b: Vec<f32>,
    viz_buffer_master: Vec<f32>,
}

impl DjApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let shared = Arc::new(Mutex::new(SharedState::new()));
        
        // Start audio engine
        let shared_clone = shared.clone();
        std::thread::spawn(move || {
            audio_thread(shared_clone);
        });

        Self {
            shared,
            fps_counter: FpsCounter::new(),
            show_load_dialog_a: false,
            show_load_dialog_b: false,
            load_path_a: String::new(),
            load_path_b: String::new(),
            deck_a_level: 0.0,
            deck_b_level: 0.0,
            master_level: 0.0,
            viz_buffer_a: vec![0.0f32; 2048],
            viz_buffer_b: vec![0.0f32; 2048],
            viz_buffer_master: vec![0.0f32; 2048],
        }
    }
}

impl App for DjApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.fps_counter.tick();
        
        // Apply dark theme
        let mut style = Style::default();
        style.visuals = Visuals {
            dark_mode: true,
            panel_fill: Color32::from_gray(18),
            window_fill: Color32::from_gray(14),
            extreme_bg_color: Color32::from_gray(8),
            override_text_color: Some(Color32::from_gray(220)),
            ..Visuals::dark()
        };
        ctx.set_style(style);

        // Top menu bar
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Load Track A...").clicked() {
                        self.show_load_dialog_a = true;
                    }
                    if ui.button("Load Track B...").clicked() {
                        self.show_load_dialog_b = true;
                    }
                    ui.separator();
                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                });
                ui.menu_button("View", |ui| {
                    ui.checkbox(&mut true, "Waveforms");
                    ui.checkbox(&mut true, "Spectrum");
                    ui.checkbox(&mut true, "VU Meters");
                });
                ui.menu_button("Help", |ui| {
                    ui.label("DJ App v0.1 - Rust-powered");
                    ui.label("Keyboard shortcuts:");
                    ui.label("  Space: Play/Pause Deck A");
                    ui.label("  Shift+Space: Play/Pause Deck B");
                    ui.label("  1-4: Hot Cues Deck A");
                    ui.label("  5-8: Hot Cues Deck B");
                });
                
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("FPS: {:.0}", self.fps_counter.fps())).monospace().size(11).color(Color32::from_gray(100)));
                });
            });
        });

        // File dialogs
        if self.show_load_dialog_a {
            self.load_dialog(ctx, "Load Track A", &mut self.load_path_a, 0);
        }
        if self.show_load_dialog_b {
            self.load_dialog(ctx, "Load Track B", &mut self.load_path_b, 1);
        }

        let mut shared = self.shared.lock();

        // Main content area
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical(|ui| {
                // Deck A section
                self.deck_section(ui, &mut shared, 0, "DECK A");
                
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                
                // Mixer section (crossfader)
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        VuMeter::draw(ui, self.deck_a_level, 60.0);
                        ui.label(RichText::new("A").size(9).color(Color32::from_rgb(0, 200, 255)));
                    });
                    
                    ui.add_space(8.0);
                    
                    MixerSection::draw(ui, &mut shared.crossfader, &mut shared.master_volume);
                    
                    ui.add_space(8.0);
                    
                    ui.vertical(|ui| {
                        VuMeter::draw(ui, self.deck_b_level, 60.0);
                        ui.label(RichText::new("B").size(9).color(Color32::from_rgb(255, 100, 50)));
                    });
                });
                
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                
                // Deck B section
                self.deck_section(ui, &mut shared, 1, "DECK B");
                
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                
                // Master spectrum
                ui.label(RichText::new("MASTER SPECTRUM").size(10).color(Color32::from_gray(150)));
                SpectrumView::draw(ui, &shared.master_spectrum, 80.0);
            });
        });

        // Update visualization levels (decay)
        self.deck_a_level *= 0.95;
        self.deck_b_level *= 0.95;
        self.master_level *= 0.95;

        // Request continuous updates for smooth visuals
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

impl DjApp {
    fn deck_section(&mut self, ui: &mut egui::Ui, shared: &mut SharedState, idx: usize, label: &str) {
        ui.horizontal(|ui| {
            // Left: Controls
            ui.vertical(|ui| {
                ui.set_width(280.0);
                DeckControls::draw(ui, &mut shared.decks[idx], label);
            });
            
            ui.separator();
            
            // Right: Visuals
            ui.vertical(|ui| {
                // Waveform
                let wave_height = 100.0;
                let deck = &shared.decks[idx];
                WaveformView::draw(ui, deck, wave_height);
                
                ui.add_space(2.0);
                
                // Deck spectrum
                let spectrum = if idx == 0 { &shared.spectrum_a } else { &shared.spectrum_b };
                SpectrumView::draw(ui, spectrum, 50.0);
            });
        });
    }

    fn load_dialog(&mut self, ctx: &Context, title: &str, path: &mut String, deck_idx: usize) {
        Window::new(title)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Enter file path:");
                ui.text_edit_singleline(path);
                ui.horizontal(|ui| {
                    if ui.button("Load").clicked() {
                        let mut shared = self.shared.lock();
                        if let Err(e) = shared.decks[deck_idx].load_track(path) {
                            eprintln!("Load error: {}", e);
                        }
                        if deck_idx == 0 { self.show_load_dialog_a = false; }
                        else { self.show_load_dialog_b = false; }
                        path.clear();
                    }
                    if ui.button("Browse...").clicked() {
                        if let Some(file) = rfd::FileDialog::new()
                            .add_filter("Audio", &["mp3", "wav", "flac", "aac", "ogg", "m4a"])
                            .pick_file() 
                        {
                            *path = file.to_string_lossy().to_string();
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        if deck_idx == 0 { self.show_load_dialog_a = false; }
                        else { self.show_load_dialog_b = false; }
                    }
                });
            });
    }
}

/// Audio processing thread
fn audio_thread(shared: Arc<Mutex<SharedState>>) {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    
    let host = cpal::default_host();
    let device = match host.default_output_device() {
        Some(d) => d,
        None => { eprintln!("No audio device"); return; }
    };
    
    let config = match device.default_output_config() {
        Ok(c) => c,
        Err(e) => { eprintln!("Config error: {}", e); return; }
    };
    
    let sample_rate = config.sample_rate().0;
    let channels = config.channels() as usize;
    
    let shared_cb = shared.clone();
    
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => {
            let cfg: cpal::StreamConfig = config.into();
            device.build_output_stream(
                &cfg,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let mut shared = shared_cb.lock();
                    let frames = data.len() / channels;
                    
                    let mut buf_a = vec![0.0f32; data.len()];
                    let mut buf_b = vec![0.0f32; data.len()];
                    
                    // Process both decks
                    shared.decks[0].process(&mut buf_a, channels);
                    shared.decks[1].process(&mut buf_b, channels);
                    
                    // Mix with crossfader
                    let cf = shared.crossfader;
                    let vol_a = (1.0 - cf).min(1.0);
                    let vol_b = cf.min(1.0);
                    let mv = shared.master_volume;
                    
                    for i in 0..data.len() {
                        data[i] = (buf_a[i] * vol_a + buf_b[i] * vol_b) * mv;
                        // Soft clip
                        data[i] = data[i].tanh();
                    }
                    
                    // Update spectrum analyzers
                    let mono_a: Vec<f32> = buf_a.chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect();
                    let mono_b: Vec<f32> = buf_b.chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect();
                    let mono_master: Vec<f32> = data.chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect();
                    
                    shared.spectrum_a.process(&mono_a);
                    shared.spectrum_b.process(&mono_b);
                    shared.master_spectrum.process(&mono_master);
                },
                move |err| eprintln!("Audio error: {}", err),
                None,
            )
        }
        _ => { eprintln!("Unsupported format"); return; }
    };
    
    let stream = match stream {
        Ok(s) => s,
        Err(e) => { eprintln!("Stream error: {}", e); return; }
    };
    
    if let Err(e) = stream.play() {
        eprintln!("Play error: {}", e);
        return;
    }
    
    // Keep thread alive
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(Vec2::new(1200.0, 800.0))
            .with_min_inner_size(Vec2::new(900.0, 600.0)),
        ..Default::default()
    };

    eframe::run_native(
        "DJ App - Rust",
        options,
        Box::new(|cc| Ok(Box::new(DjApp::new(cc)))),
    )
}
