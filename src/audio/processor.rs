//! Audio processing utilities

/// Simple biquad filter for EQ
pub struct BiquadFilter {
    pub b0: f32, pub b1: f32, pub b2: f32,
    pub a1: f32, pub a2: f32,
    pub z1: f32, pub z2: f32,
}

impl BiquadFilter {
    pub fn new() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }

    pub fn process(&mut self, input: f32) -> f32 {
        let output = input * self.b0 + self.z1;
        self.z1 = input * self.b1 + self.z2 - self.a1 * output;
        self.z2 = input * self.b2 - self.a2 * output;
        output
    }

    pub fn set_lowpass(&mut self, freq: f32, q: f32, sample_rate: f32) {
        let w0 = 2.0 * std::f32::consts::PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        
        let b0 = (1.0 - cos_w0) / 2.0;
        let b1 = 1.0 - cos_w0;
        let b2 = (1.0 - cos_w0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        
        self.b0 = b0 / a0; self.b1 = b1 / a0; self.b2 = b2 / a0;
        self.a1 = a1 / a0; self.a2 = a2 / a0;
    }

    pub fn set_highpass(&mut self, freq: f32, q: f32, sample_rate: f32) {
        let w0 = 2.0 * std::f32::consts::PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        
        let b0 = (1.0 + cos_w0) / 2.0;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        
        self.b0 = b0 / a0; self.b1 = b1 / a0; self.b2 = b2 / a0;
        self.a1 = a1 / a0; self.a2 = a2 / a0;
    }

    pub fn set_peaking(&mut self, freq: f32, q: f32, gain_db: f32, sample_rate: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        
        self.b0 = b0 / a0; self.b1 = b1 / a0; self.b2 = b2 / a0;
        self.a1 = a1 / a0; self.a2 = a2 / a0;
    }
}

impl Default for BiquadFilter {
    fn default() -> Self {
        Self::new()
    }
}

/// FFT-based spectrum analyzer
pub struct SpectrumAnalyzer {
    pub fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    pub window: Vec<f32>,
    pub buffer: Vec<f32>,
    pub output: Vec<f32>,
    pub size: usize,
}

impl SpectrumAnalyzer {
    pub fn new(size: usize) -> Self {
        let mut planner = rustfft::FftPlanner::new();
        let fft = planner.plan_fft_forward(size);
        let window: Vec<f32> = (0..size).map(|i| {
            0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / size as f32).cos()
        }).collect();
        
        Self {
            fft,
            window,
            buffer: vec![0.0; size],
            output: vec![0.0; size / 2],
            size,
        }
    }

    pub fn process(&mut self, samples: &[f32]) -> &[f32] {
        // Shift buffer and add new samples
        let len = samples.len().min(self.size);
        self.buffer.copy_within(len.., 0);
        let start = self.size - len;
        self.buffer[start..].copy_from_slice(&samples[..len]);

        // Apply window and FFT
        let mut complex: Vec<rustfft::num_complex::Complex<f32>> = self.buffer.iter()
            .zip(self.window.iter())
            .map(|(&s, &w)| rustfft::num_complex::Complex::new(s * w, 0.0))
            .collect();
        
        self.fft.process(&mut complex);

        // Compute magnitudes (log scale)
        for (i, c) in complex[..self.size/2].iter().enumerate() {
            let mag = c.norm();
            let db = 20.0 * (mag + 1e-10).log10();
            let normalized = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
            // Smooth
            self.output[i] = self.output[i] * 0.8 + normalized * 0.2;
        }

        &self.output
    }
}

/// Beat detection and sync
pub struct BeatTracker {
    pub bpm: f64,
    pub confidence: f32,
    pub phase: f64,
    pub last_beat_time: f64,
    pub energy_history: Vec<f32>,
    pub beat_interval: f64,
}

impl BeatTracker {
    pub fn new() -> Self {
        Self {
            bpm: 120.0,
            confidence: 0.0,
            phase: 0.0,
            last_beat_time: 0.0,
            energy_history: Vec::with_capacity(512),
            beat_interval: 0.5,
        }
    }

    pub fn update(&mut self, samples: &[f32], sample_rate: u32) {
        let energy: f32 = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
        self.energy_history.push(energy);
        if self.energy_history.len() > 512 {
            self.energy_history.remove(0);
        }
    }
}
