use super::ffi::{Api, Buffer, Ptr};
use std::{
    ffi::CString,
    ptr,
    time::{Duration, Instant},
};

const STATE_CHANGE_FAILURE: i32 = 0;
const STATE_NULL: i32 = 1;
const STATE_PLAYING: i32 = 4;
const MESSAGE_EOS: u32 = 1;
const MESSAGE_ERROR: u32 = 2;
const FLOW_OK: i32 = 0;

/// An immutable, owned buffer. appsrc may outlive the caller's borrowed image.
pub(super) struct Frame {
    api: &'static Api,
    buffer: *mut Buffer,
}

impl Frame {
    pub(super) fn new(
        api: &'static Api,
        rgba: &[u8],
        at: Duration,
        duration: Duration,
    ) -> Result<Self, String> {
        // The all-ones clock value is reserved for GST_CLOCK_TIME_NONE.
        if duration.is_zero() || at.as_nanos() + duration.as_nanos() >= u128::from(u64::MAX) {
            return Err("Invalid MP4 frame time".into());
        }
        unsafe {
            let buffer = (api.gst_buffer_new_allocate)(ptr::null_mut(), rgba.len(), ptr::null_mut());
            if buffer.is_null() {
                return Err("GStreamer could not allocate a video frame".into());
            }
            let frame = Self { api, buffer };
            let copied = (api.gst_buffer_fill)(buffer, 0, rgba.as_ptr().cast(), rgba.len());
            if copied != rgba.len() {
                return Err("GStreamer could not copy a video frame".into());
            }
            // Only mutate the freshly allocated buffer before handing out refs.
            (*buffer).pts = at.as_nanos() as u64;
            (*buffer).dts = (*buffer).pts;
            (*buffer).duration = duration.as_nanos() as u64;
            Ok(frame)
        }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe { (self.api.gst_mini_object_unref)(self.buffer.cast()) };
    }
}

pub(super) struct Pipeline {
    api: &'static Api,
    root: Ptr,
    source: Ptr,
    bus: Ptr,
}

impl Pipeline {
    pub(super) fn start(api: &'static Api, description: &str) -> Result<Self, String> {
        let description = CString::new(description).map_err(|e| e.to_string())?;
        unsafe {
            let mut error = ptr::null_mut();
            let root = (api.gst_parse_launch)(description.as_ptr(), &mut error);
            if root.is_null() {
                return Err(api.take_error(error));
            }
            // A recoverable parse error can return a partial pipeline as well.
            let mut pipe = Self {
                api,
                root,
                source: ptr::null_mut(),
                bus: ptr::null_mut(),
            };
            if !error.is_null() {
                return Err(api.take_error(error));
            }
            pipe.source = (api.gst_bin_get_by_name)(root, c"frames".as_ptr());
            pipe.bus = (api.gst_element_get_bus)(root);
            if pipe.source.is_null() || pipe.bus.is_null() {
                return Err("Incomplete GStreamer pipeline".into());
            }
            // Do not wait for preroll: negotiation can require the first buffer.
            let state = (api.gst_element_set_state)(root, STATE_PLAYING);
            pipe.check(Duration::ZERO)?;
            if state == STATE_CHANGE_FAILURE {
                return Err("GStreamer could not start the encoder".into());
            }
            Ok(pipe)
        }
    }

    /// Only an EOS from the pipeline (not appsrc accepting EOS) commits the MP4.
    fn poll(&self, wait: Duration) -> Result<bool, String> {
        unsafe {
            let message = (self.api.gst_bus_timed_pop_filtered)(
                self.bus,
                wait.as_nanos() as u64,
                MESSAGE_ERROR | MESSAGE_EOS,
            );
            if message.is_null() {
                return Ok(false);
            }
            let result = if (*message).kind == MESSAGE_ERROR {
                let mut error = ptr::null_mut();
                (self.api.gst_message_parse_error)(message, &mut error, ptr::null_mut());
                Err(self.api.take_error(error))
            } else {
                Ok(true)
            };
            (self.api.gst_mini_object_unref)(message.cast());
            result
        }
    }

    fn check(&self, wait: Duration) -> Result<(), String> {
        if self.poll(wait)? {
            return Err("Unexpected GStreamer end of stream".into());
        }
        Ok(())
    }

    pub(super) fn push(&self, frame: &Frame, deadline: Instant) -> Result<(), String> {
        // One producer, one queued frame. Never block inside appsrc, silently
        // drop frames or allow an unbounded backlog if the driver stalls.
        while unsafe { (self.api.gst_app_src_get_current_level_bytes)(self.source) } != 0 {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("GStreamer video encoder stalled".into());
            }
            self.check(remaining.min(Duration::from_millis(2)))?;
        }
        let flow = unsafe {
            // push_buffer consumes this reference even on a non-OK flow return.
            let buffer = (self.api.gst_mini_object_ref)(frame.buffer.cast());
            (self.api.gst_app_src_push_buffer)(self.source, buffer.cast())
        };
        self.check(Duration::ZERO)?;
        if flow != FLOW_OK {
            return Err(format!("GStreamer rejected a video frame ({flow})"));
        }
        Ok(())
    }

    pub(super) fn finish(&self, deadline: Instant) -> Result<(), String> {
        let flow = unsafe { (self.api.gst_app_src_end_of_stream)(self.source) };
        if flow != FLOW_OK {
            self.check(Duration::ZERO)?;
            return Err(format!("GStreamer rejected end of stream ({flow})"));
        }
        if !self.poll(deadline.saturating_duration_since(Instant::now()))? {
            return Err("GStreamer timed out finalizing MP4".into());
        }
        Ok(())
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        // Cancellation skips EOS. NULL stops streaming before the encoder can
        // close or rewind the borrowed output fd. Both getters return full refs.
        unsafe {
            (self.api.gst_element_set_state)(self.root, STATE_NULL);
            for object in [self.source, self.bus, self.root] {
                if !object.is_null() {
                    (self.api.gst_object_unref)(object);
                }
            }
        }
    }
}
