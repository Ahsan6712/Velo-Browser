// Minimal typed Objective-C runtime bindings for Velo Update Wizard (`velo-updater`).
#![allow(dead_code)]

use std::ffi::{c_char, c_void, CString};
use std::mem::transmute;

pub type Id = *mut c_void;
pub type Class = *mut c_void;
pub type Sel = *mut c_void;
pub type Imp = *const c_void;

pub const NIL: Id = std::ptr::null_mut();

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct NSPoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct NSSize {
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct NSRect {
    pub origin: NSPoint,
    pub size: NSSize,
}

impl NSRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NSPoint { x, y },
            size: NSSize { width, height },
        }
    }
}

extern "C" {
    pub fn objc_getClass(name: *const c_char) -> Class;
    pub fn objc_getProtocol(name: *const c_char) -> *mut c_void;
    pub fn sel_registerName(name: *const c_char) -> Sel;
    pub fn objc_msgSend();
    pub fn objc_allocateClassPair(
        superclass: Class,
        name: *const c_char,
        extra_bytes: usize,
    ) -> Class;
    pub fn class_addMethod(cls: Class, name: Sel, imp: Imp, types: *const c_char) -> bool;
    pub fn class_addProtocol(cls: Class, protocol: *mut c_void) -> bool;
    pub fn objc_registerClassPair(cls: Class);
}

#[inline]
pub fn cls(name: &str) -> Class {
    let c = CString::new(name).unwrap();
    unsafe { objc_getClass(c.as_ptr()) }
}

#[inline]
pub fn sel(name: &str) -> Sel {
    let c = CString::new(name).unwrap();
    unsafe { sel_registerName(c.as_ptr()) }
}

#[inline]
pub unsafe fn msg0(recv: Id, s: Sel) -> Id {
    let f: unsafe extern "C" fn(Id, Sel) -> Id = transmute(objc_msgSend as *const c_void);
    f(recv, s)
}

#[inline]
pub unsafe fn msg0_void(recv: Id, s: Sel) {
    let f: unsafe extern "C" fn(Id, Sel) = transmute(objc_msgSend as *const c_void);
    f(recv, s);
}

#[inline]
pub unsafe fn msg0_isize(recv: Id, s: Sel) -> isize {
    let f: unsafe extern "C" fn(Id, Sel) -> isize = transmute(objc_msgSend as *const c_void);
    f(recv, s)
}

#[inline]
pub unsafe fn msg1_id(recv: Id, s: Sel, a: Id) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, Id) -> Id = transmute(objc_msgSend as *const c_void);
    f(recv, s, a)
}

#[inline]
pub unsafe fn msg1_void(recv: Id, s: Sel, a: Id) {
    let f: unsafe extern "C" fn(Id, Sel, Id) = transmute(objc_msgSend as *const c_void);
    f(recv, s, a);
}

#[inline]
pub unsafe fn msg1_bool(recv: Id, s: Sel, a: bool) {
    let f: unsafe extern "C" fn(Id, Sel, bool) = transmute(objc_msgSend as *const c_void);
    f(recv, s, a);
}

#[inline]
pub unsafe fn msg1_usize(recv: Id, s: Sel, a: usize) {
    let f: unsafe extern "C" fn(Id, Sel, usize) = transmute(objc_msgSend as *const c_void);
    f(recv, s, a);
}

#[inline]
pub unsafe fn msg1_isize(recv: Id, s: Sel, a: isize) -> bool {
    let f: unsafe extern "C" fn(Id, Sel, isize) -> bool = transmute(objc_msgSend as *const c_void);
    f(recv, s, a)
}

#[inline]
pub unsafe fn msg2_id(recv: Id, s: Sel, a: Id, b: Id) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, Id, Id) -> Id = transmute(objc_msgSend as *const c_void);
    f(recv, s, a, b)
}

#[inline]
pub unsafe fn msg2_void(recv: Id, s: Sel, a: Id, b: Id) {
    let f: unsafe extern "C" fn(Id, Sel, Id, Id) = transmute(objc_msgSend as *const c_void);
    f(recv, s, a, b);
}

#[inline]
pub unsafe fn msg2_rect_id(recv: Id, s: Sel, r: NSRect, cfg: Id) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, NSRect, Id) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(recv, s, r, cfg)
}

#[inline]
pub unsafe fn msg3_menu_item(recv: Id, s: Sel, title: Id, action: Sel, key: Id) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, Id, Sel, Id) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(recv, s, title, action, key)
}

#[inline]
pub unsafe fn msg4_window(
    recv: Id,
    s: Sel,
    rect: NSRect,
    style: usize,
    backing: usize,
    defer: bool,
) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, NSRect, usize, usize, bool) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(recv, s, rect, style, backing, defer)
}

pub unsafe fn nsstring(s: &str) -> Id {
    let c = CString::new(s.replace('\0', "")).unwrap_or_else(|_| CString::new("").unwrap());
    let f: unsafe extern "C" fn(Class, Sel, *const c_char) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(cls("NSString"), sel("stringWithUTF8String:"), c.as_ptr())
}

pub unsafe fn nsstring_to_rust(ns: Id) -> String {
    if ns.is_null() {
        return String::new();
    }
    let f: unsafe extern "C" fn(Id, Sel) -> *const c_char =
        transmute(objc_msgSend as *const c_void);
    let ptr = f(ns, sel("UTF8String"));
    if ptr.is_null() {
        return String::new();
    }
    std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
}
