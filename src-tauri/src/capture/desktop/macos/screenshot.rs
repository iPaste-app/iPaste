//! Load ScreenCaptureKit on demand so iPaste can still launch on older macOS.
//! Only retained CGImages cross from the completion handlers to the worker;
//! callbacks never borrow the worker's frame or stack, even on timeout.
use super::Rect;
use block2::RcBlock;
use objc2::{
    msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyClass, AnyObject},
};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize, Type};
use objc2_core_graphics::{CGDirectDisplayID, CGImage};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use std::{
    sync::{mpsc, OnceLock},
    time::Duration,
};

type Snapshot = (Rect, CFRetained<CGImage>);
type Reply = Result<Snapshot, String>;

struct ScreenCaptureKit {
    content: &'static AnyClass,
    filter: &'static AnyClass,
    configuration: &'static AnyClass,
    manager: &'static AnyClass,
}

impl ScreenCaptureKit {
    fn load() -> Option<Self> {
        let path = NSString::from_str("/System/Library/Frameworks/ScreenCaptureKit.framework");
        let bundle = NSBundle::bundleWithPath(&path)?;
        if !bundle.isLoaded() && !unsafe { bundle.load() } {
            return None;
        }
        Some(Self {
            content: AnyClass::get(c"SCShareableContent")?,
            filter: AnyClass::get(c"SCContentFilter")?,
            configuration: AnyClass::get(c"SCStreamConfiguration")?,
            manager: AnyClass::get(c"SCScreenshotManager")?,
        })
    }

    // SAFETY: display is an SCDisplay provided by SCShareableContent. The
    // framework copies the completion block and retains the request objects.
    unsafe fn request(
        &self,
        display: &AnyObject,
        source: CGRect,
        part: Rect,
        cursor: bool,
        sender: mpsc::Sender<Reply>,
    ) {
        let complete = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
            let result = unsafe { image.as_ref() }
                .map(|image| (part, image.retain()))
                .ok_or_else(|| failure(unsafe { error.as_ref() }));
            let _ = sender.send(result);
        });
        unsafe {
            let empty = NSArray::<AnyObject>::new();
            let filter: Allocated<AnyObject> = msg_send![self.filter, alloc];
            let filter: Retained<AnyObject> =
                msg_send![filter, initWithDisplay: display, excludingWindows: &*empty];
            let config: Retained<AnyObject> = msg_send![self.configuration, new];
            let _: () = msg_send![&*config, setSourceRect: source];
            let _: () = msg_send![&*config, setWidth: part.width as usize];
            let _: () = msg_send![&*config, setHeight: part.height as usize];
            let _: () = msg_send![&*config, setScalesToFit: true];
            let _: () = msg_send![&*config, setShowsCursor: cursor];
            let _: () = msg_send![self.manager,
                captureImageWithFilter: &*filter,
                configuration: &*config,
                completionHandler: &*complete,
            ];
        }
    }
}

fn failure(error: Option<&NSError>) -> String {
    error
        .map(|e| e.localizedDescription().to_string())
        .unwrap_or_else(|| "ScreenCaptureKit returned no image".into())
}

pub(super) fn images(
    parts: Vec<(CGDirectDisplayID, Rect, Rect)>,
    scale: f64,
    cursor: bool,
) -> Result<Vec<Snapshot>, String> {
    static KIT: OnceLock<Option<ScreenCaptureKit>> = OnceLock::new();
    let kit = KIT
        .get_or_init(ScreenCaptureKit::load)
        .as_ref()
        .ok_or("ScreenCaptureKit is unavailable")?;
    let count = parts.len();
    let (sender, receiver) = mpsc::channel();
    let ready = RcBlock::new(move |content: *mut AnyObject, error: *mut NSError| {
        let Some(content) = (unsafe { content.as_ref() }) else {
            let _ = sender.send(Err(failure(unsafe { error.as_ref() })));
            return;
        };
        // `displays` is an NSArray<SCDisplay *>; sourceRect is local to each
        // display in points, whereas width/height are the requested output pixels.
        let displays: Retained<NSArray<AnyObject>> = unsafe { msg_send![content, displays] };
        for &(id, screen, part) in &parts {
            let display = (0..displays.count())
                .map(|i| displays.objectAtIndex(i))
                .find(|display| {
                    let display_id: CGDirectDisplayID = unsafe { msg_send![&**display, displayID] };
                    display_id == id
                });
            let Some(display) = display else {
                let _ = sender.send(Err("Display changed during capture".into()));
                return;
            };
            let source = CGRect::new(
                CGPoint::new(
                    f64::from(part.x - screen.x) / scale,
                    f64::from(part.y - screen.y) / scale,
                ),
                CGSize::new(
                    f64::from(part.width) / scale,
                    f64::from(part.height) / scale,
                ),
            );
            unsafe { kit.request(&display, source, part, cursor, sender.clone()) };
        }
    });
    unsafe {
        let _: () = msg_send![kit.content,
            getShareableContentExcludingDesktopWindows: false,
            onScreenWindowsOnly: true,
            completionHandler: &*ready,
        ];
    }
    drop(ready);
    (0..count)
        .map(|_| {
            receiver
                .recv_timeout(Duration::from_secs(5))
                .map_err(|e| format!("ScreenCaptureKit: {e}"))?
        })
        .collect()
}
