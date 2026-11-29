use super::*;
use std::io::{Seek, SeekFrom};
use rodio::buffer::SamplesBuffer;

fn enhance_samples(samples: &[f32], channels: u16, rate: u32, enabled: bool) -> EnhanceSource<SamplesBuffer<f32>> {
    EnhanceSource::new(
        SamplesBuffer::new(channels, rate, samples.to_vec()),
        Arc::new(AtomicBool::new(enabled)),
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
        Arc::new(Mutex::new([0.0; 6])),
        Arc::new(AtomicBool::new(false)),
    )
}

#[test]
fn enhancer_preserves_bypass_and_drains_buffer_after_seek() {
    let samples: Vec<_> = (0..8126).map(|i| (0.17 * i as f32).sin() * 0.13).collect();
    let rate = 16_000;
    let mut dry = enhance_samples(&samples, 2, rate, false);
    assert!(dry.by_ref().eq(samples.iter().copied()));

    let mut wet = enhance_samples(&samples, 2, rate, true);
    assert_eq!(wet.by_ref().take(83).count(), 83);
    wet.try_seek(Duration::from_millis(90)).unwrap();
    let offset = 90 * rate as usize * 2 / 1000;
    let expected = enhance_samples(&samples[offset..], 2, rate, true);
    assert!(wet.eq(expected));
}

#[test]
fn enhancer_suppresses_stable_noise_and_keeps_sustained_voice_detail() {
    const RATE: u32 = 16_000;
    let mut seed = 1u32;
    let tone = |i: usize, hz: f32| (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin();
    let samples: Vec<_> = (0..RATE as usize * 7)
        .map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = 0.043 * (seed as f32 / u32::MAX as f32 * 2.0 - 1.0)
                + 0.036 * tone(i, 50.0);
            if i < RATE as usize * 2 {
                noise
            } else {
                noise + 0.23 * tone(i, 210.0) + 0.065 * tone(i, 2100.0)
            }
        })
        .collect();
    let enhanced: Vec<_> = enhance_samples(&samples, 1, RATE, true).collect();
    assert_eq!(enhanced.len(), samples.len());
    assert!(enhanced.iter().all(|x| x.abs() <= 0.97));

    let noise = RATE as usize..RATE as usize * 2 - RATE as usize / 10;
    let power = |chunk: &[f32]| chunk.iter().map(|x| x * x).sum::<f32>();
    let noise_ratio = power(&enhanced[noise.clone()]) / power(&samples[noise]);
    assert!(noise_ratio < 0.45, "noise power ratio {noise_ratio:.3}");

    let voice = RATE as usize * 5..RATE as usize * 6;
    let amplitude = |chunk: &[f32], hz| {
        let projection = |phase_offset| {
            chunk.iter().enumerate().map(|(i, sample)| sample * tone(i + phase_offset, hz)).sum::<f32>()
        };
        let in_phase = projection(0);
        let quadrature = projection((RATE as f32 / (4.0 * hz)).round() as usize);
        in_phase.hypot(quadrature) * 2.0 / chunk.len() as f32
    };
    assert!(amplitude(&enhanced[voice.clone()], 210.0) > 0.16);
    assert!(amplitude(&enhanced[voice], 2100.0) > 0.06);
}

#[test]
fn stream_reader_starts_without_waiting_for_eof() {
    let shared = StreamShared::new(Some(10 * 1024 * 1024));
    {
        let mut st = shared.state.lock().unwrap();
        st.data.extend_from_slice(&[0xAB; 1024]);
    }
    let mut r = StreamReader::new(shared.clone());
    let mut buf = [0u8; 512];
    let n = r.read(&mut buf).unwrap();
    assert_eq!(n, 512);
    assert_eq!(r.seek(SeekFrom::End(0)).unwrap(), 10 * 1024 * 1024);
    shared.cancel();
}

#[test]
fn mp3_duration_handles_large_id3v2_tag() {
    // Build a fake 100 KB ID3v2 header followed by a valid MPEG1 Layer3 128kbps 44.1kHz frame header
    let tag_size: usize = 100_000;
    let mut data = vec![0u8; 10 + tag_size + 512];
    data[0..3].copy_from_slice(b"ID3");
    data[3] = 3; // ID3v2.3
    data[6] = ((tag_size >> 21) & 0x7f) as u8;
    data[7] = ((tag_size >> 14) & 0x7f) as u8;
    data[8] = ((tag_size >> 7) & 0x7f) as u8;
    data[9] = (tag_size & 0x7f) as u8;
    // MPEG1 (ver=3), Layer3 (layer=1), 128kbps (br_idx=9), 44100Hz (sr_idx=0)
    let f = 10 + tag_size;
    data[f] = 0xFF;
    data[f + 1] = 0xFB;
    data[f + 2] = 0x90;
    data[f + 3] = 0x00;

    let shared = StreamShared::new(Some(1_600_000 + (10 + tag_size) as u64));
    {
        let mut st = shared.state.lock().unwrap();
        st.data.extend_from_slice(&data);
        st.finished = true;
    }
    let (head, total) = shared.wait_prebuffer(PREBUFFER_BYTES).unwrap();
    let dur = mp3_duration(&head, total).expect("should detect duration past 100KB ID3v2");
    assert!((dur.as_secs() as i64 - 100).abs() <= 1, "expected ~100s, got {:?}", dur);
}

#[test]
fn find_mp3_sync_aligns_past_partial_frame_and_virtual_reader_seeks() {
    // MPEG1 Layer3 128kbps 44100Hz padding=0 -> frame_len = 144 * 128000 / 44100 = 417 bytes
    let mut buf = vec![0x33u8; 77]; // leading partial frame garbage
    let frame_start = buf.len();
    for _ in 0..3 {
        let mut frame = vec![0x00u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;
        buf.extend_from_slice(&frame);
    }
    assert_eq!(find_mp3_sync(&buf), Some(frame_start));

    let shared = StreamShared::new(Some(buf.len() as u64));
    {
        let mut st = shared.state.lock().unwrap();
        st.data.extend_from_slice(&buf);
        st.finished = true;
    }
    let mut r = StreamReader::new_at(shared, frame_start);
    let mut hdr = [0u8; 4];
    r.read_exact(&mut hdr).unwrap();
    assert_eq!(hdr, [0xFF, 0xFB, 0x90, 0x00]);
    assert_eq!(r.seek(SeekFrom::Start(0)).unwrap(), 0);
    assert_eq!(r.seek(SeekFrom::End(0)).unwrap(), (417 * 3) as u64);
}
