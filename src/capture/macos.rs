use super::{
    CaptureError, GamerMode, Stroke,
    macos_keys::{Keys, special_key},
};
use async_channel::{Receiver, Sender, TrySendError};
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSEvent, NSEventType};
use objc2_core_foundation::{
    CFBoolean, CFData, CFMachPort, CFRetained, CFRunLoop, CFRunLoopRunResult, CFString, CFType,
    kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType, CGPreflightListenEventAccess, CGRequestListenEventAccess,
    CGSessionCopyCurrentDictionary,
};
use std::{
    cell::Cell,
    ffi::c_void,
    future::Future,
    ptr::{self, NonNull},
    sync::atomic::Ordering,
    thread,
};

const SYSTEM_DEFINED: CGEventType = CGEventType(NSEventType::SystemDefined.0 as u32);

enum Input {
    Modifier {
        key: u16,
        flags: u64,
    },
    Key {
        key: u16,
        flags: u64,
        pressed: bool,
        repeat: bool,
        keyboard_type: u32,
        text: String,
    },
    Mouse {
        button: u32,
        pressed: bool,
    },
    Media {
        data: u32,
        flags: u64,
    },
}

pub struct Keyboard {
    receiver: Receiver<Result<Input, CaptureError>>,
    gamer_mode: GamerMode,
    keys: Keys,
}

impl Keyboard {
    pub async fn open(gamer_mode: GamerMode) -> Result<Self, CaptureError> {
        if !CGPreflightListenEventAccess() && !CGRequestListenEventAccess() {
            return Err(CaptureError::InputMonitoring);
        }
        let (sender, receiver) = async_channel::bounded(64);
        let (ready, started) = async_channel::bounded(1);
        let worker_gamer_mode = gamer_mode.clone();
        thread::Builder::new()
            .name("saiki-event-tap".into())
            .spawn(move || {
                let capture = Capture {
                    sender,
                    gamer_mode: worker_gamer_mode,
                    failure: Cell::new(None),
                };
                if let Err(error) = capture.run(&ready)
                    && ready.try_send(Err(error)).is_err()
                {
                    let _ = capture.sender.force_send(Err(error));
                }
            })
            .map_err(|_| CaptureError::Keyboard)?;
        started.recv().await.map_err(|_| CaptureError::Device)??;
        Ok(Self {
            receiver,
            gamer_mode,
            keys: Keys::default(),
        })
    }

    pub async fn next_strokes(&mut self) -> Result<Vec<Stroke>, CaptureError> {
        let input = self
            .receiver
            .recv()
            .await
            .map_err(|_| CaptureError::Device)??;
        let gamer = self.gamer_mode.load(Ordering::Relaxed);
        Ok(match input {
            Input::Modifier { key, flags } => self.keys.modifier(key, flags, gamer),
            Input::Key {
                key,
                flags,
                pressed,
                repeat,
                keyboard_type,
                mut text,
            } => {
                if pressed
                    && !(gamer && repeat)
                    && special_key(key).is_none()
                    && (gamer || self.keys.uses_shortcut_label(flags))
                {
                    // This runs on the UI thread, where the macOS input source APIs are available.
                    let label = layout_label(key, keyboard_type);
                    if !label.is_empty() {
                        text = label;
                    }
                }
                self.keys
                    .keyboard(key, flags, pressed, repeat, gamer, &text)
            }
            Input::Mouse { button, pressed } if gamer => {
                Stroke::mouse_button(button, pressed).into_iter().collect()
            }
            Input::Mouse { .. } => Vec::new(),
            Input::Media { data, flags } => self.keys.media(data, flags, gamer),
        })
    }
}

pub async fn while_unlocked<F: Future<Output = Result<(), CaptureError>>>(
    capture: F,
) -> Result<(), CaptureError> {
    capture.await
}

struct Capture {
    sender: Sender<Result<Input, CaptureError>>,
    gamer_mode: GamerMode,
    failure: Cell<Option<CaptureError>>,
}

impl Capture {
    fn run(&self, ready: &Sender<Result<(), CaptureError>>) -> Result<(), CaptureError> {
        let on_console = CFString::from_str("kCGSSessionOnConsoleKey");
        let locked = CFString::from_str("CGSSessionScreenIsLocked");
        let session_active = || {
            let Some(session) = CGSessionCopyCurrentDictionary() else {
                return false;
            };
            let flag = |key: &CFString| {
                // Session dictionary entries are Core Foundation objects.
                unsafe {
                    session
                        .value(ptr::from_ref(key).cast())
                        .cast::<CFType>()
                        .as_ref()
                }
                .and_then(CFType::downcast_ref::<CFBoolean>)
                .map(CFBoolean::value)
            };
            flag(&on_console) == Some(true) && flag(&locked) != Some(true)
        };

        if !session_active() {
            return Err(CaptureError::Session);
        }
        let events = [
            CGEventType::KeyDown,
            CGEventType::KeyUp,
            CGEventType::FlagsChanged,
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
            SYSTEM_DEFINED,
        ];
        let run_loop = CFRunLoop::current().ok_or(CaptureError::Keyboard)?;
        let context = ptr::from_ref(self).cast_mut().cast();
        // Only this thread runs the source. Invalidate it before returning and dropping the context.
        let tap = unsafe {
            CGEventTapCreate(
                CGEventTapLocation::SessionEventTap,
                CGEventTapPlacement::TailAppendEventTap,
                CGEventTapOptions::ListenOnly,
                events
                    .into_iter()
                    .fold(0, |mask, event| mask | (1 << event.0)),
                Some(event_callback),
                context,
            )
        }
        .ok_or(CaptureError::Keyboard)?;
        let tap = unsafe { CFRetained::from_raw(tap) };
        let Some(source) = CFMachPort::new_run_loop_source(None, Some(&tap), 0) else {
            tap.invalidate();
            return Err(CaptureError::Keyboard);
        };
        let mode = unsafe { kCFRunLoopDefaultMode };
        run_loop.add_source(Some(&source), mode);
        let result = if ready.try_send(Ok(())).is_ok() {
            ready.close();
            loop {
                if self.sender.is_closed() {
                    break Ok(());
                }
                if !session_active() {
                    break Err(CaptureError::Session);
                }
                if let Some(error) = self.failure.get() {
                    break Err(error);
                }
                if autoreleasepool(|_| CFRunLoop::run_in_mode(mode, 0.1, false))
                    == CFRunLoopRunResult::Finished
                {
                    break Err(CaptureError::Device);
                }
            }
        } else {
            Ok(())
        };
        source.invalidate();
        tap.invalidate();
        result
    }
}

fn read_input(kind: CGEventType, event: &CGEvent, gamer_mode: &GamerMode) -> Option<Input> {
    let flags = CGEvent::flags(Some(event)).bits();
    let field = |name| CGEvent::integer_value_field(Some(event), name);
    let key = || field(CGEventField::KeyboardEventKeycode) as u16;
    match kind {
        CGEventType::FlagsChanged => Some(Input::Modifier { key: key(), flags }),
        CGEventType::KeyDown | CGEventType::KeyUp => {
            let pressed = kind == CGEventType::KeyDown;
            Some(Input::Key {
                key: key(),
                flags,
                pressed,
                repeat: field(CGEventField::KeyboardEventAutorepeat) != 0,
                keyboard_type: field(CGEventField::KeyboardEventKeyboardType) as u32,
                text: if pressed {
                    event_text(event)
                } else {
                    String::new()
                },
            })
        }
        SYSTEM_DEFINED => {
            let native = NSEvent::eventWithCGEvent(event)?;
            if native.r#type() == NSEventType::SystemDefined && native.subtype().0 == 8
            // NX_SUBTYPE_AUX_CONTROL_BUTTONS
            {
                return Some(Input::Media {
                    data: native.data1() as u32,
                    flags,
                });
            }
            None
        }
        _ if gamer_mode.load(Ordering::Relaxed) => {
            let button = match kind {
                CGEventType::LeftMouseDown | CGEventType::LeftMouseUp => 1,
                CGEventType::RightMouseDown | CGEventType::RightMouseUp => 2,
                CGEventType::OtherMouseDown | CGEventType::OtherMouseUp => {
                    field(CGEventField::MouseEventButtonNumber) as u32 + 1
                }
                _ => return None,
            };
            let pressed = matches!(
                kind,
                CGEventType::LeftMouseDown
                    | CGEventType::RightMouseDown
                    | CGEventType::OtherMouseDown
            );
            Some(Input::Mouse { button, pressed })
        }
        _ => None,
    }
}

unsafe extern "C-unwind" fn event_callback(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: *mut CGEvent,
    context: *mut c_void,
) -> *mut CGEvent {
    // The capture lives on the worker stack until its run-loop source is invalidated.
    let capture = unsafe { &*context.cast::<Capture>() };
    if matches!(
        kind,
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
    ) {
        capture.failure.set(Some(CaptureError::Device));
    } else if capture.failure.get().is_none()
        && !capture.sender.is_closed()
        && let Some(event) = unsafe { event.as_ref() }
        && let Some(input) = read_input(kind, event, &capture.gamer_mode)
        && matches!(
            capture.sender.try_send(Ok(input)),
            Err(TrySendError::Full(_))
        )
    {
        // Dropping a release could leave a card held indefinitely.
        capture.failure.set(Some(CaptureError::Device));
    }
    event
}

// The callback can receive a disabled notification without an input event.
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C-unwind" {
    fn CGEventTapCreate(
        location: CGEventTapLocation,
        placement: CGEventTapPlacement,
        options: CGEventTapOptions,
        mask: u64,
        callback: Option<
            unsafe extern "C-unwind" fn(
                CGEventTapProxy,
                CGEventType,
                *mut CGEvent,
                *mut c_void,
            ) -> *mut CGEvent,
        >,
        context: *mut c_void,
    ) -> Option<NonNull<CFMachPort>>;
}

fn event_text(event: &CGEvent) -> String {
    let mut text = [0u16; 32];
    let mut count = 0;
    unsafe {
        CGEvent::keyboard_get_unicode_string(
            Some(event),
            text.len() as _,
            &mut count,
            text.as_mut_ptr(),
        );
    }
    String::from_utf16_lossy(&text[..(count as usize).min(text.len())])
}

fn layout_label(key: u16, keyboard_type: u32) -> String {
    // TIS supplies the active layout so a shortcut retains its physical key label
    // when Quartz attaches a control character or Option-generated text.
    let Some(source) = (unsafe { TISCopyCurrentKeyboardLayoutInputSource() }) else {
        return String::new();
    };
    let Some(layout) =
        (unsafe { TISGetInputSourceProperty(&source, kTISPropertyUnicodeKeyLayoutData) })
            .and_then(CFType::downcast_ref::<CFData>)
    else {
        return String::new();
    };
    if layout.is_empty() {
        return String::new();
    }
    let mut dead_key = 0;
    let mut text = [0u16; 16];
    let mut count = 0;
    let status = unsafe {
        UCKeyTranslate(
            layout.byte_ptr().cast(),
            key,
            0, // kUCKeyActionDown
            0, // Unmodified label
            keyboard_type,
            1, // kUCKeyTranslateNoDeadKeysMask
            &mut dead_key,
            text.len() as u32,
            &mut count,
            text.as_mut_ptr(),
        )
    };
    if status == 0 {
        String::from_utf16_lossy(&text[..(count as usize).min(text.len())])
    } else {
        String::new()
    }
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: &'static CFString;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> Option<CFRetained<CFType>>;
    fn TISGetInputSourceProperty<'a>(source: &'a CFType, key: &CFString) -> Option<&'a CFType>;
    fn UCKeyTranslate(
        layout: *const c_void,
        key: u16,
        action: u16,
        modifiers: u32,
        keyboard_type: u32,
        options: u32,
        dead_key: *mut u32,
        capacity: u32,
        count: *mut u32,
        text: *mut u16,
    ) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_events_use_queue_capacity_only_in_gamer_mode() {
        let (sender, receiver) = async_channel::bounded(1);
        let capture = Capture {
            sender,
            gamer_mode: GamerMode::default(),
            failure: Cell::new(None),
        };
        let event = CGEvent::new(None).expect("create test event");
        let dispatch = |kind| {
            // The test owns both objects throughout this synchronous callback.
            unsafe {
                event_callback(
                    ptr::null_mut(),
                    kind,
                    CFRetained::as_ptr(&event).as_ptr(),
                    ptr::from_ref(&capture).cast_mut().cast(),
                );
            }
        };

        dispatch(CGEventType::LeftMouseDown);
        dispatch(CGEventType::LeftMouseUp);
        dispatch(CGEventType::FlagsChanged);
        assert!(matches!(
            receiver.try_recv(),
            Ok(Ok(Input::Modifier { .. }))
        ));
        assert_eq!(capture.failure.get(), None);

        capture.gamer_mode.store(true, Ordering::Relaxed);
        dispatch(CGEventType::LeftMouseDown);
        assert!(matches!(
            receiver.try_recv(),
            Ok(Ok(Input::Mouse {
                button: 1,
                pressed: true
            }))
        ));
    }
}
