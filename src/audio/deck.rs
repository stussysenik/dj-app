//! Audio deck - individual track playback with pitch, EQ, and effects

use std::sync::Arc;
use parking_lot::Mutex;

/// Single DJ deck with full control
pub struct Deck {
    pub track: Option<TrackAudio>,
    pub state: DeckState,
    pub params: DeckParams,
    pub hot_cues: [Option<f64>; 8],
    pub loops: Vec<Loop>,
    pub active_loop: Option<usize>,
    pub waveform_data: Vec<f32>,
    pub spectrum_data: Vec<f32>,
    pub beat_grid: Vec<f64>,
    pub current_beat: f64,
}

/// Decoded track audio data
pub struct TrackAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_secs: f64,
    pub bpm: f64,
    pub path: String,
}

/// Current playback state
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DeckState {
    Empty,
    Loaded,
    Playing,
    Cueing,
    Stopped,
}

/// Deck parameters controlled by the DJ
#[derive(Clone, Copy, Debug)]
pub struct DeckParams {
    pub volume: f32,        // 0.0 - 1.0
    pub pitch: f32,         // -1.0 to 1.0 (±100%)
    pub bpm: f64,           // Current playback BPM
    pub original_bpm: f64,  // Track's original BPM
    pub eq_low: f32,        // -1.0 to 1.0
    pub eq_mid: f32,        // -1.0 to 1.0
    pub eq_high: f32,       // -1.0 to 1.0
    pub filter: f32,        // 0.0 (LP) to 1.0 (HP), 0.5 = bypass
    pub position: f64,      // Current position in seconds
    pub playhead: usize,    // Current sample position
}

/// Active loop region
#[derive(Clone, Copy, Debug)]
pub struct Loop {
    pub start: f64,    // seconds
    pub end: f64,      // seconds
    pub length: f64,   // beat length (1, 2, 4, 8, 16, 32)
    pub active: bool,
}

impl Default for DeckParams {
    fn default() -> Self {
        Self {
            volume: 0.8,
            pitch: 0.0,
            bpm: 120.0,
            original_bpm: 120.0,
            eq_low: 0.0,
            eq_mid: 0.0,
            eq_high: 0.0,
            filter: 0.5,
            position: 0.0,
            playhead: 0,
        }
    }
}

impl Deck {
    pub fn new() -> Self {
        Self {
            track: None,
            state: DeckState::Empty,
            params: DeckParams::default(),
            hot_cues: [None; 8],
            loops: Vec::new(),
            active_loop: None,
            waveform_data: Vec::new(),
            spectrum_data: Vec::with_capacity(512),
            beat_grid: Vec::new(),
            current_beat: 0.0,
        }
    }

    /// Load a track from file path
    pub fn load_track(&mut self, path: &str) -> Result<(), String> {
        use symphonia::core::audio::SampleBuffer;
        use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
        use symphonia::core::formats::FormatOptions;
        use symphonia::core::io::MediaSourceStream;
        use symphonia::core::meta::MetadataOptions;
        use symphonia::core::probe::Hint;

        let file = std::fs::File::open(path).map_err(|e| format!("Cannot open file: {}", e))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let hint = Hint::new();
        let format_opts = FormatOptions::default();
        let metadata_opts = MetadataOptions::default();
        let decoder_opts = DecoderOptions::default();

        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &format_opts, &metadata_opts)
            .map_err(|e| format!("Probe error: {}", e))?;

        let mut format = probed.format;
        let track = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or("No audio track found")?;
        
        let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
        let channels = track.codec_params.channels.map(|c| c.count() as u16).unwrap_or(2);
        
        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &decoder_opts)
            .map_err(|e| format!("Decoder error: {}", e))?;

        let track_id = track.id;
        let mut samples: Vec<f32> = Vec::new();

        loop {
            let packet = match format.next_packet() {
                Ok(packet) => packet,
                Err(symphonia::core::errors::Error::IoError(e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(format!("Read error: {}", e)),
            };

            if packet.track_id() != track_id {
                continue;
            }

            match decoder.decode(&packet) {
                Ok(decoded) => {
                    let mut buf = SampleBuffer::<f32>::new(
                        decoded.capacity() as u64,
                        *decoded.spec(),
                    );
                    buf.copy_interleaved_ref(decoded);
                    samples.extend_from_slice(buf.samples());
                }
                Err(_) => continue,
            }
        }

        let duration_secs = samples.len() as f64 / sample_rate as f64 / channels as f64;
        
        // Generate waveform data (one pixel per ~100ms)
        let waveform_points = (duration_secs * 10.0) as usize;
        let samples_per_point = samples.len() / waveform_points.max(1);
        let mut waveform = Vec::with_capacity(waveform_points.max(1));
        for i in 0..waveform_points.max(1) {
            let start = i * samples_per_point;
            let end = ((i + 1) * samples_per_point).min(samples.len());
            let max: f32 = samples[start..end].iter().map(|s| s.abs()).fold(0.0f32, f32::max);
            waveform.push(max);
        }

        let bpm = Self::detect_bpm(&samples, sample_rate, channels);

        self.waveform_data = waveform;
        self.spectrum_data = vec![0.0f32; 512];
        self.track = Some(TrackAudio {
            samples,
            sample_rate,
            channels,
            duration_secs,
            bpm,
            path: path.to_string(),
        });
        self.params.bpm = bpm;
        self.params.original_bpm = bpm;
        self.params.position = 0.0;
        self.params.playhead = 0;
        self.state = DeckState::Loaded;
        
        // Generate beat grid
        let beat_interval = 60.0 / bpm;
        let beat_count = (duration_secs / beat_interval) as usize;
        self.beat_grid = (0..beat_count).map(|i| i as f64 * beat_interval).collect();
        
        Ok(())
    }

    /// Simple BPM detection via onset detection
    fn detect_bpm(samples: &[f32], sample_rate: u32, channels: u16) -> f64 {
        let channel_count = channels as usize;
        let mono: Vec<f32> = if channel_count > 1 {
            samples.chunks(channel_count).map(|c| c.iter().sum::<f32>() / channel_count as f32).collect()
        } else {
            samples.to_vec()
        };

        // Compute onset detection function using spectral flux
        let window_size = 1024usize;
        let hop_size = 512usize;
        let mut onset_env: Vec<f32> = Vec::new();
        let mut prev_magnitudes: Vec<f32> = vec![0.0; window_size / 2];
        let mut planner = rustfft::FftPlanner::new();
        let fft = planner.plan_fft_forward(window_size);

        for (chunk_idx, chunk) in mono.windows(window_size).step_by(hop_size).enumerate() {
            let mut input: Vec<rustfft::num_complex::Complex<f32>> = chunk
                .iter()
                .map(|&s| rustfft::num_complex::Complex::new(s, 0.0))
                .collect();
            if input.len() < window_size {
                input.resize(window_size, rustfft::num_complex::Complex::new(0.0, 0.0));
            }
            fft.process(&mut input);
            
            let flux: f32 = input[..window_size/2].iter().zip(prev_magnitudes.iter())
                .map(|(c, &prev)| {
                    let mag = c.norm();
                    (mag - prev).max(0.0)
                })
                .sum();
            onset_env.push(flux);
            prev_magnitudes.copy_from_slice(&input[..window_size/2].iter().map(|c| c.norm()).collect::<Vec<_>>());
        }

        // Autocorrelation of onset envelope to find tempo
        let sr = sample_rate as f64 / hop_size as f64;
        let min_lag = (sr * 60.0 / 200.0) as usize; // 200 BPM max
        let max_lag = (sr * 60.0 / 60.0) as usize;  // 60 BPM min
        
        let mut best_lag = min_lag;
        let mut best_corr = 0.0f32;
        
        for lag in min_lag..max_lag.min(onset_env.len()) {
            let corr: f32 = onset_env.iter().zip(onset_env[lag..].iter())
                .map(|(a, b)| a * b)
                .sum();
            if corr > best_corr {
                best_corr = corr;
                best_lag = lag;
            }
        }

        let bpm = sr * 60.0 / best_lag as f64;
        bpm.clamp(60.0, 200.0)
    }

    /// Get next audio samples for output (handles pitch, position, volume)
    pub fn process(&mut self, buffer: &mut [f32], channels: usize) {
        let Some(track) = &self.track else {
            for s in buffer.iter_mut() { *s = 0.0; }
            return;
        };

        if self.state != DeckState::Playing && self.state != DeckState::CueING {
            for s in buffer.iter_mut() { *s = 0.0; }
            return;
        }

        let speed = 1.0 + self.params.pitch;
        let num_frames = buffer.len() / channels;
        let track_samples = &track.samples;
        let track_len = track.samples.len() / track.channels as usize;

        for frame in 0..num_frames {
            let pos = self.params.playhead;
            
            if pos >= track_len {
                for ch in 0..channels {
                    buffer[frame * channels + ch] = 0.0;
                }
                self.state = DeckState::Stopped;
                continue;
            }

            // Linear interpolation for pitch shifting
            let float_pos = pos as f64 * speed as f64;
            let idx = float_pos as usize;
            let frac = float_pos.fract() as f32;
            
            for ch in 0..channels {
                let track_ch = ch.min(track.channels as usize - 1);
                let s0 = track_samples.get(idx * track.channels as usize + track_ch).copied().unwrap_or(0.0);
                let s1 = track_samples.get((idx + 1) * track.channels as usize + track_ch).copied().unwrap_or(0.0);
                let sample = s0 + (s1 - s0) * frac;
                
                // Apply volume and EQ (simplified 3-band)
                let sample = self.apply_eq(sample, ch);
                let sample = self.apply_filter(sample);
                
                buffer[frame * channels + ch] = sample * self.params.volume;
            }

            self.params.playhead = (float_pos as usize).min(track_len - 1);
            self.params.position = self.params.playhead as f64 / track.sample_rate as f64;
            
            // Handle active loop
            if let Some(loop_idx) = self.active_loop {
                if loop_idx < self.loops.len() {
                    let lo = &self.loops[loop_idx];
                    if self.params.position >= lo.end {
                        let offset = lo.start * track.sample_rate as f64;
                        self.params.playhead = offset as usize;
                    }
                }
            }
        }

        // Update current beat
        if !self.beat_grid.is_empty() {
            self.current_beat = self.params.position / (60.0 / self.params.bpm);
        }
    }

    fn apply_eq(&self, sample: f32, _channel: usize) -> f32 {
        // Simplified: apply gain based on EQ settings
        let gain = 1.0 + self.params.eq_low * 0.3 + self.params.eq_mid * 0.3 + self.params.eq_high * 0.3;
        sample * gain
    }

    fn apply_filter(&self, sample: f32) -> f32 {
        // Simple 1-pole filter approximation
        // filter: 0.0 = lowpass, 0.5 = bypass, 1.0 = highpass
        sample // Placeholder - would use proper filter state
    }

    pub fn play(&mut self) {
        if self.track.is_some() {
            self.state = DeckState::Playing;
        }
    }

    pub fn pause(&mut self) {
        self.state = DeckState::Stopped;
    }

    pub fn cue(&mut self) {
        if self.track.is_some() {
            self.state = DeckState::Cueing;
        }
    }

    pub fn set_pitch(&mut self, pitch: f32) {
        self.params.pitch = pitch.clamp(-0.5, 0.5);
        if self.params.original_bpm > 0.0 {
            self.params.bpm = self.params.original_bpm * (1.0 + self.params.pitch as f64);
        }
    }

    pub fn set_position(&mut self, pos: f64) {
        if let Some(track) = &self.track {
            self.params.playhead = (pos * track.sample_rate as f64) as usize;
            self.params.position = pos;
        }
    }

    pub fn set_hot_cue(&mut self, idx: usize) {
        if idx < 8 {
            self.hot_cues[idx] = Some(self.params.position);
        }
    }

    pub fn jump_hot_cue(&mut self, idx: usize) {
        if idx < 8 {
            if let Some(pos) = self.hot_cues[idx] {
                self.set_position(pos);
                if self.state != DeckState::Playing {
                    self.play();
                }
            }
        }
    }

    pub fn set_loop(&mut self, beats: f64) {
        if self.track.is_none() { return; }
        let start = self.params.position;
        let length = beats * (60.0 / self.params.bpm);
        let end = start + length;
        self.loops.push(Loop { start, end, length: beats, active: true });
        self.active_loop = Some(self.loops.len() - 1);
    }

    pub fn clear_loop(&mut self) {
        self.active_loop = None;
        self.loops.clear();
    }
}

impl Default for Deck {
    fn default() -> Self {
        Self::new()
    }
}
