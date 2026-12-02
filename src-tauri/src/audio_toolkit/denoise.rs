//! Background-noise removal with GTCRN (MIT, ~0.5 MB ONNX model), ported
//! from the fork author's Oboard keyboard, which runs it through sherpa-onnx's
//! offline speech denoiser. This follows that implementation: a centred,
//! reflect-padded STFT with a square-root periodic Hann window, one model run
//! per frame carrying the three caches forward, then overlap-add ISTFT
//! normalised by the summed squared window.
//!
//! Oboard found that fully cleaned audio made Parakeet worse in loud noise
//! (the cleaner also takes bits of the voice away), and that blending 60%
//! cleaned with 40% original did best, so [`blend`] is applied afterwards.

use anyhow::{anyhow, bail, Context, Result};
use ort::session::Session;
use ort::value::Tensor;
use realfft::num_complex::Complex32;
use realfft::RealFftPlanner;
use std::path::Path;

/// Share of the cleaned signal in the final audio (Oboard's `CLEAN_SHARE`).
pub const CLEAN_SHARE: f32 = 0.6;

/// `share * cleaned + (1 - share) * original`, sample by sample. The result
/// has the original's length; missing cleaned samples count as silence.
pub fn blend(original: &[f32], cleaned: &[f32], share: f32) -> Vec<f32> {
    original
        .iter()
        .enumerate()
        .map(|(i, &o)| {
            let c = cleaned.get(i).copied().unwrap_or(0.0);
            share * c + (1.0 - share) * o
        })
        .collect()
}

/// STFT layout shared by the analysis and synthesis steps.
struct Stft {
    n_fft: usize,
    hop: usize,
    window: Vec<f32>,
}

impl Stft {
    /// `hann_sqrt`: the square root of a periodic Hann window (torch's
    /// `hann_window`, which kaldi-native-fbank's "hann" matches).
    fn hann_sqrt(n_fft: usize, hop: usize) -> Self {
        let window = (0..n_fft)
            .map(|i| {
                let a = 2.0 * std::f64::consts::PI / n_fft as f64;
                ((0.5 - 0.5 * (a * i as f64).cos()) as f32).sqrt()
            })
            .collect();
        Self { n_fft, hop, window }
    }

    fn bins(&self) -> usize {
        self.n_fft / 2 + 1
    }

    /// Reflect-pads by `n_fft / 2` on both sides. Needs more than
    /// `n_fft / 2` samples.
    fn reflect_pad(&self, x: &[f32]) -> Vec<f32> {
        let pad = self.n_fft / 2;
        let n = x.len();
        let mut out = Vec::with_capacity(n + 2 * pad);
        out.extend((1..=pad).rev().map(|i| x[i]));
        out.extend_from_slice(x);
        out.extend((0..pad).map(|i| x[n - 2 - i]));
        out
    }

    /// Frames of `bins()` complex values each.
    fn forward(&self, x: &[f32]) -> Vec<Vec<Complex32>> {
        let padded = self.reflect_pad(x);
        let num_frames = 1 + (padded.len() - self.n_fft) / self.hop;
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(self.n_fft);
        let mut input = fft.make_input_vec();
        let mut frames = Vec::with_capacity(num_frames);
        for f in 0..num_frames {
            let start = f * self.hop;
            for (k, v) in input.iter_mut().enumerate() {
                *v = padded[start + k] * self.window[k];
            }
            let mut spectrum = fft.make_output_vec();
            // Lengths come from the same plan, so this cannot fail.
            fft.process(&mut input, &mut spectrum)
                .expect("fft buffer sizes match the plan");
            frames.push(spectrum);
        }
        frames
    }

    /// Inverse of [`Stft::forward`] for a signal of `len` samples.
    fn inverse(&self, frames: &[Vec<Complex32>], len: usize) -> Vec<f32> {
        let total = self.n_fft + (frames.len().saturating_sub(1)) * self.hop;
        let mut out = vec![0.0f32; total];
        let mut norm = vec![0.0f32; total];
        let ifft = RealFftPlanner::<f32>::new().plan_fft_inverse(self.n_fft);
        let mut time = ifft.make_output_vec();
        let scale = 1.0 / self.n_fft as f32;
        for (f, frame) in frames.iter().enumerate() {
            let mut spectrum = frame.clone();
            // A real signal has no imaginary part at DC or Nyquist; the model
            // may still output one, so drop it as knf's inverse FFT does.
            spectrum[0].im = 0.0;
            let last = spectrum.len() - 1;
            spectrum[last].im = 0.0;
            ifft.process(&mut spectrum, &mut time)
                .expect("fft buffer sizes match the plan");
            let start = f * self.hop;
            for k in 0..self.n_fft {
                let w = self.window[k];
                out[start + k] += time[k] * scale * w;
                norm[start + k] += w * w;
            }
        }
        let pad = self.n_fft / 2;
        out.iter()
            .zip(&norm)
            .map(|(&s, &d)| if d != 0.0 { s / d } else { s })
            .skip(pad)
            .take(len)
            .collect()
    }
}

/// A loaded GTCRN model. Not thread-safe to run concurrently: call through a
/// lock.
pub struct GtcrnDenoiser {
    // Declared before `_env` so the session is dropped first.
    session: Session,
    _env: ort::environment::Environment,
    stft: Stft,
    cache_shapes: [Vec<i64>; 3],
}

fn meta_str(session: &Session, key: &str) -> Result<String> {
    session
        .metadata()
        .map_err(|e| anyhow!("reading GTCRN metadata: {e}"))?
        .custom(key)
        .ok_or_else(|| anyhow!("GTCRN model has no '{key}' metadata"))
}

fn meta_usize(session: &Session, key: &str) -> Result<usize> {
    meta_str(session, key)?
        .trim()
        .parse()
        .with_context(|| format!("GTCRN metadata '{key}' is not a number"))
}

fn meta_shape(session: &Session, key: &str) -> Result<Vec<i64>> {
    meta_str(session, key)?
        .split(',')
        .map(|v| {
            v.trim()
                .parse()
                .with_context(|| format!("GTCRN metadata '{key}' is not a shape"))
        })
        .collect()
}

impl GtcrnDenoiser {
    pub fn new(model_path: &Path) -> Result<Self> {
        let env = ort::init()
            .build()
            .map_err(|e| anyhow!("starting ONNX Runtime: {e}"))?;
        let session = Session::builder(&env)
            .map_err(|e| anyhow!("{e}"))?
            .with_intra_threads(1)
            .map_err(|e| anyhow!("{e}"))?
            .commit_from_file(model_path)
            .map_err(|e| anyhow!("loading GTCRN from {}: {e}", model_path.display()))?;

        let model_type = meta_str(&session, "model_type")?;
        if model_type != "gtcrn" {
            bail!("expected a gtcrn model, found '{model_type}'");
        }
        let sample_rate = meta_usize(&session, "sample_rate")?;
        if sample_rate != crate::audio_toolkit::constants::WHISPER_SAMPLE_RATE as usize {
            bail!("GTCRN model expects {sample_rate} Hz audio");
        }
        let window_type = meta_str(&session, "window_type")?;
        if window_type != "hann_sqrt" {
            bail!("unsupported GTCRN window '{window_type}'");
        }
        let n_fft = meta_usize(&session, "n_fft")?;
        let hop = meta_usize(&session, "hop_length")?;
        let win = meta_usize(&session, "window_length")?;
        if win != n_fft {
            bail!("GTCRN window length {win} differs from n_fft {n_fft}");
        }
        let cache_shapes = [
            meta_shape(&session, "conv_cache_shape")?,
            meta_shape(&session, "tra_cache_shape")?,
            meta_shape(&session, "inter_cache_shape")?,
        ];
        Ok(Self {
            session,
            _env: env,
            stft: Stft::hann_sqrt(n_fft, hop),
            cache_shapes,
        })
    }

    /// The noise-reduced signal, the same length as `samples` (16 kHz mono).
    pub fn denoise(&mut self, samples: &[f32]) -> Result<Vec<f32>> {
        if samples.len() <= self.stft.n_fft / 2 + 1 {
            return Ok(samples.to_vec());
        }
        let frames = self.stft.forward(samples);
        let bins = self.stft.bins();

        let zeros = |shape: &Vec<i64>| vec![0.0f32; shape.iter().product::<i64>() as usize];
        let mut caches: [Vec<f32>; 3] = [
            zeros(&self.cache_shapes[0]),
            zeros(&self.cache_shapes[1]),
            zeros(&self.cache_shapes[2]),
        ];

        let mut enhanced = Vec::with_capacity(frames.len());
        let mut mix = vec![0.0f32; bins * 2];
        for frame in &frames {
            for (i, c) in frame.iter().enumerate() {
                mix[2 * i] = c.re;
                mix[2 * i + 1] = c.im;
            }
            let inputs = ort::inputs![
                Tensor::from_array((vec![1i64, bins as i64, 1, 2], mix.clone()))?,
                Tensor::from_array((self.cache_shapes[0].clone(), std::mem::take(&mut caches[0])))?,
                Tensor::from_array((self.cache_shapes[1].clone(), std::mem::take(&mut caches[1])))?,
                Tensor::from_array((self.cache_shapes[2].clone(), std::mem::take(&mut caches[2])))?,
            ];
            let outputs = self.session.run(inputs)?;
            let (_, out) = outputs[0].try_extract_tensor::<f32>()?;
            enhanced.push(
                (0..bins)
                    .map(|i| Complex32::new(out[2 * i], out[2 * i + 1]))
                    .collect::<Vec<_>>(),
            );
            for (k, cache) in caches.iter_mut().enumerate() {
                let (_, next) = outputs[k + 1].try_extract_tensor::<f32>()?;
                *cache = next.to_vec();
            }
        }
        Ok(self.stft.inverse(&enhanced, samples.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_is_sixty_forty() {
        let out = blend(&[1.0, -1.0, 0.5], &[0.0, 1.0, 0.5], CLEAN_SHARE);
        let expected = [0.4, 0.2, 0.5];
        for (a, b) in out.iter().zip(expected) {
            assert!((a - b).abs() < 1e-6, "{a} != {b}");
        }
    }

    #[test]
    fn blend_keeps_original_length_and_treats_missing_as_silence() {
        let out = blend(&[1.0, 1.0, 1.0], &[1.0], 0.6);
        assert_eq!(out.len(), 3);
        assert!((out[0] - 1.0).abs() < 1e-6);
        assert!((out[2] - 0.4).abs() < 1e-6);
    }

    #[test]
    fn stft_round_trip_reconstructs_the_signal() {
        let stft = Stft::hann_sqrt(512, 256);
        let x: Vec<f32> = (0..4000)
            .map(|i| (i as f32 * 0.05).sin() * 0.5 + (i as f32 * 0.31).cos() * 0.2)
            .collect();
        let y = stft.inverse(&stft.forward(&x), x.len());
        assert_eq!(y.len(), x.len());
        let max_err = x
            .iter()
            .zip(&y)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(max_err < 1e-4, "max reconstruction error {max_err}");
    }

    #[test]
    fn reflect_pad_mirrors_without_repeating_the_edge() {
        let stft = Stft::hann_sqrt(4, 2);
        assert_eq!(
            stft.reflect_pad(&[1.0, 2.0, 3.0, 4.0]),
            vec![3.0, 2.0, 1.0, 2.0, 3.0, 4.0, 3.0, 2.0]
        );
    }

    /// Runs the bundled model end to end. Ignored by default because it
    /// needs the ONNX Runtime binaries; run with `--ignored`.
    #[test]
    #[ignore]
    fn bundled_model_keeps_length_and_reduces_noise_energy() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/models/gtcrn_simple.onnx");
        let mut d = GtcrnDenoiser::new(&path).expect("load gtcrn");
        // Deterministic white-ish noise.
        let mut seed = 12345u32;
        let noise: Vec<f32> = (0..16000)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                ((seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 0.2
            })
            .collect();
        let out = d.denoise(&noise).expect("denoise");
        assert_eq!(out.len(), noise.len());
        let energy = |v: &[f32]| v.iter().map(|s| s * s).sum::<f32>();
        assert!(energy(&out) < energy(&noise) * 0.5);
    }
}
