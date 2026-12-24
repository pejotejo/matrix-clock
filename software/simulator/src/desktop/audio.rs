use std::{
    error::Error,
    sync::{Arc, Mutex},
};

use clock::{Playback, Player};
use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

pub struct Speaker {
    _stream: Stream,
    command: Arc<Mutex<Option<Playback>>>,
}

impl Speaker {
    pub fn open() -> Result<Self, Box<dyn Error>> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("no audio output device")?;
        let output = device.default_output_config()?;
        let command = Arc::new(Mutex::new(None));
        let build = match output.sample_format() {
            SampleFormat::F32 => stream::<f32>,
            SampleFormat::I16 => stream::<i16>,
            SampleFormat::U16 => stream::<u16>,
            SampleFormat::I32 => stream::<i32>,
            SampleFormat::F64 => stream::<f64>,
            format => return Err(format!("unsupported audio format {format}").into()),
        };
        let stream = build(&device, &output.config(), Arc::clone(&command))?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            command,
        })
    }

    pub fn play(&self, audio: Option<Playback>) {
        *self.command.lock().unwrap() = audio;
    }
}

fn stream<T: SizedSample + FromSample<i16>>(
    device: &Device,
    config: &StreamConfig,
    command: Arc<Mutex<Option<Playback>>>,
) -> Result<Stream, cpal::BuildStreamError> {
    let channels = usize::from(config.channels);
    let mut player = Player::new(config.sample_rate.0);
    let mut volume = 0;
    device.build_output_stream(
        config,
        move |samples: &mut [T], _| {
            // Never wait on the UI thread in the audio callback.
            if let Ok(command) = command.try_lock() {
                volume = command.as_ref().map_or(0, |play| i32::from(play.volume));
                player.set(command.clone());
            }
            for frame in samples.chunks_exact_mut(channels) {
                // Keep desktop playback at its original 20% full-scale ceiling.
                let sample = i32::from(player.sample()) * volume / 50;
                frame.fill(T::from_sample(sample as i16));
            }
        },
        |error| eprintln!("Speaker output failed: {error}"),
        None,
    )
}
