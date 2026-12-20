use std::ffi::c_void;

use windows::core::{Interface, Result};
use windows::Win32::Graphics::Gdi::AddFontMemResourceEx;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_CONTAINER_TYPE_WOFF2, IDWriteFactory, IDWriteFactory5, IDWriteFontCollection1,
    IDWriteInMemoryFontFileLoader,
};

const FONTS: &[&[u8]] = &[
    include_bytes!("../../src/assets/fonts/poppins-latin-500-normal.woff2"),
    include_bytes!("../../src/assets/fonts/poppins-latin-600-normal.woff2"),
    include_bytes!("../../src/assets/fonts/inter-latin-400-normal.woff2"),
    include_bytes!("../../src/assets/fonts/inter-latin-500-normal.woff2"),
    include_bytes!("../../src/assets/fonts/inter-latin-600-normal.woff2"),
];

pub struct Fonts {
    pub collection: Option<IDWriteFontCollection1>,
    loader: Option<IDWriteInMemoryFontFileLoader>,
    factory: Option<IDWriteFactory>,
}

impl Fonts {
    pub fn load(dw: &IDWriteFactory) -> Self {
        match load_inner(dw) {
            Ok((collection, loader)) => Self {
                collection: Some(collection),
                loader: Some(loader),
                factory: Some(dw.clone()),
            },
            Err(_) => Self { collection: None, loader: None, factory: None },
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        if let (Some(dw), Some(loader)) = (&self.factory, &self.loader) {
            // SAFETY: loader was registered on dw in load_inner and is unregistered once on drop.
            unsafe {
                let _ = dw.UnregisterFontFileLoader(loader);
            }
        }
    }
}

fn load_inner(dw: &IDWriteFactory) -> Result<(IDWriteFontCollection1, IDWriteInMemoryFontFileLoader)> {
    let f5: IDWriteFactory5 = dw.cast()?;
    // SAFETY: f5 and dw are valid DirectWrite factory interfaces.
    let loader = unsafe { f5.CreateInMemoryFontFileLoader()? };
    unsafe { dw.RegisterFontFileLoader(&loader)? };

    let res = (|| -> Result<IDWriteFontCollection1> {
        // SAFETY: builder is created from f5 and used on this thread.
        let builder = unsafe { f5.CreateFontSetBuilder()? };
        for woff2 in FONTS {
            // SAFETY: woff2 is a 'static byte slice for the call duration.
            let stream = unsafe {
                f5.UnpackFontFile(
                    DWRITE_CONTAINER_TYPE_WOFF2,
                    woff2.as_ptr().cast(),
                    woff2.len() as u32,
                )?
            };
            let size = unsafe { stream.GetFileSize()? };
            let mut start: *mut c_void = std::ptr::null_mut();
            let mut ctx: *mut c_void = std::ptr::null_mut();
            unsafe { stream.ReadFileFragment(&mut start, 0, size, &mut ctx)? };
            let copied = unsafe {
                let bytes = std::slice::from_raw_parts(start.cast::<u8>(), size as usize).to_vec();
                stream.ReleaseFileFragment(ctx);
                bytes
            };
            // Same face for the GDI editor; private to this process, freed at exit.
            let mut added = 0u32;
            // SAFETY: copied is a complete font file; GDI takes its own copy.
            let _ = unsafe { AddFontMemResourceEx(copied.as_ptr().cast(), copied.len() as u32, None, &mut added) };
            // ownerobject = None copies copied into DirectWrite-managed memory.
            let file = unsafe {
                loader.CreateInMemoryFontFileReference(
                    dw,
                    copied.as_ptr().cast(),
                    copied.len() as u32,
                    None,
                )?
            };
            unsafe { builder.AddFontFile(&file)? };
        }
        let set = unsafe { builder.CreateFontSet()? };
        unsafe { f5.CreateFontCollectionFromFontSet(&set) }
    })();

    match res {
        Ok(col) => Ok((col, loader)),
        Err(e) => {
            // SAFETY: loader was registered above.
            unsafe {
                let _ = dw.UnregisterFontFileLoader(&loader);
            }
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::{w, BOOL};
    use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, DWRITE_FACTORY_TYPE_SHARED};

    #[test]
    fn loads_poppins_and_inter() {
        let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
        let fonts = Fonts::load(&dw);
        let col = fonts.collection.as_ref().expect("font collection loaded");
        for name in [w!("Poppins"), w!("Inter")] {
            let mut idx = 0u32;
            let mut exists = BOOL::default();
            unsafe { col.FindFamilyName(name, &mut idx, &mut exists) }.unwrap();
            assert!(exists.as_bool(), "missing font family");
        }
    }
}
