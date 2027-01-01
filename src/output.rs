//! Output tracks: how a finished line becomes a file. Each profile has a name, and the default one is used by the Studio and by agents.
use crate::app::{dati, leggi_json, scrivi};
use crate::audio::{self, SR};
use crate::tr;
use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::num::{NonZeroU8, NonZeroU32};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Mp3,
    Opus,
    Ogg,
    Flac,
    Wav,
}
impl Format {
    pub fn parse(s: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(s.to_lowercase())).ok()
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Opus => "opus",
            Self::Ogg => "ogg",
            Self::Flac => "flac",
            Self::Wav => "wav",
        }
    }
    pub fn mime(self) -> &'static str {
        match self {
            Self::Mp3 => "audio/mpeg",
            Self::Opus | Self::Ogg => "audio/ogg",
            Self::Flac => "audio/flac",
            Self::Wav => "audio/wav",
        }
    }
}

/// How much work goes into a recording: fewer steps take less time, and cost some cleanliness and likeness.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Production {
    /// To hear a script in a hurry: one take for each line, and nobody checks the words.
    Draft,
    Quick,
    /// What each voice and tone is set to.
    #[default]
    Voice,
    Best,
}
impl Production {
    pub fn parse(s: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(s.to_lowercase())).ok()
    }
    /// The steps to use where the voice would use `own`.
    pub fn steps(self, own: usize) -> usize {
        match self {
            Self::Draft => own.min(4),
            Self::Quick => own.min(6),
            Self::Voice => own,
            Self::Best => own.max(24),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Output {
    pub name: String,
    /// Left out when it is the usual one, so that files made before it existed are still recognised.
    #[serde(skip_serializing_if = "is_usual")]
    pub production: Production,
    pub format: Format,
    /// Kilobits per second, for MP3, Opus and Ogg Vorbis.
    pub bitrate: u32,
    /// Opus only: the bitrate follows the voice instead of staying fixed.
    pub variable: bool,
    /// Opus always declares 48000.
    pub sample_rate: u32,
    pub channels: u8,
    /// WAV and FLAC: 16 or 24.
    pub bits: u8,
    /// LUFS.
    pub loudness: f64,
    /// Highest level, in dB below full scale.
    pub peak: f64,
    pub silence_before: f64,
    pub silence_after: f64,
    pub fade_in: f64,
    pub fade_out: f64,
}
fn is_usual(p: &Production) -> bool {
    *p == Production::Voice
}
impl Default for Output {
    fn default() -> Self {
        Self {
            name: "Everywhere".into(), production: Production::Voice, format: Format::Mp3, bitrate: 96, variable: true, sample_rate: 44_100, channels: 1, bits: 16,
            loudness: -16.0, peak: -1.0, silence_before: 0.0, silence_after: 0.0, fade_in: 0.0, fade_out: 0.0,
        }
    }
}

pub const SAMPLE_RATES: [u32; 7] = [8_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000];
const MP3_BITRATES: [u32; 14] = [8, 16, 24, 32, 40, 48, 64, 80, 96, 112, 128, 160, 192, 320];

impl Output {
    pub fn checked(mut self) -> Self {
        fn within(v: &mut f64, min: f64, max: f64, base: f64) {
            *v = if v.is_finite() { v.clamp(min, max) } else { base };
        }
        self.name = self.name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
        self.sample_rate = *SAMPLE_RATES.iter().min_by_key(|r| r.abs_diff(self.sample_rate)).unwrap();
        self.channels = self.channels.clamp(1, 2);
        self.bits = if self.bits >= 24 { 24 } else { 16 };
        self.bitrate = match self.format {
            Format::Mp3 => {
                // LAME accepts high bitrates only at 32 kHz or more, and very low ones only below.
                let (min, max) = if self.sample_rate >= 32_000 { (32, 320) } else { (8, if self.sample_rate < 16_000 { 64 } else { 160 }) };
                *MP3_BITRATES.iter().filter(|b| (min..=max).contains(*b)).min_by_key(|b| b.abs_diff(self.bitrate)).unwrap()
            }
            Format::Opus => self.bitrate.clamp(8, 256),
            _ => self.bitrate.clamp(16, 320),
        };
        within(&mut self.loudness, -36.0, -9.0, -16.0);
        within(&mut self.peak, -12.0, -0.1, -1.0);
        for v in [&mut self.silence_before, &mut self.silence_after, &mut self.fade_in, &mut self.fade_out] {
            within(v, 0.0, 5.0, 0.0);
        }
        self
    }

    /// Level of the single channel: the same voice on two channels measures 3 LU more.
    pub fn voice_loudness(&self) -> f64 {
        if self.channels == 2 { self.loudness - 10.0 * 2f64.log10() } else { self.loudness }
    }

    /// Fades and silences around one file. Loudness is already right when the voice arrives here.
    pub fn frame(&self, x: &[f32]) -> Vec<f32> {
        let samples = |s: f64| (s * SR as f64) as usize;
        let mut y = vec![0f32; samples(self.silence_before)];
        let n = x.len();
        let (i, o) = (samples(self.fade_in).min(n), samples(self.fade_out).min(n));
        y.extend(x.iter().enumerate().map(|(k, v)| {
            let up = if k < i { k as f32 / i as f32 } else { 1.0 };
            let down = if n - k <= o { (n - k - 1) as f32 / o as f32 } else { 1.0 };
            v * up * down
        }));
        y.resize(y.len() + samples(self.silence_after), 0.0);
        y
    }

    pub fn encode(&self, x: &[f32]) -> Result<Vec<u8>> {
        let o = self.clone().checked();
        let x = o.frame(&crate::watermark::embed(x));
        if x.is_empty() {
            bail!(tr!("Non c'è audio da salvare.", "There is no audio to save."));
        }
        if o.format == Format::Opus {
            return opus(&x, &o);
        }
        let x = audio::ricampiona(&x, SR, o.sample_rate)?;
        match o.format {
            Format::Mp3 => mp3(&x, &o).map(|b| [id3(), b].concat()),
            Format::Ogg => vorbis(&x, &o).and_then(|b| tag_vorbis(&b)),
            Format::Flac => flac(&x, &o).map(tag_flac),
            _ => Ok(wav(&x, &o)),
        }
        .with_context(|| format!("{:?}", o.format))
    }
}

// ------------------------------------------------------------ every file says that it was generated by AI

const MADE_BY: &str = "Voxarium";
pub const NOTE: &str = "AI-generated speech, made with Voxarium";
/// The IPTC code for media made by a trained model, the one that other tools look for.
pub const SOURCE: &str = "http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia";
const TAGS: [(&str, &str); 3] = [("COMMENT", NOTE), ("AI_GENERATED", "true"), ("DIGITAL_SOURCE_TYPE", SOURCE)];

/// The list of comments shared by Opus, Vorbis and FLAC.
fn comments(vendor: &str) -> Vec<u8> {
    let text = |b: &mut Vec<u8>, t: &str| {
        b.extend((t.len() as u32).to_le_bytes());
        b.extend(t.as_bytes());
    };
    let mut b = Vec::new();
    text(&mut b, vendor);
    b.extend((TAGS.len() as u32).to_le_bytes());
    TAGS.iter().for_each(|(k, v)| text(&mut b, &format!("{k}={v}")));
    b
}
/// ID3 2.3, the version that every player reads.
fn id3() -> Vec<u8> {
    let mut frames = Vec::new();
    let mut frame = |id: &[u8; 4], body: Vec<u8>| {
        frames.extend(id);
        frames.extend((body.len() as u32).to_be_bytes());
        frames.extend([0, 0]);
        frames.extend(body);
    };
    frame(b"COMM", [b"\0eng\0", NOTE.as_bytes()].concat());
    frame(b"TSSE", [b"\0", MADE_BY.as_bytes()].concat());
    for (k, v) in &TAGS[1..] {
        frame(b"TXXX", [b"\0", k.as_bytes(), b"\0", v.as_bytes()].concat());
    }
    let n = frames.len() as u32;
    let size = [n >> 21 & 127, n >> 14 & 127, n >> 7 & 127, n & 127].map(|v| v as u8);
    [b"ID3\x03\0\0".as_slice(), &size, &frames].concat()
}
fn tag_flac(mut b: Vec<u8>) -> Vec<u8> {
    const AFTER_HEADER: usize = 4 + 4 + 34;
    if b.len() > AFTER_HEADER && b.starts_with(b"fLaC") {
        let c = comments(MADE_BY);
        let last = b[4] & 0x80;
        b[4] &= 0x7f;
        let block = [&[4 | last][..], &(c.len() as u32).to_be_bytes()[1..], &c].concat();
        b.splice(AFTER_HEADER..AFTER_HEADER, block);
    }
    b
}
fn tag_vorbis(b: &[u8]) -> Result<Vec<u8>> {
    use ogg::{reading::PacketReader, writing::{PacketWriteEndInfo::*, PacketWriter}};
    let mut r = PacketReader::new(std::io::Cursor::new(b));
    let mut out = Vec::new();
    let mut w = PacketWriter::new(&mut out);
    let mut n = 0;
    while let Some(p) = r.read_packet()? {
        let end = if p.last_in_stream() { EndStream } else if p.last_in_page() { EndPage } else { NormalPacket };
        let (serial, position) = (p.stream_serial(), p.absgp_page());
        // The second packet holds the comments: its type, "vorbis", the list, and a closing bit.
        let data = if n == 1 { [b"\x03vorbis".as_slice(), &comments(MADE_BY), &[1]].concat() } else { p.data };
        w.write_packet(data, serial, end, position)?;
        n += 1;
    }
    drop(w);
    Ok(out)
}
fn wav_note() -> Vec<u8> {
    let mut list = b"INFO".to_vec();
    for (id, t) in [(b"ICMT", format!("{NOTE}. {SOURCE}")), (b"ISFT", MADE_BY.to_string())] {
        let mut t = t.into_bytes();
        t.push(0);
        list.extend(id);
        list.extend((t.len() as u32).to_le_bytes());
        t.resize(t.len().next_multiple_of(2), 0);
        list.extend(t);
    }
    [b"LIST".as_slice(), &(list.len() as u32).to_le_bytes(), &list].concat()
}

fn integers(x: &[f32], o: &Output) -> Vec<i32> {
    let top = ((1i64 << (o.bits - 1)) - 1) as f32;
    x.iter().flat_map(|v| std::iter::repeat_n((v.clamp(-1.0, 1.0) * top).round() as i32, o.channels as usize)).collect()
}

fn wav(x: &[f32], o: &Output) -> Vec<u8> {
    let bytes = o.bits as u32 / 8;
    let frame = bytes * o.channels as u32;
    let n = x.len() as u32 * frame;
    let note = wav_note();
    let mut b = Vec::with_capacity(45 + n as usize + note.len());
    b.extend(b"RIFF");
    b.extend((36 + n + n % 2 + note.len() as u32).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend((o.channels as u16).to_le_bytes());
    b.extend(o.sample_rate.to_le_bytes());
    b.extend((o.sample_rate * frame).to_le_bytes());
    b.extend((frame as u16).to_le_bytes());
    b.extend((o.bits as u16).to_le_bytes());
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    integers(x, o).iter().for_each(|v| b.extend(&v.to_le_bytes()[..bytes as usize]));
    b.resize(b.len() + n as usize % 2, 0);
    b.extend(note);
    b
}

fn flac(x: &[f32], o: &Output) -> Result<Vec<u8>> {
    use flacenc::{component::BitRepr, error::Verify};
    let config = flacenc::config::Encoder::default().into_verified().map_err(|e| anyhow!("{e:?}"))?;
    let source = flacenc::source::MemSource::from_samples(&integers(x, o), o.channels as usize, o.bits as usize, o.sample_rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size).map_err(|e| anyhow!("{e:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink).map_err(|e| anyhow!("{e:?}"))?;
    let mut b = sink.as_slice().to_vec();
    // The last block is shorter, and the header would declare a variable block size that strict decoders refuse.
    if b.len() > 12 && b.starts_with(b"fLaC") {
        b.copy_within(10..12, 8);
    }
    Ok(b)
}

fn mp3(x: &[f32], o: &Output) -> Result<Vec<u8>> {
    use mp3lame_encoder::{Bitrate::*, Builder, DualPcm, FlushNoGap, MonoPcm, Quality, max_required_buffer_size};
    let e = |e: mp3lame_encoder::BuildError| anyhow!("{e:?}");
    let rates = [Kbps8, Kbps16, Kbps24, Kbps32, Kbps40, Kbps48, Kbps64, Kbps80, Kbps96, Kbps112, Kbps128, Kbps160, Kbps192, Kbps320];
    let mut b = Builder::new().context("LAME")?;
    b.set_num_channels(o.channels).map_err(e)?;
    b.set_sample_rate(o.sample_rate).map_err(e)?;
    b.set_brate(rates[MP3_BITRATES.iter().position(|r| *r == o.bitrate).context("bitrate")?]).map_err(e)?;
    b.set_quality(Quality::Best).map_err(e)?;
    let mut enc = b.build().map_err(e)?;
    let mut out = Vec::with_capacity(max_required_buffer_size(x.len()) * 2 + 7200);
    if o.channels == 2 { enc.encode_to_vec(DualPcm { left: x, right: x }, &mut out) } else { enc.encode_to_vec(MonoPcm(x), &mut out) }
        .map_err(|e| anyhow!("{e:?}"))?;
    enc.flush_to_vec::<FlushNoGap>(&mut out).map_err(|e| anyhow!("{e:?}"))?;
    Ok(out)
}

fn vorbis(x: &[f32], o: &Output) -> Result<Vec<u8>> {
    use vorbis_rs::{VorbisBitrateManagementStrategy::*, VorbisEncoderBuilder};
    let run = |strategy| -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut b = VorbisEncoderBuilder::new(NonZeroU32::new(o.sample_rate).unwrap(), NonZeroU8::new(o.channels).unwrap(), &mut out)?;
        b.stream_serial(1).bitrate_management_strategy(strategy);
        let mut enc = b.build()?;
        for c in x.chunks(4096) {
            enc.encode_audio_block(vec![c; o.channels as usize])?;
        }
        enc.finish()?;
        Ok(out)
    };
    // The encoder refuses bitrates that are out of range for a sample rate: then quality decides.
    run(Vbr { target_bitrate: NonZeroU32::new(o.bitrate * 1000).unwrap() })
        .or_else(|_| run(QualityVbr { target_quality: ((o.bitrate as f32 / o.channels as f32 - 48.0) / 160.0).clamp(-0.1, 1.0) }))
}

fn opus(x: &[f32], o: &Output) -> Result<Vec<u8>> {
    use ogg::writing::{PacketWriteEndInfo::*, PacketWriter};
    use unsafe_libopus::*;
    const FRAME: usize = SR as usize / 50;
    let ch = o.channels as usize;
    struct Encoder(*mut OpusEncoder);
    impl Drop for Encoder {
        fn drop(&mut self) {
            // SAFETY: created below and never freed elsewhere.
            unsafe { opus_encoder_destroy(self.0) }
        }
    }
    let mut err = 0;
    // SAFETY: the pointer is checked before use, and every buffer passed later has the length that is declared with it.
    let enc = Encoder(unsafe { opus_encoder_create(SR as i32, ch as i32, OPUS_APPLICATION_AUDIO, &mut err) });
    if err != OPUS_OK || enc.0.is_null() {
        bail!("Opus {err}");
    }
    let mut lookahead = 0i32;
    unsafe {
        opus_encoder_ctl!(enc.0, OPUS_SET_BITRATE_REQUEST, o.bitrate as i32 * 1000);
        opus_encoder_ctl!(enc.0, OPUS_SET_VBR_REQUEST, o.variable as i32);
        opus_encoder_ctl!(enc.0, OPUS_SET_SIGNAL_REQUEST, OPUS_SIGNAL_VOICE);
        opus_encoder_ctl!(enc.0, OPUS_SET_COMPLEXITY_REQUEST, 10i32);
        opus_encoder_ctl!(enc.0, OPUS_GET_LOOKAHEAD_REQUEST, &mut lookahead);
    }
    let skip = lookahead.max(0) as usize;
    let mut out = Vec::new();
    let mut w = PacketWriter::new(&mut out);
    let mut head = b"OpusHead\x01".to_vec();
    head.push(o.channels);
    head.extend((skip as u16).to_le_bytes());
    head.extend(SR.to_le_bytes());
    head.extend([0, 0, 0]);
    w.write_packet(head, 1, EndPage, 0)?;
    w.write_packet([b"OpusTags".as_slice(), &comments(MADE_BY)].concat(), 1, EndPage, 0)?;
    let total = x.len() + skip;
    let frames = total.div_ceil(FRAME);
    let mut packet = vec![0u8; 4000];
    for f in 0..frames {
        let pcm: Vec<f32> = (0..FRAME).flat_map(|i| std::iter::repeat_n(x.get(f * FRAME + i).copied().unwrap_or(0.0), ch)).collect();
        let n = unsafe { opus_encode_float(enc.0, pcm.as_ptr(), FRAME as i32, packet.as_mut_ptr(), packet.len() as i32) };
        if n < 0 {
            bail!("Opus {n}");
        }
        let last = f + 1 == frames;
        // The position of the last page tells players where the voice ends.
        let position = if last { total } else { (f + 1) * FRAME } as u64;
        w.write_packet(packet[..n as usize].to_vec(), 1, if last { EndStream } else if f % 50 == 49 { EndPage } else { NormalPacket }, position)?;
    }
    drop(w);
    Ok(out)
}

/// Reads a file back, Opus included, as one channel with its sample rate.
pub fn decode(b: &[u8]) -> Result<(Vec<f32>, u32)> {
    if !(b.starts_with(b"OggS") && b.windows(8).take(200).any(|w| w == b"OpusHead")) {
        return voxcpm_rs::audio::load_audio_bytes(b).map_err(|e| anyhow!("{e}"));
    }
    use unsafe_libopus::*;
    struct Decoder(*mut OpusDecoder);
    impl Drop for Decoder {
        fn drop(&mut self) {
            // SAFETY: created below and never freed elsewhere.
            unsafe { opus_decoder_destroy(self.0) }
        }
    }
    let mut err = 0;
    // SAFETY: the pointer is checked, and the length passed with each buffer is its own.
    let dec = Decoder(unsafe { opus_decoder_create(SR as i32, 1, &mut err) });
    if err != OPUS_OK || dec.0.is_null() {
        bail!("Opus {err}");
    }
    let mut r = ogg::reading::PacketReader::new(std::io::Cursor::new(b));
    let (mut out, mut pcm, mut n) = (Vec::new(), vec![0f32; SR as usize * 120 / 1000], 0);
    while let Some(p) = r.read_packet()? {
        n += 1;
        if n <= 2 || p.data.is_empty() {
            continue;
        }
        let k = unsafe { opus_decode_float(&mut *dec.0, p.data.as_ptr(), p.data.len() as i32, pcm.as_mut_ptr(), pcm.len() as i32, 0) };
        if k > 0 {
            out.extend_from_slice(&pcm[..k as usize]);
        }
        if out.len() > SR as usize * 3600 {
            break;
        }
    }
    Ok((out, SR))
}

/// What a file says about its origin: the note in the file, and the mark in the sound.
#[derive(Debug, Serialize)]
pub struct Origin {
    pub made_with_voxarium: bool,
    pub note: bool,
    /// None if the sound could not be read.
    pub watermark: Option<crate::watermark::Trace>,
    pub sha256: String,
}
pub fn origin(b: &[u8]) -> Origin {
    let has = |t: &str| b.windows(t.len()).any(|w| w == t.as_bytes());
    let note = has(NOTE) && has(SOURCE);
    let watermark = decode(b).ok().and_then(|(x, r)| crate::watermark::detect(&x, r).ok());
    Origin { made_with_voxarium: note || watermark.as_ref().is_some_and(|w| w.found), note, watermark, sha256: sha2::Digest::finalize(sha2::Digest::chain_update(<sha2::Sha256 as sha2::Digest>::new(), b)).iter().map(|b| format!("{b:02x}")).collect() }
}

// ------------------------------------------------------------ saved profiles

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profiles {
    pub default: String,
    pub outputs: Vec<Output>,
}
impl Default for Profiles {
    fn default() -> Self {
        let o = Output::default;
        let named = |n: &str| n.to_string();
        Self {
            default: "Everywhere".into(),
            outputs: vec![
                o(),
                Output { name: named("Light app"), format: Format::Opus, bitrate: 32, sample_rate: 48_000, ..o() },
                Output { name: named("Smallest"), format: Format::Opus, bitrate: 14, sample_rate: 48_000, ..o() },
                Output { name: named("Game engine"), format: Format::Ogg, bitrate: 72, ..o() },
                Output { name: named("Archive"), format: Format::Flac, bits: 24, sample_rate: 48_000, ..o() },
                Output { name: named("Studio master"), format: Format::Wav, bits: 24, sample_rate: 48_000, ..o() },
                Output { name: named("TV and radio"), format: Format::Wav, bits: 24, sample_rate: 48_000, channels: 2, loudness: -23.0, peak: -2.0, ..o() },
                Output { name: named("Phone menu"), format: Format::Wav, sample_rate: 8_000, loudness: -18.0, ..o() },
            ],
        }
    }
}
impl Profiles {
    pub fn load() -> Self {
        leggi_json(&dati().join("outputs.json")).ok().and_then(|p: Self| p.checked().ok()).unwrap_or_default()
    }
    pub fn save(self) -> Result<()> {
        scrivi(&dati().join("outputs.json"), serde_json::to_string_pretty(&self.checked()?)?)
    }
    fn checked(mut self) -> Result<Self> {
        self.outputs = self.outputs.into_iter().take(50).map(Output::checked).collect();
        if self.outputs.is_empty() || self.outputs.iter().any(|o| o.name.is_empty()) {
            bail!(tr!("Ogni profilo deve avere un nome.", "Every profile needs a name."));
        }
        for (i, o) in self.outputs.iter().enumerate() {
            if self.outputs[..i].iter().any(|p| p.name.eq_ignore_ascii_case(&o.name)) {
                bail!(tr!("Il nome «{}» è ripetuto.", "The name “{}” is repeated.", o.name));
            }
        }
        if !self.outputs.iter().any(|o| o.name == self.default) {
            self.default = self.outputs[0].name.clone();
        }
        Ok(self)
    }
    /// The profile with this name, or the default one when the name is empty.
    pub fn get(&self, name: &str) -> Result<Output> {
        let name = if name.is_empty() { &self.default } else { name };
        self.outputs.iter().find(|o| o.name.eq_ignore_ascii_case(name)).cloned().with_context(|| {
            let all = self.outputs.iter().map(|o| o.name.as_str()).collect::<Vec<_>>().join(", ");
            tr!("Il profilo di uscita «{name}» non esiste. Disponibili: {all}.", "The output profile “{name}” doesn't exist. Available: {all}.")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech() -> Vec<f32> {
        (0..SR as usize * 2).map(|i| (i as f32 * 0.03).sin() * 0.3 * (i as f32 * 0.0004).sin().abs()).collect()
    }
    #[test]
    fn every_format_can_be_read_back() {
        for p in Profiles::default().outputs {
            for channels in [1, 2] {
                let o = Output { channels, ..p.clone() };
                let b = o.encode(&speech()).unwrap_or_else(|e| panic!("{}: {e:#}", o.name));
                if o.format == Format::Opus {
                    assert!(b.starts_with(b"OggS") && b[28..].starts_with(b"OpusHead"));
                    continue; // The decoder in the test has no Opus. CI checks it with ffmpeg.
                }
                let (y, sr) = voxcpm_rs::audio::load_audio_bytes(&b).unwrap_or_else(|e| panic!("{}: {e}", o.name));
                // At low bitrates LAME lowers the sample rate by itself, because it sounds better.
                assert!(sr == o.sample_rate || o.format == Format::Mp3 && sr < o.sample_rate, "{}", o.name);
                let seconds = y.len() as f32 / sr as f32;
                assert!((seconds - 2.0).abs() < 0.12, "{} {channels}: {seconds}", o.name);
            }
        }
    }
    #[test]
    fn every_file_says_it_was_generated_by_ai() {
        for p in Profiles::default().outputs {
            let b = p.encode(&speech()).unwrap();
            for t in [NOTE, SOURCE] {
                assert!(b.windows(t.len()).any(|w| w == t.as_bytes()), "{}: {t}", p.name);
            }
        }
    }
    #[test]
    fn the_watermark_survives_every_format() {
        for p in Profiles::default().outputs {
            for s in 0..3 {
                let b = p.encode(&crate::watermark::tests::murmur(s, 6.0)).unwrap();
                let (x, r) = decode(&b).unwrap();
                let t = crate::watermark::detect(&x, r).unwrap();
                println!("{} {s}: {:.1}", p.name, t.score);
                // At 14 kbit/s Opus redraws much of the sound: there the mark may be lost, and the note in the file remains.
                assert!(t.found || p.bitrate < 24, "{} {t:?}", p.name);
            }
        }
    }
    /// Measures real recordings: VOXARIUM_SPEECH=folder cargo test --release real_speech -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_speech() {
        for e in std::fs::read_dir(std::env::var("VOXARIUM_SPEECH").unwrap()).unwrap().flatten() {
            let x = audio::leggi(&e.path()).unwrap();
            let score = |x: &[f32], r| crate::watermark::detect(x, r).unwrap().score;
            print!("{:?} {:.1} s, unmarked {:.1} |", e.file_name(), x.len() as f32 / SR as f32, score(&x, SR));
            for p in Profiles::default().outputs {
                let (y, r) = decode(&p.encode(&x).unwrap()).unwrap();
                print!(" {} {:.1}", p.name, score(&y, r));
            }
            println!();
        }
    }
    #[test]
    fn small_formats_are_small() {
        let size = |n: &str| Profiles::default().get(n).unwrap().encode(&speech()).unwrap().len();
        assert!(size("Smallest") < size("Light app") && size("Light app") < size("Everywhere") && size("Everywhere") < size("Studio master") / 8);
        assert!(size("Archive") < size("Studio master"));
    }
    #[test]
    fn every_combination_is_accepted() {
        let x: Vec<f32> = speech()[..SR as usize / 3].to_vec();
        for format in [Format::Mp3, Format::Ogg, Format::Opus] {
            for sample_rate in SAMPLE_RATES {
                for bitrate in [1, 14, 48, 96, 1000] {
                    let o = Output { format, sample_rate, bitrate, ..Default::default() };
                    assert!(o.encode(&x).is_ok(), "{format:?} {sample_rate} {bitrate}");
                }
            }
        }
    }
    #[test]
    fn silences_and_fades() {
        let o = Output { silence_before: 0.5, silence_after: 0.25, fade_in: 0.1, fade_out: 0.1, ..Default::default() };
        let y = o.frame(&vec![1.0; SR as usize]);
        assert_eq!(y.len(), SR as usize * 7 / 4);
        assert_eq!((y[24_000], y[48_000], y[71_999]), (0.0, 1.0, 0.0));
        assert!((y[24_000 + 2_400] - 0.5).abs() < 0.01);
    }
    #[test]
    fn profiles() {
        let p = Profiles::default();
        assert_eq!(p.get("").unwrap().name, "Everywhere");
        assert_eq!(p.get("light APP").unwrap().format, Format::Opus);
        assert!(p.get("nope").is_err());
        assert!(Profiles { outputs: vec![Output::default(), Output::default()], ..p.clone() }.checked().is_err());
        assert_eq!(Profiles { default: "gone".into(), ..p }.checked().unwrap().default, "Everywhere");
        assert_eq!(Format::parse("OPUS"), Some(Format::Opus));
        assert_eq!(Format::parse("aac"), None);
    }
}
