// Silent video only. The reader lives in the isolated encoder process.
use windows::{
    core::{GUID, HSTRING, PROPVARIANT},
    Win32::Media::MediaFoundation::*,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

pub struct Movie {
    source: IMFSourceReader,
    width: usize,
    height: usize,
    stride: i32,
    rgb: Vec<u8>,
    origin: Option<i64>,
    start: i64,
    next: i64,
}
impl Movie {
    pub unsafe fn open(path: &std::path::Path) -> Result<Self> {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 1)?;
        let attrs = attrs.unwrap();
        attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        let source = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs)?;
        source.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        source.SetStreamSelection(VIDEO, true)?;
        let native = source.GetNativeMediaType(VIDEO, 0)?;
        if native.GetGUID(&MF_MT_SUBTYPE)? != MFVideoFormat_H264 {
            return Err("MP4 H.264".into());
        }
        let ty = MFCreateMediaType()?;
        ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        ty.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        source.SetCurrentMediaType(VIDEO, None, &ty)?;
        let mt = source.GetCurrentMediaType(VIDEO)?;
        let size = mt.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (width, height) = ((size >> 32) as usize, size as u32 as usize);
        if !matches!((width, height), (480, 1920) | (1920, 480)) {
            return Err("MP4 size".into());
        }
        let stride = mt
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .map(|s| s as i32)
            .unwrap_or(-(width as i32) * 4);
        let pitch = stride.unsigned_abs() as usize;
        if !(width * 4..=width * 4 + 4096).contains(&pitch) {
            return Err("MP4 stride".into());
        }
        Ok(Self {
            source,
            width,
            height,
            stride,
            rgb: vec![0; pitch * height],
            origin: None,
            start: 0,
            next: 0,
        })
    }
    pub unsafe fn frame(&mut self, time: i64) -> Result<(&[u8], usize, usize, i32)> {
        // Use source timestamps even when the stream and the clip have different rates.
        let mut restarted = false;
        for _ in 0..16 {
            if time < self.next {
                break;
            }
            let (mut flags, mut ts, mut sample) = (0, 0, None);
            self.source.ReadSample(
                VIDEO,
                0,
                None,
                Some(&mut flags),
                Some(&mut ts),
                Some(&mut sample),
            )?;
            if flags
                & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0) as u32
                != 0
            {
                return Err("MP4 changed".into());
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                if restarted || self.origin.is_none() {
                    return Err("empty MP4".into());
                }
                self.source
                    .SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(0i64))?;
                self.start = self.next;
                self.origin = None;
                restarted = true;
                continue;
            }
            let Some(s) = sample else { continue };
            let relative = ts.saturating_sub(*self.origin.get_or_insert(ts)).max(0);
            let duration = s.GetSampleDuration().unwrap_or(333333).clamp(1, 10_000_000);
            self.next = self.start.saturating_add(relative).saturating_add(duration);
            if self.next <= time {
                continue;
            }
            let buf = s.ConvertToContiguousBuffer()?;
            let (mut ptr, mut used) = (std::ptr::null_mut(), 0);
            buf.Lock(&mut ptr, None, Some(&mut used))?;
            let valid = !ptr.is_null() && used as usize >= self.rgb.len();
            if valid {
                std::ptr::copy_nonoverlapping(ptr, self.rgb.as_mut_ptr(), self.rgb.len());
            }
            buf.Unlock()?;
            if !valid {
                return Err("short MP4 frame".into());
            }
        }
        if time >= self.next {
            return Err("MP4 timestamps".into());
        }
        Ok((&self.rgb, self.width, self.height, self.stride))
    }
}
