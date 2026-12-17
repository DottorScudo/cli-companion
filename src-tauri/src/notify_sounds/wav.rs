//! Validazione di un suono personalizzato: un WAV PCM (RIFF/WAVE) breve.
//! Il backend non si fida del frontend: intestazione, formato, durata e
//! dimensione si ricontrollano qui, sui byte. Puro.

/// Durata massima di un suono personalizzato, in millisecondi.
pub const MAX_DURATION_MS: u64 = 8_000;
/// Tolleranza sulla durata: arrotondamenti della codifica e della registrazione.
const DURATION_TOLERANCE_MS: u64 = 50;
/// Dimensione massima del file: 8 s mono 16 bit a 44,1 kHz sono circa 690 KiB,
/// il margine copre intestazione e altri formati PCM brevi.
pub const MAX_BYTES: usize = 1024 * 1024;

/// Formato PCM intero (`WAVE_FORMAT_PCM`).
const FORMAT_PCM: u16 = 1;
/// Lunghezza minima del chunk `fmt ` di un PCM.
const FMT_MIN_LEN: usize = 16;
/// Intestazione RIFF: `RIFF`, dimensione, `WAVE`.
const RIFF_HEADER_LEN: usize = 12;
/// Intestazione di un chunk: id e dimensione.
const CHUNK_HEADER_LEN: usize = 8;
const CHANNELS: std::ops::RangeInclusive<u16> = 1..=2;
const SAMPLE_RATES: std::ops::RangeInclusive<u32> = 8_000..=96_000;
const BITS_PER_SAMPLE: [u16; 4] = [8, 16, 24, 32];

/// Cosa si ricava dall'intestazione di un WAV valido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavInfo {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub duration_ms: u32,
}

/// Il formato dichiarato dal chunk `fmt `.
#[derive(Debug, Clone, Copy)]
struct Format {
    channels: u16,
    sample_rate: u32,
    byte_rate: u32,
    block_align: u16,
    bits_per_sample: u16,
}

/// Controlla che `bytes` sia un WAV PCM di al massimo `MAX_DURATION_MS` (con
/// tolleranza) e `MAX_BYTES`. Gli errori sono per l'interfaccia.
pub fn validate(bytes: &[u8]) -> Result<WavInfo, String> {
    if bytes.len() > MAX_BYTES {
        return Err(too_large());
    }
    if bytes.len() < RIFF_HEADER_LEN || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Il file non è un WAV valido.".to_string());
    }
    let mut format: Option<Format> = None;
    let mut offset = RIFF_HEADER_LEN;
    while offset + CHUNK_HEADER_LEN <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let len = u32_at(bytes, offset + 4) as usize;
        let body_start = offset + CHUNK_HEADER_LEN;
        let body =
            bytes.get(body_start..body_start.saturating_add(len)).ok_or_else(|| "Il WAV è troncato.".to_string())?;
        match id {
            b"fmt " => format = Some(parse_format(body)?),
            b"data" => {
                let format = format.ok_or_else(|| "Il WAV non dichiara il formato prima dei dati.".to_string())?;
                return info_of(format, body.len());
            }
            _ => {}
        }
        // I chunk di lunghezza dispari hanno un byte di riempimento.
        offset = body_start + len + (len & 1);
    }
    Err("Il WAV non contiene dati audio.".to_string())
}

/// L'errore di un suono oltre `MAX_BYTES`.
pub fn too_large() -> String {
    format!("Il suono è troppo grande: al massimo {} KiB.", MAX_BYTES / 1024)
}

fn parse_format(body: &[u8]) -> Result<Format, String> {
    if body.len() < FMT_MIN_LEN {
        return Err("Il formato del WAV non è valido.".to_string());
    }
    if u16_at(body, 0) != FORMAT_PCM {
        return Err("Il WAV non è PCM.".to_string());
    }
    let format = Format {
        channels: u16_at(body, 2),
        sample_rate: u32_at(body, 4),
        byte_rate: u32_at(body, 8),
        block_align: u16_at(body, 12),
        bits_per_sample: u16_at(body, 14),
    };
    let consistent = CHANNELS.contains(&format.channels)
        && SAMPLE_RATES.contains(&format.sample_rate)
        && BITS_PER_SAMPLE.contains(&format.bits_per_sample)
        && u32::from(format.block_align) == u32::from(format.channels) * u32::from(format.bits_per_sample / 8)
        && u64::from(format.byte_rate) == u64::from(format.sample_rate) * u64::from(format.block_align);
    if consistent {
        Ok(format)
    } else {
        Err("Il formato PCM del WAV non è supportato.".to_string())
    }
}

fn info_of(format: Format, data_len: usize) -> Result<WavInfo, String> {
    if data_len == 0 || !data_len.is_multiple_of(usize::from(format.block_align)) {
        return Err("I dati audio del WAV sono vuoti o incompleti.".to_string());
    }
    let duration_ms = data_len as u64 * 1000 / u64::from(format.byte_rate);
    if duration_ms > MAX_DURATION_MS + DURATION_TOLERANCE_MS {
        return Err(format!("Il suono dura più di {} secondi.", MAX_DURATION_MS / 1000));
    }
    Ok(WavInfo {
        channels: format.channels,
        sample_rate: format.sample_rate,
        bits_per_sample: format.bits_per_sample,
        // Al massimo MAX_DURATION_MS + tolleranza: sta in un u32.
        duration_ms: duration_ms as u32,
    })
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Un WAV PCM mono 16 bit di `samples` campioni a `rate` Hz, con un chunk
    /// estraneo (`LIST`, lunghezza dispari) fra `fmt ` e `data`.
    pub(crate) fn wav(rate: u32, samples: usize) -> Vec<u8> {
        wav_with(FORMAT_PCM, 1, rate, 16, samples)
    }

    fn wav_with(tag: u16, channels: u16, rate: u32, bits: u16, samples: usize) -> Vec<u8> {
        let block = channels * bits / 8;
        let data_len = samples * usize::from(block);
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
        out.extend_from_slice(&block.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(b"LIST");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(b"abc\0");
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        out.resize(out.len() + data_len, 0);
        let riff_len = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&riff_len.to_le_bytes());
        out
    }

    #[test]
    fn a_short_pcm_wav_is_valid_with_its_duration() {
        let info = validate(&wav(44_100, 44_100 / 2)).unwrap();
        assert_eq!(info, WavInfo { channels: 1, sample_rate: 44_100, bits_per_sample: 16, duration_ms: 500 });
        let stereo = validate(&wav_with(FORMAT_PCM, 2, 8_000, 8, 8_000)).unwrap();
        assert_eq!((stereo.channels, stereo.duration_ms), (2, 1000));
    }

    #[test]
    fn duration_up_to_eight_seconds_with_tolerance() {
        assert_eq!(validate(&wav(44_100, 44_100 * 8)).unwrap().duration_ms, 8_000);
        assert!(validate(&wav(44_100, 44_100 * 8 + 44_100 / 50)).is_ok(), "8,02 s sta nella tolleranza");
        let err = validate(&wav(8_000, 8_000 * 9)).unwrap_err();
        assert!(err.contains("8 secondi"), "{err}");
    }

    #[test]
    fn oversized_files_are_refused_before_parsing() {
        let mut big = wav(44_100, 100);
        big.resize(MAX_BYTES + 1, 0);
        assert!(validate(&big).unwrap_err().contains("troppo grande"));
    }

    #[test]
    fn header_must_be_riff_wave() {
        for bad in [&b""[..], b"RIFF", b"RIFF\0\0\0\0WAVX", b"ID3\x04\0\0\0\0\0\0\0\0\0\0\0", b"OggS\0\0\0\0WAVE"] {
            assert!(validate(bad).unwrap_err().contains("non è un WAV"), "{bad:?}");
        }
    }

    #[test]
    fn only_consistent_integer_pcm_is_accepted() {
        assert!(validate(&wav_with(3, 1, 44_100, 32, 10)).unwrap_err().contains("non è PCM"), "float");
        assert!(validate(&wav_with(FORMAT_PCM, 6, 44_100, 16, 10)).is_err(), "6 canali");
        assert!(validate(&wav_with(FORMAT_PCM, 1, 4_000, 16, 10)).is_err(), "frequenza bassa");
        assert!(validate(&wav_with(FORMAT_PCM, 1, 44_100, 12, 10)).is_err(), "12 bit");
        let mut lying = wav(44_100, 10);
        // byte_rate dichiarato diverso da sample_rate * block_align.
        lying[28..32].copy_from_slice(&1u32.to_le_bytes());
        assert!(validate(&lying).unwrap_err().contains("non è supportato"));
    }

    #[test]
    fn truncated_empty_or_formatless_data_is_refused() {
        let full = wav(44_100, 100);
        assert!(validate(&full[..full.len() - 1]).unwrap_err().contains("troncato"));
        assert!(validate(&wav(44_100, 0)).unwrap_err().contains("vuoti"));
        let mut odd = wav(44_100, 10);
        let data_at = odd.len() - 20 - 4;
        odd[data_at..data_at + 4].copy_from_slice(&19u32.to_le_bytes());
        odd.pop();
        assert!(validate(&odd).unwrap_err().contains("incompleti"));
        let only_header = b"RIFF\x04\0\0\0WAVE".to_vec();
        assert!(validate(&only_header).unwrap_err().contains("non contiene dati"));
        let mut data_first = b"RIFF\0\0\0\0WAVEdata\x02\0\0\0\0\0".to_vec();
        data_first.extend_from_slice(&full[12..]);
        assert!(validate(&data_first).unwrap_err().contains("prima dei dati"));
    }

    #[test]
    fn huge_chunk_lengths_do_not_overflow() {
        let mut bad = wav(44_100, 10);
        bad[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(validate(&bad).unwrap_err().contains("troncato"));
    }
}
