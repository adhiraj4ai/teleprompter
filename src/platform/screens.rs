//! The computer's displays, for docking the Prompter under the camera.

use crate::settings::camera::Screen;

/// Every display, the main one first. Empty where the OS can't be asked.
pub fn screens() -> Vec<Screen> {
    #[cfg(target_os = "macos")]
    {
        mac::screens()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSScreen;
    use objc2_foundation::{NSNumber, NSString};

    use crate::settings::camera::Screen;
    use crate::settings::{Point, Size};

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGDisplayIsBuiltin(display: u32) -> u32;
    }

    pub fn screens() -> Vec<Screen> {
        // AppKit's screen list is main-thread only; the UI runs there.
        let Some(mtm) = MainThreadMarker::new() else {
            return Vec::new();
        };
        let list = NSScreen::screens(mtm);
        // AppKit counts up from the bottom of the main display; the window system
        // counts down from its top.
        let Some(main_height) = list.iter().next().map(|s| s.frame().size.height) else {
            return Vec::new();
        };
        list.iter()
            .map(|screen| {
                let frame = screen.frame();
                let visible = screen.visibleFrame();
                let frame_top = frame.origin.y + frame.size.height;
                let menu_bar = frame_top - (visible.origin.y + visible.size.height);
                let notch = screen.safeAreaInsets().top;
                Screen {
                    origin: Point {
                        x: frame.origin.x as f32,
                        y: (main_height - frame_top) as f32,
                    },
                    size: Size {
                        width: frame.size.width as f32,
                        height: frame.size.height as f32,
                    },
                    top_inset: menu_bar.max(notch).max(0.0) as f32,
                    built_in: built_in(&screen),
                }
            })
            .collect()
    }

    fn built_in(screen: &NSScreen) -> bool {
        let key = NSString::from_str("NSScreenNumber");
        let Some(number) = screen.deviceDescription().objectForKey(&key) else {
            return false;
        };
        let Ok(number) = number.downcast::<NSNumber>() else {
            return false;
        };
        // Safety: a plain CoreGraphics query on a display id AppKit just gave us.
        unsafe { CGDisplayIsBuiltin(number.unsignedIntValue()) != 0 }
    }
}
