//! macOS pointer: posted CoreGraphics events (task 0008 D4, ADR-0012 §"Pointer adapter").
//!
//! Measured on the dev Mac: posted moves need Accessibility (dropped silently without it) and
//! land in 0.3–0.9 ms (rarely ~38 ms). With the event source's local-event suppression set to
//! 0, physical mouse movement still shows through while the camera moves the cursor at 30 Hz
//! (89 of 163 samples while the user moved the mouse; 0 of 162 with `CGWarpMouseCursorPosition`,
//! which is why warping is not used).

use std::process::Command;
use std::time::Instant;

use app_core::ports::{Desktop, DesktopRect, Point2, PointerAccess, PointerError, PointerSink};
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    CGDirectDisplayID, CGDisplayBounds, CGError, CGEvent, CGEventSource, CGEventSourceStateID,
    CGEventTapLocation, CGEventType, CGGetActiveDisplayList, CGMainDisplayID, CGMouseButton,
    CGPreflightPostEventAccess, CGRequestPostEventAccess,
};

use super::geometry::{Echo, bounding, finite, snap, user_held};

/// System Settings → Privacy & Security → Accessibility.
const ACCESSIBILITY_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
const MAX_DISPLAYS: usize = 32;

/// The macOS [`PointerSink`]. Not `Send` (the CoreGraphics event source isn't): keep it on the
/// thread that drives the controller.
#[derive(Debug)]
pub struct SystemPointer {
    source: CFRetained<CGEventSource>,
    displays: Vec<DesktopRect>,
    echo: Echo,
    epoch: Instant,
    /// When `click` last posted (for [`user_held`]).
    last_click_us: Option<u64>,
}

impl SystemPointer {
    pub fn new() -> Result<Self, PointerError> {
        let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .ok_or_else(|| PointerError::Backend("CGEventSourceCreate failed".into()))?;
        // The default 0.25 s would hide physical mouse movement after every posted move.
        CGEventSource::set_local_events_suppression_interval(Some(&source), 0.0);
        Ok(Self {
            source,
            displays: active_displays()?.0,
            echo: Echo::default(),
            epoch: Instant::now(),
            last_click_us: None,
        })
    }

    /// Asks macOS to show its Accessibility prompt (only the first time per app; afterwards it
    /// returns the current state without a prompt). The grant takes effect without a restart,
    /// but only `granted()` sees it before one (measured, see there).
    pub fn request_access(&self) -> PointerAccess {
        to_access(CGRequestPostEventAccess())
    }

    /// Opens System Settings at Privacy & Security → Accessibility.
    pub fn open_access_settings() -> Result<(), PointerError> {
        let status = Command::new("open")
            .arg(ACCESSIBILITY_SETTINGS_URL)
            .status()
            .map_err(|e| PointerError::Backend(format!("open System Settings: {e}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(PointerError::Backend(format!(
                "open System Settings: {status}"
            )))
        }
    }

    fn now_us(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_micros()).unwrap_or(u64::MAX)
    }

    fn raw_position() -> Option<Point2> {
        let event = CGEvent::new(None)?;
        let p = CGEvent::location(Some(&event));
        Some(Point2::new(p.x as f32, p.y as f32))
    }

    fn post(&self, kind: CGEventType, at: Point2) -> Result<(), PointerError> {
        self.post_with(kind, at, CGMouseButton::Left)
    }

    fn post_with(
        &self,
        kind: CGEventType,
        at: Point2,
        button: CGMouseButton,
    ) -> Result<(), PointerError> {
        let event = CGEvent::new_mouse_event(
            Some(&self.source),
            kind,
            CGPoint::new(f64::from(at.x), f64::from(at.y)),
            button,
        )
        .ok_or_else(|| PointerError::Backend("CGEventCreateMouseEvent failed".into()))?;
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        Ok(())
    }

    /// Snaps, posts a move and records it for [`Echo`].
    fn move_inner(&mut self, p: Point2) -> Result<Point2, PointerError> {
        if !finite(p) {
            return Err(PointerError::Backend(format!(
                "non-finite pointer target {p:?}"
            )));
        }
        let applied = snap(p, &self.displays);
        let before = Self::raw_position();
        let (kind, button) = move_event(held_buttons());
        self.post_with(kind, applied, button)?;
        let now = self.now_us();
        self.echo.record(p, applied, before, now);
        Ok(applied)
    }
}

/// Which mouse buttons are physically held (left, right, other), from the HID system state:
/// a real button, e.g. a mouth switch, pressed while the camera drives the cursor.
fn held_buttons() -> (bool, bool, bool) {
    let held = |b| CGEventSource::button_state(CGEventSourceStateID::HIDSystemState, b);
    (
        held(CGMouseButton::Left),
        held(CGMouseButton::Right),
        held(CGMouseButton::Center),
    )
}

/// The event a camera move is posted as. With a button held it must be that button's
/// `…MouseDragged`: a plain `MouseMoved` tells the window server and apps the button is up,
/// so a drag started with a physical button (slider, selection, CAD stroke) stops following
/// or jumps (macOS device check, 2026-11-25). Left wins over right over other.
fn move_event((left, right, other): (bool, bool, bool)) -> (CGEventType, CGMouseButton) {
    if left {
        (CGEventType::LeftMouseDragged, CGMouseButton::Left)
    } else if right {
        (CGEventType::RightMouseDragged, CGMouseButton::Right)
    } else if other {
        (CGEventType::OtherMouseDragged, CGMouseButton::Center)
    } else {
        (CGEventType::MouseMoved, CGMouseButton::Left)
    }
}

// ApplicationServices (HIServices) Accessibility trust. `Boolean` is a C `unsigned char`.
#[allow(unsafe_code)]
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
}

/// Whether posted events will land. `AXIsProcessTrusted` follows the Accessibility switch
/// live; `CGPreflightPostEventAccess` kept its launch-time answer in the `.app` (measured
/// 2026-11-19, task 0012 slice 3: switched on mid-run, AX turned true within one 3 s poll and
/// the pointer moved, preflight stayed false for the whole run). Either one is enough.
fn granted() -> bool {
    ax_trusted() || CGPreflightPostEventAccess()
}

/// Whether this process is trusted for Accessibility, queried live from TCC.
fn ax_trusted() -> bool {
    // ADR-0007: `platform` may use `unsafe` for FFI, locally and commented.
    #[allow(unsafe_code)]
    // SAFETY: no arguments, no pointers; documented as callable from any thread.
    let trusted = unsafe { AXIsProcessTrusted() };
    trusted != 0
}

fn to_access(granted: bool) -> PointerAccess {
    if granted {
        PointerAccess::Granted
    } else {
        PointerAccess::Denied
    }
}

impl PointerSink for SystemPointer {
    fn access(&self) -> PointerAccess {
        to_access(granted())
    }

    fn move_to(&mut self, p: Point2) -> Result<(), PointerError> {
        self.move_inner(p).map(|_| ())
    }

    fn click(&mut self, p: Point2) -> Result<(), PointerError> {
        // Posting without Accessibility is a silent no-op; a click is rare enough to afford
        // the ≈10 ms check and report it.
        if !granted() {
            return Err(PointerError::PermissionDenied);
        }
        let at = self.move_inner(p)?;
        // A press since the frame's reading (A7): a down + up now would end the user's drag.
        if self.buttons_held() == Some(true) {
            return Ok(());
        }
        self.last_click_us = Some(self.now_us());
        self.post(CGEventType::LeftMouseDown, at)?;
        self.post(CGEventType::LeftMouseUp, at)
    }

    fn position(&self) -> Option<Point2> {
        Self::raw_position().map(|p| self.echo.report(p, self.now_us()))
    }

    fn buttons_held(&self) -> Option<bool> {
        let (left, right, other) = held_buttons();
        Some(user_held(
            left || right || other,
            self.last_click_us,
            self.now_us(),
        ))
    }

    fn desktop(&mut self) -> Result<Desktop, PointerError> {
        let (displays, primary) = active_displays()?;
        self.displays = displays;
        let bounds = bounding(&self.displays)
            .ok_or_else(|| PointerError::Backend("no active display".into()))?;
        Ok(Desktop {
            bounds,
            displays: self.displays.clone(),
            primary,
        })
    }
}

/// Bounds of every active display in global display coordinates (points, origin at the main
/// display's top-left, y down; other displays may have negative origins), and the index of the
/// main display (menu bar, `CGMainDisplayID`) among them.
fn active_displays() -> Result<(Vec<DesktopRect>, Option<usize>), PointerError> {
    let mut ids: [CGDirectDisplayID; MAX_DISPLAYS] = [0; MAX_DISPLAYS];
    let mut count: u32 = 0;
    // ADR-0007: `platform` may use `unsafe` for FFI, locally and commented.
    #[allow(unsafe_code)]
    // SAFETY: `ids` is valid for `MAX_DISPLAYS` writes and `count` for one; CoreGraphics
    // writes at most `max_displays` ids and the count, and keeps neither pointer.
    let err = unsafe { CGGetActiveDisplayList(MAX_DISPLAYS as u32, ids.as_mut_ptr(), &mut count) };
    if err != CGError::Success {
        return Err(PointerError::Backend(format!(
            "CGGetActiveDisplayList: {err:?}"
        )));
    }
    let ids = &ids[..(count as usize).min(MAX_DISPLAYS)];
    let main = CGMainDisplayID();
    let rects = ids
        .iter()
        .map(|&id| {
            let b = CGDisplayBounds(id);
            DesktopRect {
                x: b.origin.x as f32,
                y: b.origin.y as f32,
                width: b.size.width as f32,
                height: b.size.height as f32,
            }
        })
        .collect();
    Ok((rects, ids.iter().position(|&id| id == main)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_button_turns_a_move_into_that_buttons_drag() {
        let kind = |held| move_event(held).0;
        assert_eq!(kind((false, false, false)), CGEventType::MouseMoved);
        assert_eq!(kind((true, false, false)), CGEventType::LeftMouseDragged);
        assert_eq!(kind((false, true, false)), CGEventType::RightMouseDragged);
        assert_eq!(kind((false, false, true)), CGEventType::OtherMouseDragged);
        assert_eq!(kind((true, true, true)), CGEventType::LeftMouseDragged);
        assert_eq!(move_event((false, true, false)).1, CGMouseButton::Right);
        assert_eq!(move_event((false, false, true)).1, CGMouseButton::Center);
    }
}
