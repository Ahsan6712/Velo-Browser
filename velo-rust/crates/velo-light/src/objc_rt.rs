// Safe, minimal Objective-C runtime bindings for macOS AppKit & WebKit (`velo-light`).
// Uses strictly typed `transmute` trampolines over `objc_msgSend` (never C variadics)
// so arm64 (Apple Silicon) and x86_64 calling conventions are 100% ABI-exact.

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
    pub static _NSConcreteGlobalBlock: *const c_void;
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
pub unsafe fn msg0_bool(recv: Id, s: Sel) -> bool {
    let f: unsafe extern "C" fn(Id, Sel) -> bool = transmute(objc_msgSend as *const c_void);
    f(recv, s)
}

#[inline]
pub unsafe fn msg0_rect(recv: Id, s: Sel) -> NSRect {
    let f: unsafe extern "C" fn(Id, Sel) -> NSRect = transmute(objc_msgSend as *const c_void);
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
pub unsafe fn msg1_rect(recv: Id, s: Sel, r: NSRect) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, NSRect) -> Id = transmute(objc_msgSend as *const c_void);
    f(recv, s, r)
}

#[inline]
pub unsafe fn msg1_set_rect(recv: Id, s: Sel, r: NSRect) {
    let f: unsafe extern "C" fn(Id, Sel, NSRect) = transmute(objc_msgSend as *const c_void);
    f(recv, s, r);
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
pub unsafe fn msg3_user_script(recv: Id, s: Sel, src: Id, time: isize, main_only: bool) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, Id, isize, bool) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(recv, s, src, time, main_only)
}

#[inline]
pub unsafe fn msg3_compile_rules(recv: Id, s: Sel, ident: Id, json: Id, block: *const c_void) {
    let f: unsafe extern "C" fn(Id, Sel, Id, Id, *const c_void) =
        transmute(objc_msgSend as *const c_void);
    f(recv, s, ident, json, block);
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

pub unsafe fn nsurl(url_str: &str) -> Id {
    msg1_id(cls("NSURL"), sel("URLWithString:"), nsstring(url_str))
}

#[repr(C)]
pub struct BlockDescriptor {
    pub reserved: usize,
    pub size: usize,
}

#[repr(C)]
pub struct GlobalBlock2 {
    pub isa: *const c_void,
    pub flags: i32,
    pub reserved: i32,
    pub invoke: unsafe extern "C" fn(*const GlobalBlock2, Id, Id),
    pub descriptor: *const BlockDescriptor,
}

unsafe impl Sync for GlobalBlock2 {}
unsafe impl Send for GlobalBlock2 {}
