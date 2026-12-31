use std::slice;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Text {
    data: *const u8,
    len: usize,
}
impl Text {
    // SAFETY: the graph adapter supplies a live string for the entire call.
    pub(crate) unsafe fn bytes(&self) -> &[u8] {
        unsafe { slice::from_raw_parts(self.data, self.len) }
    }
}
