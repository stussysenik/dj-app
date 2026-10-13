//! Audio engine - manages output stream and mixing

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::Arc;
use parking_lot::Mutex;
use crate::audio::deck::Deck;

pub struct AudioEngine {
    pub decks: [Deck; 2],
    pub crossfader: f32,     // 0.0 = full A, 1.0 = full B
    pub master_volume: f32, // 0.0 - 1.0
    pub stream: Option<cpal::Stream>,
    pub sample_rate: u32,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            decks: [Deck::new(), Deck::new()],
            crossfader: 0.5,
            master_volume: 0.8,
            stream: None,
            sample_rate: 44100,
        }
    }

    pub fn start(&mut self) -> Result<(), String> {
        let host = cpal::default_host();
        let device = host.default_output_device()
            .ok_or("No output device available")?;
        
        let config = device.default_output_config()
            .map_err(|e| format!("Default config error: {}", e))?;
        
        self.sample_rate = config.sample_rate().0;
        
        let decks = Arc::new(Mutex::new([
            Deck::new(),
            Deck::new(),
        ]));
        
        let crossfader = Arc::new(Mutex::new(0.5f32));
        let master_vol = Arc::new(Mutex::new(0.8f32));

        let decks_out = decks.clone();
        let cf_out = crossfader.clone();
        let mv_out = master_vol.clone();

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => {
                let config: cpal::StreamConfig = config.into();
                device.build_output_stream(
                    &config,
                    move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                        let mut decks = decks_out.lock();
                        let cf = *cf_out.lock();
                        let mv = *mv_out.lock();
                        
                        let channels = config.channels as usize;
                        let frames = data.len() / channels;
                        
                        let mut buf_a = vec![0.0f32; data.len()];
                        let mut buf_b = vec![0.0f32; data.len()];
                        
                        decks[0].process(&mut buf_a, channels);
                        decks[1].process(&mut buf_b, channels);
                        
                        // Mix with crossfader
                        let vol_a = (1.0 - cf).min(1.0);
                        let vol_b = cf.min(1.0);
                        
                        for i in 0..data.len() {
                            data[i] = (buf_a[i] * vol_a + buf_b[i] * vol_b) * mv;
                            // Soft clip
                            data[i] = data[i].tanh();
                        }
                    },
                    move |err| eprintln!("Audio error: {}", err),
                    None,
                )
            }
            _ => return Err("Unsupported sample format".to_string()),
        }.map_err(|e| format!("Stream build error: {}", e))?;

        stream.play().map_err(|e| format!("Stream play error: {}", e))?;
        self.stream = Some(stream);
        
        Ok(())
    }

    pub fn load_track(deck_idx: usize, path: &str) -> Result<(), String> {
        // This would be called from the UI thread
        Ok(())
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}
