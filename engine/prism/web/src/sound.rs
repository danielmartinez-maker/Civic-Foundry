//! Plays what the city sounds like.

use js_sys::Float32Array;
use prism_game::scene::camera::Point;
use prism_game::sound::captions::captions;
use prism_game::sound::synth::{LENGTH, RATE, round_of};
use prism_game::sound::{GROUPS, Group, LAYERS, Levels, Mix, Volume, mix, sources};
use wasm_bindgen::JsValue;
use web_sys::{AudioContext, AudioContextState, GainNode, StereoPannerNode};

use crate::app::App;
use crate::{menu, page, storage};

/// How often sounds follow the city.
const PACE_MS: f64 = 200.0;
/// How long changes take, about, so that nothing clicks.
const FADE_SECONDS: f64 = 0.25;
/// How long captions stay at least, so that players can read them.
const CAPTION_MS: f64 = 1_500.0;
const CAPTION: &str = ".sound-caption";

struct Channel {
    gain: GainNode,
    side: StereoPannerNode,
}

/// What makes the sound in the browser.
struct Speaker {
    context: AudioContext,
    channels: Vec<Channel>,
}

impl Speaker {
    fn new() -> Result<Self, JsValue> {
        let context = AudioContext::new()?;
        let channels = LAYERS.iter().map(|&layer| {
            let buffer = context.create_buffer(1, LENGTH as u32, RATE as f32)?;
            // Browsers take no samples from memory that a thread shares.
            let samples = Float32Array::from(round_of(layer).as_slice());
            buffer.copy_to_channel_with_f32_array(&samples, 0)?;
            let source = context.create_buffer_source()?;
            source.set_buffer(Some(&buffer));
            source.set_loop(true);
            let (gain, side) = (context.create_gain()?, context.create_stereo_panner()?);
            gain.gain().set_value(0.0);
            source.connect_with_audio_node(&gain)?;
            gain.connect_with_audio_node(&side)?;
            side.connect_with_audio_node(&context.destination())?;
            source.start()?;
            Ok(Channel { gain, side })
        });
        let channels: Result<_, JsValue> = channels.collect();
        Ok(Self {
            channels: channels?,
            context,
        })
    }

    fn follow(&self, mix: &Mix, gain: f64) -> Result<(), JsValue> {
        let now = self.context.current_time();
        for (channel, voice) in self.channels.iter().zip(mix) {
            let volume = (voice.volume * gain) as f32;
            let (loud, side) = (channel.gain.gain(), channel.side.pan());
            loud.set_target_at_time(volume, now, FADE_SECONDS)?;
            side.set_target_at_time(voice.side as f32, now, FADE_SECONDS)?;
        }
        Ok(())
    }
}

/// There is no speaker until the player wants sounds.
#[derive(Default)]
pub struct Sound {
    volume: Volume,
    levels: Levels,
    speaker: Option<Speaker>,
    /// What can be heard, or could be if the sound was on.
    mix: Mix,
    next_ms: f64,
    has_captions: bool,
    next_caption_ms: f64,
}

impl Sound {
    pub fn new(volume: Volume, levels: Levels, has_captions: bool) -> Self {
        Self {
            volume,
            levels,
            has_captions,
            ..Self::default()
        }
    }

    pub fn volume(&self) -> Volume {
        self.volume
    }

    pub fn show_choices(&self) {
        page::set_value("#volume", self.volume.id());
        if self.has_captions {
            page::set_value("#sound-captions", storage::SHOWN);
        }
        for group in GROUPS {
            let list = format!(r#"[data-sound-group="{}"]"#, group.id());
            page::set_value(&list, self.levels.of(group).id());
        }
    }

    /// Browsers only let pages make sounds after a click or a key, so each of them asks.
    pub fn wake(&mut self) {
        if self.volume == Volume::Off {
            return;
        }
        if self.speaker.is_none() {
            match Speaker::new() {
                Ok(speaker) => self.speaker = Some(speaker),
                Err(error) => {
                    web_sys::console::warn_1(&error);
                    self.volume = Volume::Off;
                    return;
                }
            }
        }
        if let Some(it) = &self.speaker
            && it.context.state() == AudioContextState::Suspended
        {
            let _ = it.context.resume();
        }
    }

    /// Nobody wants to hear a page that they do not see.
    pub fn follow_page(&mut self) {
        if let Some(it) = &self.speaker {
            let _ = if page::document().hidden() {
                it.context.suspend()
            } else {
                it.context.resume()
            };
        }
    }

    fn choose(&mut self, volume: Volume) {
        self.volume = volume;
        self.next_ms = 0.0;
        if volume == Volume::Off {
            if let Some(it) = self.speaker.take() {
                let _ = it.context.close();
            }
            self.mix = Mix::default();
        }
        self.wake();
    }

    /// For tests.
    pub fn numbers(&self) -> serde_json::Value {
        let context = self.speaker.as_ref().map(|it| it.context.state());
        let voices = LAYERS.iter().zip(&self.mix);
        let voices = voices.map(|(layer, it)| {
            let voice = serde_json::json!({ "volume": it.volume, "side": it.side });
            (layer.name().to_owned(), voice)
        });
        serde_json::json!({
            "volume": self.volume.id(),
            "isPlaying": context == Some(AudioContextState::Running),
            "voices": serde_json::Value::Object(voices.collect()),
        })
    }
}

impl App {
    pub fn choose_volume(&mut self, id: &str) {
        self.sound.choose(Volume::of_id(id).unwrap_or_default());
        // Without sound in this browser, it stays off.
        let volume = self.sound.volume();
        page::set_value("#volume", volume.id());
        storage::keep_volume(volume);
    }

    pub fn show_sound_captions(&mut self, is_shown: bool) {
        self.sound.has_captions = is_shown;
        self.sound.next_ms = 0.0;
        self.sound.next_caption_ms = 0.0;
        if !is_shown {
            page::set_hidden(CAPTION, true);
        }
        storage::keep_sound_captions(is_shown);
    }

    /// How loud one kind of sound is.
    pub fn choose_sound_level(&mut self, group: Group, id: &str) {
        let volume = Volume::of_id(id).unwrap_or(Volume::Loud);
        self.sound.levels.set(group, volume);
        self.sound.next_ms = 0.0;
        storage::keep_sound_level(group, volume);
    }

    /// Lets sounds follow what is on the screen. It is quiet while the city stands still.
    pub fn play_sounds(&mut self, time: f64) {
        let is_wanted = self.sound.speaker.is_some() || self.sound.has_captions;
        if !is_wanted || time < self.sound.next_ms {
            return;
        }
        self.sound.next_ms = time + PACE_MS;
        let is_quiet = self.is_broken || self.city.speed() == 0.0 || menu::is_menu_open();
        let mix = if is_quiet {
            Mix::default()
        } else {
            self.sound.levels.apply(self.listen())
        };
        self.sound.mix = mix;
        if self.sound.has_captions && time >= self.sound.next_caption_ms {
            self.sound.next_caption_ms = time + CAPTION_MS;
            page::write(CAPTION, &captions(&mix));
            page::set_hidden(CAPTION, false);
        }
        let gain = self.sound.volume.gain();
        let followed = self.sound.speaker.as_ref().map(|it| it.follow(&mix, gain));
        if let Some(Err(error)) = followed {
            web_sys::console::warn_1(&error);
        }
    }

    fn listen(&self) -> Mix {
        let all = sources(&self.city, self.show.walkers());
        if let (Some(find), Some(zoom)) = (self.solid_finder(), self.solid_nearness()) {
            return mix(&self.city, &all, find, zoom);
        }
        let (camera, lay, middle) = (&self.show.camera, self.lay(), self.middle());
        let find = |at: Point| {
            let at = camera.on_screen(at, lay);
            Some((at.x / middle.x - 1.0, at.y / middle.y - 1.0))
        };
        mix(&self.city, &all, find, camera.zoom())
    }
}
