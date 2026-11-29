use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{Arc, Condvar, Mutex};

pub(super) struct StreamState {
    pub(super) data: Vec<u8>,
    pub(super) total_len: Option<u64>,
    pub(super) finished: bool,
    pub(super) cancelled: bool,
}

pub(super) struct StreamShared {
    pub(super) state: Mutex<StreamState>,
    pub(super) cvar: Condvar,
}

impl StreamShared {
    pub(super) fn new(total_len: Option<u64>) -> Arc<Self> {
        let cap = total_len.map(|n| (n as usize).min(2 * 1024 * 1024)).unwrap_or(128 * 1024);
        Arc::new(Self {
            state: Mutex::new(StreamState {
                data: Vec::with_capacity(cap),
                total_len,
                finished: false,
                cancelled: false,
            }),
            cvar: Condvar::new(),
        })
    }

    pub(super) fn cancel(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.cancelled = true;
            self.cvar.notify_all();
        }
    }

    /// Waits until enough audio frames (past any ID3v2 header) are buffered, or stream ends/cancels.
    pub(super) fn wait_prebuffer(&self, min_audio_bytes: usize) -> Option<(Vec<u8>, Option<u64>)> {
        let mut st = self.state.lock().ok()?;
        loop {
            if st.cancelled {
                return None;
            }
            let mut needed = min_audio_bytes;
            if st.data.len() >= 10 && &st.data[0..3] == b"ID3" {
                let id3_size = 10
                    + (((st.data[6] & 0x7f) as usize) << 21
                        | ((st.data[7] & 0x7f) as usize) << 14
                        | ((st.data[8] & 0x7f) as usize) << 7
                        | (st.data[9] & 0x7f) as usize);
                // Cap at 512 KB to avoid stalling on malformed/huge tags
                needed = (id3_size + 32 * 1024).min(512 * 1024).max(min_audio_bytes);
            }
            if st.data.len() >= needed || st.finished {
                if st.data.is_empty() {
                    return None;
                }
                let sample_len = st.data.len().min(needed + 16 * 1024);
                return Some((st.data[..sample_len].to_vec(), st.total_len));
            }
            st = self.cvar.wait(st).ok()?;
        }
    }
}

/// `Read + Seek` cursor over a progressively downloaded `StreamShared` buffer.
pub(super) struct StreamReader {
    shared: Arc<StreamShared>,
    base_offset: usize,
    pos: usize,
}

impl StreamReader {
    pub(super) fn new(shared: Arc<StreamShared>) -> Self {
        Self { shared, base_offset: 0, pos: 0 }
    }

    pub(super) fn new_at(shared: Arc<StreamShared>, base_offset: usize) -> Self {
        Self { shared, base_offset, pos: base_offset }
    }
}

impl Read for StreamReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut st = self.shared.state.lock().map_err(|_| io::Error::other("lock poisoned"))?;
        while self.pos >= st.data.len() && !st.finished && !st.cancelled {
            st = self.shared.cvar.wait(st).map_err(|_| io::Error::other("lock poisoned"))?;
        }
        if st.cancelled || self.pos >= st.data.len() {
            return Ok(0);
        }
        let avail = &st.data[self.pos..];
        let n = avail.len().min(out.len());
        out[..n].copy_from_slice(&avail[..n]);
        self.pos += n;
        Ok(n)
    }
}

impl Seek for StreamReader {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let st = self.shared.state.lock().map_err(|_| io::Error::other("lock poisoned"))?;
        let base_off = self.base_offset as i64;
        let cur_virt = (self.pos as i64 - base_off).max(0);
        let virt: i64 = match from {
            SeekFrom::Start(n) => n as i64,
            SeekFrom::Current(d) => cur_virt + d,
            SeekFrom::End(d) => {
                let raw_len = st.total_len.unwrap_or(st.data.len() as u64) as i64;
                (raw_len - base_off).max(0) + d
            }
        };
        if virt < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "negative seek"));
        }
        self.pos = self.base_offset.saturating_add(virt as usize);
        Ok(virt as u64)
    }
}
