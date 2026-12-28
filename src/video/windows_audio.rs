use super::windows_media::{TICKS, Writer};
use std::ptr;
use windows::{
    Win32::{
        Media::Audio::*,
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance},
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
        },
    },
    core::Result,
};

pub(super) trait AudioSink {
    fn packet(&self, bytes: &[u8], time: i64, duration: i64) -> Result<()>;
}

impl AudioSink for Writer<'_> {
    fn packet(&self, bytes: &[u8], time: i64, duration: i64) -> Result<()> {
        self.audio(bytes, time, duration)
    }
}

#[derive(Debug)]
pub(super) enum PollError {
    Device(windows::core::Error),
    Encoder(windows::core::Error),
}

impl From<windows::core::Error> for PollError {
    fn from(error: windows::core::Error) -> Self {
        Self::Device(error)
    }
}

struct Input {
    capture: IAudioCaptureClient,
    client: IAudioClient,
    running: bool,
}

pub(super) struct Audio {
    input: Option<Input>,
    rate: u32,
    pub(super) channels: u32,
    frequency: i64,
    segment_start: u64,
    segment_offset: i64,
    written: i64,
    packet: Vec<u8>,
    silence: Vec<u8>,
}

impl Audio {
    pub(super) fn new(loopback: bool, rate: u32) -> Result<Self> {
        let channels = if loopback { 2 } else { 1 };
        let format = WAVEFORMATEX {
            wFormatTag: 1, // WAVE_FORMAT_PCM
            nChannels: channels as u16,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * channels * 2,
            nBlockAlign: (channels * 2) as u16,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
            | if loopback {
                AUDCLNT_STREAMFLAGS_LOOPBACK
            } else {
                0
            };
        // SAFETY: The worker initialized COM, and the PCM format is live through Initialize.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices
                .GetDefaultAudioEndpoint(if loopback { eRender } else { eCapture }, eConsole)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, TICKS / 2, 0, &format, None)?;
            let capture = client.GetService()?;
            let mut frequency = 0;
            QueryPerformanceFrequency(&mut frequency)?;
            Ok(Self {
                input: Some(Input {
                    client,
                    capture,
                    running: false,
                }),
                rate,
                channels,
                frequency,
                segment_start: 0,
                segment_offset: 0,
                written: 0,
                packet: Vec::new(),
                silence: vec![0; (rate * channels / 5) as usize],
            })
        }
    }

    pub(super) fn start(&mut self, offset: i64) -> Result<()> {
        let Some(input) = &mut self.input else {
            return Ok(());
        };
        let mut counter = 0;
        // SAFETY: The clock destination and the initialized audio client are valid.
        unsafe {
            QueryPerformanceCounter(&mut counter)?;
            input.client.Start()?;
        }
        self.segment_start =
            ((i128::from(counter) * i128::from(TICKS)) / i128::from(self.frequency)) as u64;
        self.segment_offset = offset;
        input.running = true;
        Ok(())
    }

    pub(super) fn pause(&mut self) -> Result<()> {
        if let Some(input) = &mut self.input
            && input.running
        {
            // SAFETY: The client belongs to this worker and no packet is checked out.
            unsafe {
                input.client.Stop()?;
                input.running = false;
                input.client.Reset()?;
            }
        }
        Ok(())
    }

    /// Release the capture interfaces even when Stop itself failed. Only the
    /// sample count and PCM format are needed to finish the track with silence.
    pub(super) fn disconnect(&mut self) {
        let _ = self.pause();
        self.input = None;
    }

    pub(super) fn poll(
        &mut self,
        writer: &impl AudioSink,
        now: i64,
    ) -> std::result::Result<(), PollError> {
        // Bound the packets drained at once so control commands remain responsive.
        for _ in 0..24 {
            let Some(input) = &self.input else { break };
            let (mut frames, mut flags, mut qpc) = (0, 0, 0);
            let mut data = ptr::null_mut();
            // SAFETY: WASAPI lends the buffer until ReleaseBuffer, and the
            // negotiated PCM layout fixes bytes per frame.
            unsafe {
                if input.capture.GetNextPacketSize()? == 0 {
                    break;
                }
                input.capture.GetBuffer(
                    &mut data,
                    &mut frames,
                    &mut flags,
                    None,
                    Some(&mut qpc),
                )?;
                let bytes = frames as usize * self.channels as usize * 2;
                self.packet.clear();
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    self.packet.resize(bytes, 0);
                } else {
                    self.packet
                        .extend_from_slice(std::slice::from_raw_parts(data, bytes));
                }
                input.capture.ReleaseBuffer(frames)?;
            }
            let duration = i64::from(frames) * TICKS / i64::from(self.rate);
            let timestamp = if flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 {
                now - duration
            } else {
                self.segment_offset
                    + (i128::from(qpc) - i128::from(self.segment_start))
                        .clamp(i128::from(-TICKS), i128::from(TICKS * 86_400))
                        as i64
            }
            .clamp(self.segment_offset, now.max(self.segment_offset));
            let first = timestamp * i64::from(self.rate) / TICKS;
            if first > self.written {
                self.pad(writer, first).map_err(PollError::Encoder)?;
            }
            let skipped = (self.written - first).max(0).min(i64::from(frames));
            let count = i64::from(frames) - skipped;
            if count > 0 {
                let offset = (skipped as u32 * self.channels * 2) as usize;
                self.write(writer, &self.packet[offset..], count)
                    .map_err(PollError::Encoder)?;
                self.written += count;
            }
        }
        // A disconnected input has no more packets. Use the same padding
        // as a quiet loopback device so the writer never waits for audio.
        self.pad(
            writer,
            (now - TICKS / 5).max(0) * i64::from(self.rate) / TICKS,
        )
        .map_err(PollError::Encoder)
    }

    pub(super) fn finish(&mut self, writer: &impl AudioSink, duration: i64) -> Result<()> {
        let stopped = self.pause();
        self.pad(writer, duration * i64::from(self.rate) / TICKS)?;
        stopped
    }

    fn pad(&mut self, writer: &impl AudioSink, end: i64) -> Result<()> {
        let capacity = (self.silence.len() / (self.channels as usize * 2)) as i64;
        while self.written < end {
            let count = capacity.min(end - self.written);
            let bytes = (count * i64::from(self.channels) * 2) as usize;
            self.write(writer, &self.silence[..bytes], count)?;
            self.written += count;
        }
        Ok(())
    }

    fn write(&self, writer: &impl AudioSink, bytes: &[u8], frames: i64) -> Result<()> {
        let start = self.written * TICKS / i64::from(self.rate);
        let end = (self.written + frames) * TICKS / i64::from(self.rate);
        writer.packet(bytes, start, end - start)
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.pause();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Sink {
        end: Cell<i64>,
        reject: Cell<bool>,
    }

    impl AudioSink for Sink {
        fn packet(&self, bytes: &[u8], time: i64, duration: i64) -> Result<()> {
            assert_eq!(time, self.end.get());
            assert!(duration > 0 && bytes.iter().all(|&b| b == 0));
            if self.reject.get() {
                return Err(windows::core::Error::from_hresult(
                    windows::Win32::Foundation::E_FAIL,
                ));
            }
            self.end.set(time + duration);
            Ok(())
        }
    }

    #[test]
    fn disconnected_input_pads_silence_and_reports_rejected_packets_as_encoder_errors() {
        // Half a second of real audio has already been accepted.
        let mut audio = Audio {
            input: None,
            rate: 48000,
            channels: 2,
            frequency: TICKS,
            segment_start: 0,
            segment_offset: 0,
            written: 24000,
            packet: vec![],
            silence: vec![0; 19200],
        };
        let sink = Sink {
            end: Cell::new(TICKS / 2),
            reject: Cell::new(false),
        };
        audio.poll(&sink, TICKS).unwrap();
        assert_eq!(sink.end.get(), TICKS * 4 / 5);
        audio.pause().unwrap();
        audio.start(TICKS).unwrap();
        sink.reject.set(true);
        assert!(matches!(
            audio.poll(&sink, TICKS * 2),
            Err(PollError::Encoder(_))
        ));
        assert_eq!(audio.written, 38400);
        sink.reject.set(false);
        audio.finish(&sink, TICKS).unwrap();
        assert_eq!(sink.end.get(), TICKS);
    }
}
