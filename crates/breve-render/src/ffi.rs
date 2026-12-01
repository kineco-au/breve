//! The parts of Verovio's C API (`tools/c_wrapper.h`) that are used.

use std::ffi::{c_char, c_int, c_void};

unsafe extern "C" {
    pub fn vrvToolkit_constructorResourcePath(resource_path: *const c_char) -> *mut c_void;
    pub fn vrvToolkit_destructor(tk: *mut c_void);
    pub fn vrvToolkit_resetOptions(tk: *mut c_void);
    pub fn vrvToolkit_resetXmlIdSeed(tk: *mut c_void, seed: c_int);
    pub fn vrvToolkit_setOptions(tk: *mut c_void, options: *const c_char) -> bool;
    pub fn vrvToolkit_loadData(tk: *mut c_void, data: *const c_char) -> bool;
    pub fn vrvToolkit_getPageCount(tk: *mut c_void) -> c_int;
    pub fn vrvToolkit_renderToSVG(
        tk: *mut c_void,
        page: c_int,
        xml_declaration: bool,
    ) -> *const c_char;
    pub fn vrvToolkit_getLog(tk: *mut c_void) -> *const c_char;
}
