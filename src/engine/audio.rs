use std::collections::VecDeque;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicMood {
    Title,
    PeacefulTabhiPada,
    ArnalaRaid,
    TenYearsRevenge,
    BoatBuilding,
    OceanVoyage,
    GangalandPeace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Slash,
    HeavySlash,
    ParryClang,
    HitImpact,
    DodgeWhoosh,
    WoodChop,
    BoatHammer,
    HoeTill,
    WaterSplash,
    HarvestChime,
    Thunder,
    UiMove,
    UiConfirm,
    DialogueTick,
}

#[derive(Clone, Copy, Debug)]
struct SfxEvent {
    kind: SfxKind,
    pitch_jitter: f32,
    gain_jitter: f32,
}

#[derive(Clone, Copy, Debug)]
struct ActiveVoice {
    kind: SfxKind,
    age: f32,
    duration: f32,
    pitch: f32,
    gain: f32,
    phase: f32,
}

struct AudioShared {
    mood: MusicMood,
    music_vol: f32,
    sfx_vol: f32,
    muted: bool,
    duck_active: bool,
    sfx_queue: VecDeque<SfxEvent>,
}

pub struct AudioEngine {
    shared: Arc<Mutex<AudioShared>>,
    _stream: Option<cpal::Stream>,
    rng_seed: u32,
}

impl AudioEngine {
    pub fn new(music_vol: f32, sfx_vol: f32, muted: bool) -> Self {
        let shared = Arc::new(Mutex::new(AudioShared {
            mood: MusicMood::Title,
            music_vol,
            sfx_vol,
            muted,
            duck_active: false,
            sfx_queue: VecDeque::with_capacity(32),
        }));

        let stream = Self::try_start_stream(Arc::clone(&shared));
        if stream.is_none() {
            eprintln!("[Audio] No ALSA/cpal output device available; running cleanly in silent mode.");
        }

        Self {
            shared,
            _stream: stream,
            rng_seed: 0x1337_cafe,
        }
    }

    pub fn set_mood(&self, mood: MusicMood) {
        if let Ok(mut s) = self.shared.lock() {
            s.mood = mood;
        }
    }

    pub fn set_mix(&self, music_vol: f32, sfx_vol: f32, muted: bool, duck_active: bool) {
        if let Ok(mut s) = self.shared.lock() {
            s.music_vol = music_vol.clamp(0.0, 1.0);
            s.sfx_vol = sfx_vol.clamp(0.0, 1.0);
            s.muted = muted;
            s.duck_active = duck_active;
        }
    }

    pub fn play_sfx(&mut self, kind: SfxKind) {
        // Small pitch/volume jitter prevents "machine-gun" repetition (audio-design skill)
        self.rng_seed = self.rng_seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let r1 = ((self.rng_seed >> 16) as f32 / 65535.0) * 2.0 - 1.0;
        self.rng_seed = self.rng_seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let r2 = ((self.rng_seed >> 16) as f32 / 65535.0) * 2.0 - 1.0;

        let pitch_jitter = 1.0 + r1 * 0.06;
        let gain_jitter = 1.0 + r2 * 0.14;

        if let Ok(mut s) = self.shared.lock() {
            if s.sfx_queue.len() < 24 {
                s.sfx_queue.push_back(SfxEvent {
                    kind,
                    pitch_jitter,
                    gain_jitter,
                });
            }
        }
    }

    fn try_start_stream(shared: Arc<Mutex<AudioShared>>) -> Option<cpal::Stream> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let sample_rate = supported.sample_rate().0 as f32;
        let channels = supported.channels() as usize;
        let cfg: cpal::StreamConfig = supported.into();

        let mut synth = SynthState::new(sample_rate);
        let err_fn = |err| eprintln!("[Audio] Stream error: {err}");

        let stream = match device.default_output_config().ok()?.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &cfg,
                move |data: &mut [f32], _| {
                    fill_buffer_f32(data, channels, &shared, &mut synth);
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &cfg,
                move |data: &mut [i16], _| {
                    let mut tmp = vec![0.0_f32; data.len()];
                    fill_buffer_f32(&mut tmp, channels, &shared, &mut synth);
                    for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                        *dst = (src.clamp(-1.0, 1.0) * 32767.0) as i16;
                    }
                },
                err_fn,
                None,
            ),
            _ => return None,
        }
        .ok()?;

        stream.play().ok()?;
        Some(stream)
    }
}

struct SynthState {
    sample_rate: f32,
    time: f64,
    duck_gain: f32,
    voices: Vec<ActiveVoice>,
    noise_state: u32,
    surf_lp: f32,
}

impl SynthState {
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            time: 0.0,
            duck_gain: 1.0,
            voices: Vec::with_capacity(24),
            noise_state: 0x9e37_79b9,
            surf_lp: 0.0,
        }
    }

    fn next_noise(&mut self) -> f32 {
        self.noise_state = self
            .noise_state
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        ((self.noise_state >> 16) as f32 / 32768.0) - 1.0
    }
}

fn fill_buffer_f32(
    data: &mut [f32],
    channels: usize,
    shared: &Arc<Mutex<AudioShared>>,
    synth: &mut SynthState,
) {
    let (mood, music_slider, sfx_slider, muted, duck_active, pending) = {
        if let Ok(mut s) = shared.lock() {
            let drained: Vec<SfxEvent> = s.sfx_queue.drain(..).collect();
            (s.mood, s.music_vol, s.sfx_vol, s.muted, s.duck_active, drained)
        } else {
            return;
        }
    };

    for ev in pending {
        if synth.voices.len() < 24 {
            let duration = match ev.kind {
                SfxKind::ParryClang => 0.48,
                SfxKind::Thunder => 1.40,
                SfxKind::HarvestChime => 0.42,
                SfxKind::WaterSplash => 0.30,
                SfxKind::DialogueTick => 0.045,
                SfxKind::UiMove | SfxKind::UiConfirm => 0.12,
                _ => 0.22,
            };
            synth.voices.push(ActiveVoice {
                kind: ev.kind,
                age: 0.0,
                duration,
                pitch: ev.pitch_jitter,
                gain: ev.gain_jitter,
                phase: 0.0,
            });
        }
    }

    if muted {
        data.fill(0.0);
        return;
    }

    // Squared slider-to-amplitude curve per audio-design skill
    let music_gain_base = music_slider * music_slider;
    let sfx_gain_base = sfx_slider * sfx_slider;
    let dt = 1.0 / synth.sample_rate;
    let duck_target = if duck_active { 0.32 } else { 1.0 };

    for frame in data.chunks_mut(channels.max(1)) {
        synth.duck_gain += (duck_target - synth.duck_gain) * (dt * 6.0).min(1.0);
        let t = synth.time as f32;
        let white = synth.next_noise();
        synth.surf_lp += (white - synth.surf_lp) * 0.015;

        let music = render_music(mood, t, synth.surf_lp) * music_gain_base * synth.duck_gain;

        let mut sfx = 0.0_f32;
        for v in &mut synth.voices {
            sfx += render_voice(v, dt, white);
            v.age += dt;
        }
        synth.voices.retain(|v| v.age < v.duration);
        sfx *= sfx_gain_base;

        // Soft limiter to protect headroom below -1 dBFS
        let mixed = ((music * 0.38 + sfx * 0.55) * 0.85).tanh();
        for ch in frame.iter_mut() {
            *ch = mixed;
        }
        synth.time += dt as f64;
    }
}

fn render_music(mood: MusicMood, t: f32, surf_noise: f32) -> f32 {
    // Modal Nordic scales (Hz)
    let (bpm, scale, drone_hz, drum_amt, surf_amt): (f32, [f32; 8], f32, f32, f32) = match mood {
        MusicMood::Title => (76.0, [146.83, 174.61, 220.0, 261.63, 293.66, 329.63, 349.23, 220.0], 73.42, 0.20, 0.22),
        MusicMood::PeacefulTabhiPada => (84.0, [293.66, 329.63, 349.23, 440.0, 523.25, 440.0, 392.0, 329.63], 146.83, 0.05, 0.14),
        MusicMood::ArnalaRaid => (136.0, [146.83, 155.56, 174.61, 220.0, 233.08, 220.0, 174.61, 130.81], 73.42, 0.72, 0.08),
        MusicMood::TenYearsRevenge => (116.0, [146.83, 174.61, 207.65, 220.0, 261.63, 220.0, 196.0, 164.81], 73.42, 0.45, 0.05),
        MusicMood::BoatBuilding => (96.0, [220.0, 246.94, 277.18, 329.63, 392.0, 329.63, 293.66, 246.94], 110.0, 0.22, 0.20),
        MusicMood::OceanVoyage => (108.0, [196.0, 246.94, 293.66, 329.63, 392.0, 329.63, 293.66, 220.0], 98.0, 0.34, 0.46),
        MusicMood::GangalandPeace => (78.0, [392.0, 440.0, 493.88, 587.33, 659.25, 587.33, 493.88, 440.0], 196.0, 0.04, 0.10),
    };

    let beat_len = 60.0 / bpm;
    let beat_pos = t / beat_len;
    let step = (beat_pos.floor() as usize) % scale.len();
    let frac = beat_pos.fract();

    // Plucked Nordic harp / lyre note
    let freq = scale[step];
    let env = (-frac * 4.5).exp() * (frac * 35.0).min(1.0);
    let harp = ((t * freq * TAU).sin() + 0.35 * (t * freq * 2.0 * TAU).sin()) * env * 0.42;

    // Warm bowed tagelharpa drone (5th + root)
    let vib = 1.0 + 0.003 * (t * 4.2).sin();
    let drone = ((t * drone_hz * vib * TAU).sin() * 0.55
        + (t * drone_hz * 1.498 * TAU).sin() * 0.25)
        * 0.35;

    // Frame drum beat
    let drum_env = (-frac * 14.0).exp();
    let hit_accent = if step % 2 == 0 { 1.0 } else { 0.45 };
    let drum = (t * (68.0 - frac * 22.0) * TAU).sin() * drum_env * drum_amt * hit_accent;

    // Rolling coastal / ocean surf swell
    let swell = 0.55 + 0.45 * (t * 0.42).sin();
    let surf = surf_noise * surf_amt * swell;

    harp + drone + drum + surf
}

fn render_voice(v: &mut ActiveVoice, dt: f32, white: f32) -> f32 {
    let u = (v.age / v.duration).clamp(0.0, 1.0);
    let env = (1.0 - u) * (1.0 - u);

    let sig = match v.kind {
        SfxKind::Slash => {
            let sweep = 420.0 * (1.0 - u * 0.7) * v.pitch;
            v.phase += sweep * dt;
            (v.phase * TAU).sin() * 0.3 + white * 0.65 * env
        }
        SfxKind::HeavySlash => {
            let sweep = 280.0 * (1.0 - u * 0.75) * v.pitch;
            v.phase += sweep * dt;
            (v.phase * TAU).sin() * 0.45 + white * 0.75 * env
        }
        SfxKind::ParryClang => {
            // FM metallic blade ring
            let f1 = 1120.0 * v.pitch;
            let f2 = 1690.0 * v.pitch;
            let mod_sig = (v.age * f2 * TAU).sin() * 2.2 * (1.0 - u);
            (v.age * f1 * TAU + mod_sig).sin() * 0.65 + (v.age * 2410.0 * TAU).sin() * 0.35
        }
        SfxKind::HitImpact => {
            let f = 145.0 * (1.0 - u * 0.65) * v.pitch;
            (v.age * f * TAU).sin() * 0.85 + white * 0.35 * (1.0 - u).powi(3)
        }
        SfxKind::DodgeWhoosh => white * 0.45 * (u * 6.0).min(1.0),
        SfxKind::WoodChop | SfxKind::BoatHammer => {
            let f = if matches!(v.kind, SfxKind::BoatHammer) { 380.0 } else { 210.0 } * v.pitch;
            (v.age * f * TAU).sin() * 0.7 + (v.age * f * 2.4 * TAU).sin() * 0.25
        }
        SfxKind::HoeTill => white * 0.5 * (1.0 - u) + (v.age * 130.0 * TAU).sin() * 0.45,
        SfxKind::WaterSplash => white * 0.65 * (0.4 + 0.6 * (v.age * 35.0).sin().abs()),
        SfxKind::HarvestChime => {
            let f1 = 587.33 * v.pitch;
            let f2 = 880.0 * v.pitch;
            ((v.age * f1 * TAU).sin() + (v.age * f2 * TAU).sin()) * 0.45
        }
        SfxKind::Thunder => {
            let rumble = (v.age * 52.0 * TAU).sin() * 0.4 + white * 0.75;
            rumble * (0.5 + 0.5 * (v.age * 7.0).sin())
        }
        SfxKind::UiMove => (v.age * 540.0 * v.pitch * TAU).sin() * 0.35,
        SfxKind::UiConfirm => {
            let f = if u < 0.45 { 523.25 } else { 659.25 };
            (v.age * f * v.pitch * TAU).sin() * 0.45
        }
        SfxKind::DialogueTick => (v.age * 780.0 * v.pitch * TAU).sin() * 0.22,
    };

    sig * env * v.gain
}
