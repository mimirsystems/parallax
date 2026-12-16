// Ported from longbridge/gpui-kit crates/base/src/input/base/native.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: names, theme and scrolling read through `kit_glue` (docs/code-editor.md); tests left out.
#[cfg(target_os = "macos")]
mod macos {
    use std::{ffi::c_void, mem, ptr, sync::Once};

    use objc2::{
        ffi, msg_send,
        rc::Retained,
        runtime::{AnyObject, AnyProtocol, Imp, Sel},
        sel,
    };
    use objc2_foundation::NSString;
    use parallax::gpui::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    static INSTALL_TEXT_CONTENT: Once = Once::new();

    /// The view's content type is an associated object under this key's address, so it is released with the view
    /// (a map keyed by the view's address outlived it, and handed its type to the next view at that address).
    static CONTENT_TYPE_KEY: u8 = 0;

    fn content_type_key() -> *const c_void {
        ptr::from_ref(&CONTENT_TYPE_KEY).cast()
    }

    pub fn set_text_content_type(window: &Window, content_type: Option<&str>) {
        let Some(view) = ns_view(window) else {
            return;
        };

        INSTALL_TEXT_CONTENT.call_once(|| install_text_content(view));
        if view
            .class()
            .instance_method(sel!(setContentType:))
            .is_none()
        {
            return;
        }

        let ns_content_type = content_type.map(NSString::from_str);
        let ns_content_type = ns_content_type.as_ref().map_or(ptr::null_mut(), |value| {
            Retained::as_ptr(value).cast_mut().cast::<AnyObject>()
        });

        // SAFETY: `view` is a live NSView (see `ns_view`), on the main thread GPUI's `Window` is confined to. Its class
        // answers `setContentType:` (checked above), with the `v@:@` signature this call uses; the argument is nil or
        // an NSString that `ns_content_type`'s `Retained` keeps alive until after the call.
        unsafe {
            let _: () = msg_send![view, setContentType: ns_content_type];
        }
    }

    fn ns_view(window: &Window) -> Option<&AnyObject> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return None;
        };

        // SAFETY: an AppKit window handle's `ns_view` is the non-null NSView of GPUI's window, which owns it for the
        // window's life; the returned reference borrows `window`, so it cannot outlive it.
        Some(unsafe { &*(handle.ns_view.as_ptr() as *const AnyObject) })
    }

    fn install_text_content(view: &AnyObject) {
        let class = view.class();
        let class = class as *const _ as *mut _;

        // SAFETY: `class` is the registered class of a live view, and the runtime allows adding protocols and methods
        // to a registered class (adding one that exists already is refused, not undefined). Each `Imp` is the
        // function whose real signature its type encoding states (`@@:` returns an object from self and _cmd,
        // `v@:@` takes one object); the runtime calls them only through those signatures. The encodings are
        // NUL-terminated C string literals.
        unsafe {
            let protocol = AnyProtocol::get(c"NSTextContent");
            if let Some(protocol) = protocol {
                ffi::class_addProtocol(class, protocol);
            }

            let content_type_imp: Imp = mem::transmute(
                content_type as unsafe extern "C-unwind" fn(&AnyObject, Sel) -> *mut AnyObject,
            );
            let set_content_type_imp: Imp = mem::transmute(
                set_content_type as unsafe extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject),
            );

            ffi::class_addMethod(class, sel!(contentType), content_type_imp, c"@@:".as_ptr());
            ffi::class_addMethod(
                class,
                sel!(setContentType:),
                set_content_type_imp,
                c"v@:@".as_ptr(),
            );
        }
    }

    unsafe extern "C-unwind" fn content_type(this: &AnyObject, _: Sel) -> *mut AnyObject {
        // SAFETY: `this` is the live receiver of `contentType`, and the key is a static's address. The result is
        // unretained (+0), as a getter returns it; the view's association keeps it alive.
        unsafe { ffi::objc_getAssociatedObject(this, content_type_key()) }.cast_mut()
    }

    unsafe extern "C-unwind" fn set_content_type(this: &AnyObject, _: Sel, value: *mut AnyObject) {
        // SAFETY: `this` is the live receiver of `setContentType:` and `value` nil or the object its caller passed.
        // The runtime retains `value` for `this` and releases it when replaced, set to nil, or when `this` is
        // deallocated; no other reference to `this` is written through.
        unsafe {
            ffi::objc_setAssociatedObject(
                ptr::from_ref(this).cast_mut(),
                content_type_key(),
                value,
                ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
            );
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos::set_text_content_type;

use parallax::gpui::SharedString;

/// Presentation-independent context-menu model produced by the editor.
#[derive(Default)]
pub struct NativeMenu {
    pub items: Vec<NativeMenuItem>,
}

pub enum NativeMenuItem {
    Separator,
    Action {
        label: SharedString,
        disabled: bool,
        action: Box<dyn parallax::gpui::Action>,
    },
}

impl NativeMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn menu(
        self,
        label: impl Into<SharedString>,
        action: Box<dyn parallax::gpui::Action>,
    ) -> Self {
        self.menu_with_disabled(label, false, action)
    }

    pub fn menu_with_disabled(
        mut self,
        label: impl Into<SharedString>,
        disabled: bool,
        action: Box<dyn parallax::gpui::Action>,
    ) -> Self {
        self.items.push(NativeMenuItem::Action {
            label: label.into(),
            disabled,
            action,
        });
        self
    }

    pub fn separator(mut self) -> Self {
        self.items.push(NativeMenuItem::Separator);
        self
    }
}
