use std::time::Duration;

pub(super) fn id3v2_size(d: &[u8]) -> usize {
    if d.len() > 10 && &d[0..3] == b"ID3" {
        10 + (((d[6] & 0x7f) as usize) << 21
            | ((d[7] & 0x7f) as usize) << 14
            | ((d[8] & 0x7f) as usize) << 7
            | (d[9] & 0x7f) as usize)
    } else {
        0
    }
}

/// Parse an MPEG Layer III frame header and return `(ver, sr_idx, frame_len_bytes)`.
fn parse_mp3_frame_header(h: &[u8]) -> Option<(u8, usize, usize)> {
    if h.len() < 4 || h[0] != 0xFF || (h[1] & 0xE0) != 0xE0 {
        return None;
    }
    let ver = (h[1] >> 3) & 3;
    let layer = (h[1] >> 1) & 3;
    let br_idx = (h[2] >> 4) as usize;
    let sr_idx = ((h[2] >> 2) & 3) as usize;
    let padding = ((h[2] >> 1) & 1) as usize;
    if ver == 1 || layer != 1 || br_idx == 0 || br_idx == 15 || sr_idx == 3 {
        return None;
    }
    const BR1: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    const BR2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    const SR1: [u32; 3] = [44100, 48000, 32000];
    let mpeg1 = ver == 3;
    let kbps = if mpeg1 { BR1[br_idx] } else { BR2[br_idx] };
    let sr = SR1[sr_idx] / if ver == 3 { 1 } else if ver == 2 { 2 } else { 4 };
    let coef = if mpeg1 { 144 } else { 72 };
    let frame_len = (coef * kbps * 1000 / sr) as usize + padding;
    if frame_len < 24 {
        return None;
    }
    Some((ver, sr_idx, frame_len))
}

/// Find the byte offset of the first verified MPEG Layer III frame sync (confirmed by a second consecutive frame).
pub(super) fn find_mp3_sync(d: &[u8]) -> Option<usize> {
    let limit = d.len().saturating_sub(4).min(32 * 1024);
    for i in 0..limit {
        if let Some((ver, sr_idx, flen)) = parse_mp3_frame_header(&d[i..i + 4]) {
            let next = i + flen;
            if next + 4 <= d.len() {
                if let Some((v2, sr2, _)) = parse_mp3_frame_header(&d[next..next + 4]) {
                    if v2 == ver && sr2 == sr_idx {
                        return Some(i);
                    }
                }
            }
        }
    }
    // Fallback: single valid frame header if buffer is very short
    for i in 0..limit {
        if parse_mp3_frame_header(&d[i..i + 4]).is_some() {
            return Some(i);
        }
    }
    None
}

/// Cheap MP3 length estimate (VBR via Xing/Info frame count, or CBR from first frame + total_len).
pub(super) fn mp3_duration(d: &[u8], total_len: Option<u64>) -> Option<Duration> {
    let mut off = 0usize;
    if d.len() > 10 && &d[0..3] == b"ID3" {
        off = 10 + (((d[6] & 0x7f) as usize) << 21 | ((d[7] & 0x7f) as usize) << 14 | ((d[8] & 0x7f) as usize) << 7 | (d[9] & 0x7f) as usize);
    }
    let mut i = off;
    while i + 4 < d.len() && i < off + 65536 {
        if d[i] == 0xFF && (d[i + 1] & 0xE0) == 0xE0 {
            let ver = (d[i + 1] >> 3) & 3;
            let layer = (d[i + 1] >> 1) & 3;
            let br_idx = (d[i + 2] >> 4) as usize;
            let sr_idx = ((d[i + 2] >> 2) & 3) as usize;
            if ver != 1 && layer == 1 && br_idx != 0 && br_idx != 15 && sr_idx != 3 {
                const BR1: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
                const BR2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
                const SR1: [u32; 3] = [44100, 48000, 32000];
                let mpeg1 = ver == 3;
                let kbps = if mpeg1 { BR1[br_idx] } else { BR2[br_idx] };
                let sr = SR1[sr_idx] / if ver == 3 { 1 } else if ver == 2 { 2 } else { 4 };
                let spf = if mpeg1 { 1152.0 } else { 576.0 };
                // VBR header?
                let end = (i + 4 + 64).min(d.len());
                if let Some(pos) = d[i..end].windows(4).position(|w| w == b"Xing" || w == b"Info") {
                    let h = i + pos;
                    if h + 12 <= d.len() && d[h + 7] & 1 == 1 {
                        let frames = u32::from_be_bytes([d[h + 8], d[h + 9], d[h + 10], d[h + 11]]) as f64;
                        return Some(Duration::from_secs_f64(frames * spf / sr as f64));
                    }
                }
                let file_len = total_len? as f64;
                let bytes = (file_len - i as f64).max(0.0);
                return Some(Duration::from_secs_f64(bytes * 8.0 / (kbps as f64 * 1000.0)));
            }
        }
        i += 1;
    }
    None
}
