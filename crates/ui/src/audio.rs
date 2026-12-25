//! Sounds for the Tests tab, through the default Windows output and so through Equalizer APO: the test tone, and the two
//! alternating noise bands of EQ by ear.

use crate::{overlay::Overlay, session::Session};
use leptos::leptos_dom::helpers::IntervalHandle;
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen::JsValue;
use web_sys::{AudioBuffer, AudioContext, AudioNode, BiquadFilterNode, BiquadFilterType, GainNode, OscillatorNode, OscillatorType};

/// Seconds of noise before it repeats.
const NOISE_LENGTH: f64 = 8.0;
/// A narrow band has a small part of the noise's power.
const NARROW_GAIN: f64 = 3.0;
const THIRD_OCTAVE_Q: f32 = 4.32;
const OCTAVE_Q: f32 = 1.414;

/// dB to a factor.
fn gain_of(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Pink noise by Paul Kellet's filter. `random` gives numbers from 0 to 1.
fn pink(n: usize, mut random: impl FnMut() -> f64) -> Vec<f32> {
    let mut b = [0.0; 7];
    let sample = |_| {
        let w = random() * 2.0 - 1.0;
        b[0] = 0.99886 * b[0] + w * 0.0555179;
        b[1] = 0.99332 * b[1] + w * 0.0750759;
        b[2] = 0.969 * b[2] + w * 0.153852;
        b[3] = 0.8665 * b[3] + w * 0.3104856;
        b[4] = 0.55 * b[4] + w * 0.5329522;
        b[5] = -0.7616 * b[5] - w * 0.016898;
        let v = (b.iter().sum::<f64>() + w * 0.5362) * 0.11;
        b[6] = w * 0.115926;
        v as f32
    };
    (0..n).map(sample).collect()
}
fn noise(ctx: &AudioContext) -> Result<AudioBuffer, JsValue> {
    let rate = ctx.sample_rate();
    let n = (f64::from(rate) * NOISE_LENGTH) as usize;
    // xorshift: calling Math.random for every sample would take long
    let mut x = (js_sys::Math::random() * 4e9) as u64 | 1;
    let random = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 / (1u64 << 53) as f64
    };
    let buffer = ctx.create_buffer(1, n as u32, rate)?;
    buffer.copy_to_channel(&pink(n, random), 0)?;
    Ok(buffer)
}
/// Endless noise, already playing.
fn play_noise(ctx: &AudioContext, buffer: &AudioBuffer) -> Result<AudioNode, JsValue> {
    let source = ctx.create_buffer_source()?;
    source.set_buffer(Some(buffer));
    source.set_loop(true);
    source.start()?;
    Ok(source.into())
}
/// Two equal band-pass filters in a row.
fn band_pass(ctx: &AudioContext, from: &AudioNode, f: f64, q: f32) -> Result<[BiquadFilterNode; 2], JsValue> {
    let filter = || {
        let b = ctx.create_biquad_filter()?;
        b.set_type(BiquadFilterType::Bandpass);
        b.frequency().set_value(f as f32);
        b.q().set_value(q);
        Ok::<_, JsValue>(b)
    };
    let filters = [filter()?, filter()?];
    from.connect_with_audio_node(&filters[0])?;
    filters[0].connect_with_audio_node(&filters[1])?;
    Ok(filters)
}

// ---------------- test tone ----------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Sine,
    Pink,
    Octave,
    ThirdOctave,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Both,
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneSettings {
    pub sound: Sound,
    pub side: Side,
    pub freq: f64,
    /// dBFS.
    pub level: f64,
}
impl ToneSettings {
    fn gain(&self) -> f32 {
        let narrow = matches!(self.sound, Sound::Octave | Sound::ThirdOctave);
        (gain_of(self.level.min(-6.0)) * if narrow { NARROW_GAIN } else { 1.0 }) as f32
    }
}

/// The time constant of fading in and out, in seconds, and when a fade is over.
const FADE: f64 = 0.008;
const FADED: Duration = Duration::from_millis(60);

struct Player {
    ctx: AudioContext,
    level: GainNode,
    sine: Option<OscillatorNode>,
    filters: Vec<BiquadFilterNode>,
}
impl Player {
    fn start(t: &ToneSettings) -> Result<Self, JsValue> {
        let ctx = AudioContext::new()?;
        let level = ctx.create_gain()?;
        level.gain().set_value(0.0); // fades in: sweeping starts and stops it all the time
        level.gain().set_target_at_time(t.gain(), ctx.current_time(), FADE)?;
        let (mut sine, mut filters) = (None, Vec::new());
        if t.sound == Sound::Sine {
            let o = ctx.create_oscillator()?;
            o.set_type(OscillatorType::Sine);
            o.frequency().set_value(t.freq as f32);
            o.connect_with_audio_node(&level)?;
            o.start()?;
            sine = Some(o);
        } else {
            let source = play_noise(&ctx, &noise(&ctx)?)?;
            match t.sound {
                Sound::Octave => filters.extend(band_pass(&ctx, &source, t.freq, OCTAVE_Q)?),
                Sound::ThirdOctave => filters.extend(band_pass(&ctx, &source, t.freq, THIRD_OCTAVE_Q)?),
                _ => {}
            }
            let last: &AudioNode = filters.last().map_or(&source, |f| f.as_ref());
            last.connect_with_audio_node(&level)?;
        }
        let sides = ctx.create_channel_merger_with_number_of_inputs(2)?;
        if t.side != Side::Right {
            level.connect_with_audio_node_and_output_and_input(&sides, 0, 0)?;
        }
        if t.side != Side::Left {
            level.connect_with_audio_node_and_output_and_input(&sides, 0, 1)?;
        }
        sides.connect_with_audio_node(&ctx.destination())?;
        Ok(Player { ctx, level, sine, filters })
    }
    /// Glide to a new frequency and level, without clicks.
    fn follow(&self, t: &ToneSettings) {
        let now = self.ctx.current_time();
        let _ = self.level.gain().set_target_at_time(t.gain(), now, 0.03);
        for f in self.sine.iter().map(|o| o.frequency()).chain(self.filters.iter().map(|b| b.frequency())) {
            let _ = f.set_target_at_time(t.freq as f32, now, 0.02);
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.level.gain().set_target_at_time(0.0, self.ctx.current_time(), FADE);
        let ctx = self.ctx.clone();
        set_timeout(
            move || {
                let _ = ctx.close();
            },
            FADED,
        );
    }
}

/// The test tone. It keeps playing, and keeps its settings, while another tab is open.
#[derive(Clone, Copy)]
pub struct Tone {
    session: Session,
    overlay: Overlay,
    pub settings: RwSignal<ToneSettings>,
    pub playing: RwSignal<bool>,
    player: StoredValue<Option<Player>, LocalStorage>,
}
impl Tone {
    /// Call once, inside the app's root component.
    pub fn new(session: Session, overlay: Overlay) -> Self {
        let settings = ToneSettings { sound: Sound::Sine, side: Side::Both, freq: 1000.0, level: -30.0 };
        let t = Tone { session, overlay, settings: RwSignal::new(settings), playing: RwSignal::new(false), player: StoredValue::new_local(None) };
        provide_context(t);
        t
    }
    pub fn get() -> Self {
        expect_context()
    }
    pub fn start(self) {
        self.player.set_value(None);
        match Player::start(&self.settings.get_untracked()) {
            Ok(p) => {
                self.player.set_value(Some(p));
                self.playing.set(true);
            }
            Err(_) => {
                self.playing.set(false);
                self.overlay.toast("The sound could not be played");
            }
        }
        self.show();
    }
    pub fn stop(self) {
        self.player.set_value(None);
        self.playing.set(false);
        self.show();
    }
    pub fn toggle(self) {
        if self.playing.get_untracked() { self.stop() } else { self.start() }
    }
    /// Start sweeping from this frequency. Full-band noise has none, so that becomes a sine.
    pub fn sweep_from(self, f: f64) {
        self.settings.update(|t| {
            t.freq = f;
            if t.sound == Sound::Pink {
                t.sound = Sound::Sine;
            }
        });
        self.start();
    }
    /// Another sound or side: a playing tone starts again.
    pub fn restart_with(self, f: impl FnOnce(&mut ToneSettings)) {
        self.settings.update(f);
        if self.playing.get_untracked() {
            self.start();
        }
    }
    /// Another frequency or level.
    pub fn glide(self, f: impl FnOnce(&mut ToneSettings)) {
        self.settings.update(f);
        self.player.with_value(|p| p.iter().for_each(|p| p.follow(&self.settings.get_untracked())));
        self.show();
    }
    /// The line on the graph.
    fn show(self) {
        let t = self.settings.get_untracked();
        let line = (self.playing.get_untracked() && t.sound != Sound::Pink).then_some(t.freq);
        if self.session.state.with_untracked(|s| s.live.tone != line) {
            self.session.state.update(|s| s.live.tone = line);
        }
    }
}

// ---------------- EQ by ear ----------------

/// One round: the reference sound, a gap, the test sound, a gap. In seconds.
const CYCLE: f64 = 1.7;
const ON: f64 = 0.55;
const GAP: f64 = 0.25;
const RAMP: f64 = 0.03;
/// How far ahead sounds are scheduled, and how often that is topped up.
const AHEAD: f64 = 2.0;
const TOP_UP: Duration = Duration::from_millis(250);

/// A reference and a test sound, taking turns.
pub struct Pair {
    ctx: AudioContext,
    reference: GainNode,
    test: GainNode,
    filters: [BiquadFilterNode; 2],
    test_gain: f64,
    timer: Option<IntervalHandle>,
}
impl Pair {
    pub fn new(level: f64, reference: f64, test: f64) -> Result<Self, JsValue> {
        let ctx = AudioContext::new()?;
        let out = ctx.create_gain()?;
        out.gain().set_value((gain_of(level.min(-12.0)) * NARROW_GAIN) as f32);
        out.connect_with_audio_node(&ctx.destination())?;
        let buffer = noise(&ctx)?;
        // silent until scheduled
        let band = |f| {
            let filters = band_pass(&ctx, &play_noise(&ctx, &buffer)?, f, THIRD_OCTAVE_Q)?;
            let gain = ctx.create_gain()?;
            gain.gain().set_value(0.0);
            filters[1].connect_with_audio_node(&gain)?;
            gain.connect_with_audio_node(&out)?;
            Ok::<_, JsValue>((gain, filters))
        };
        let ((reference, _), (test, filters)) = (band(reference)?, band(test)?);
        Ok(Pair { ctx, reference, test, filters, test_gain: 1.0, timer: None })
    }
    pub fn play(&mut self) {
        if self.timer.is_some() {
            return;
        }
        let _ = self.ctx.resume();
        let (ctx, reference, test, gain) = (self.ctx.clone(), self.reference.clone(), self.test.clone(), self.test_gain);
        let next = std::cell::Cell::new(ctx.current_time() + 0.1);
        let schedule = move || {
            while next.get() < ctx.current_time() + AHEAD {
                pulse(&reference, next.get(), 1.0);
                pulse(&test, next.get() + ON + GAP, gain);
                next.set(next.get() + CYCLE);
            }
        };
        schedule();
        self.timer = set_interval_with_handle(schedule, TOP_UP).ok();
    }
    pub fn stop(&mut self) {
        if let Some(t) = self.timer.take() {
            t.clear();
        }
        for g in [&self.reference, &self.test] {
            let _ = g.gain().cancel_scheduled_values(0.0);
            let _ = g.gain().set_value_at_time(0.0, self.ctx.current_time());
        }
    }
    /// The test sound's frequency and level. The pattern starts again, so the change is heard at once.
    pub fn set(&mut self, f: f64, db: f64) {
        for b in &self.filters {
            let _ = b.frequency().set_value_at_time(f as f32, self.ctx.current_time());
        }
        self.test_gain = gain_of(db);
        if self.timer.is_some() {
            self.stop();
            self.play();
        }
    }
}
fn pulse(g: &GainNode, t: f64, gain: f64) {
    let (p, v) = (g.gain(), gain as f32);
    let _ = p.set_value_at_time(0.0, t);
    let _ = p.linear_ramp_to_value_at_time(v, t + RAMP);
    let _ = p.set_value_at_time(v, t + ON - RAMP);
    let _ = p.linear_ramp_to_value_at_time(0.0, t + ON);
}
impl Drop for Pair {
    fn drop(&mut self) {
        self.stop();
        let _ = self.ctx.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_stays_in_range() {
        let mut x = 7u32;
        let n = pink(48000, || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(x) / f64::from(u32::MAX)
        });
        let (peak, power) = n.iter().fold((0f32, 0f32), |(p, s), v| (p.max(v.abs()), s + v * v));
        assert!(peak < 1.0 && power / 48000.0 > 1e-4, "peak {peak}, power {power}");
    }
}
