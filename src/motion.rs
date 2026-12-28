// Pull frames only while a WebView is displaying them. Keep USB timing and
// sensor polling independent of JPEG encoding and slow MP4 decoders.
use crate::codec::Encoder;
use std::{
    sync::{
        mpsc::{self, RecvTimeoutError, SyncSender},
        Arc,
    },
    time::Duration,
};
use wry::{http::Response, RequestAsyncResponder};
pub struct Request {
    pub sample: Arc<Vec<u8>>,
    pub draft: Option<Arc<crate::studio::Design>>,
    pub clip: Option<Arc<crate::clip::Preview>>,
    pub full: bool,
    pub reply: RequestAsyncResponder,
}
impl Request {
    pub fn finish(self, image: Option<Vec<u8>>) {
        self.reply.respond(
            Response::builder()
                .status(if image.is_some() { 200 } else { 503 })
                .header("Content-Type", "image/jpeg")
                .header("Cache-Control", "no-store")
                .body(image.unwrap_or_default())
                .unwrap(),
        );
    }
    fn packet(&self, changed: bool) -> Option<Vec<u8>> {
        let mut bytes = vec![u8::from(self.full)];
        if changed {
            if self.draft.is_some() || self.clip.is_some() {
                let mut sample: serde_json::Value = serde_json::from_slice(&self.sample).ok()?;
                if let Some(design) = &self.draft {
                    sample[4]["_design"] = serde_json::to_value(design.as_ref()).ok()?;
                }
                if let Some(video) = &self.clip {
                    sample[4]["_clip"] = serde_json::to_value(video.as_ref()).ok()?;
                    sample[6] = serde_json::json!("movie");
                }
                serde_json::to_writer(&mut bytes, &sample).ok()?;
            } else {
                bytes.extend_from_slice(&self.sample)
            }
        }
        Some(bytes)
    }
}
pub fn spawn() -> SyncSender<Request> {
    let (tx, rx) = mpsc::sync_channel::<Request>(1);
    std::thread::spawn(move || {
        let mut helper = None;
        let mut last = Arc::new(vec![]);
        let mut draft = None;
        let mut clip = None;
        loop {
            let req = match rx.recv_timeout(Duration::from_millis(1200)) {
                Ok(r) => r,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    helper = None;
                    draft = None;
                    clip = None;
                    last = Arc::default();
                    continue;
                }
            };
            if req.sample.is_empty() {
                req.finish(None);
                continue;
            }
            let changed = helper.is_none()
                || !Arc::ptr_eq(&last, &req.sample)
                || match (&clip, &req.clip) {
                    (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                    (None, None) => false,
                    _ => true,
                }
                || match (&draft, &req.draft) {
                    (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                    (None, None) => false,
                    _ => true,
                };
            if helper.is_none() {
                helper = Encoder::preview().ok()
            }
            let result = req
                .packet(changed)
                .and_then(|packet| helper.as_mut()?.frame(packet).ok());
            if result.is_none() {
                helper = None
            }
            last = req.sample.clone();
            draft = req.draft.clone();
            clip = req.clip.clone();
            req.finish(result);
        }
    });
    tx
}
