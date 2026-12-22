//! D3D11 -> composition swap chain -> Direct2D, presented via DirectComposition.
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, IDXGISwapChain2,
    DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::System::Memory::{GetProcessHeap, HeapOptimizeResources, HeapSetInformation};
use windows::Win32::System::Threading::WaitForSingleObjectEx;

/// Same layout as the Win32 HEAP_OPTIMIZE_RESOURCES_INFORMATION (two u32).
#[repr(C)]
struct HeapOptimizeInfo {
    version: u32,
    flags: u32,
}

pub struct Gfx {
    d3d_ctx: ID3D11DeviceContext,
    dxgi_device3: IDXGIDevice3,
    dc: ID2D1DeviceContext,
    d2d_device: ID2D1Device,
    dw_factory: IDWriteFactory,
    swap_chain: IDXGISwapChain2,
    waitable: HANDLE,
    scale: f32,
    _dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
}

impl Gfx {
    /// w/h are physical pixels; scale = dpi / 96 (set as the D2D context DPI).
    pub fn new(hwnd: HWND, w: i32, h: i32, scale: f32) -> Result<Self> {
        let (d3d_device, d3d_ctx) = create_d3d_device(D3D_DRIVER_TYPE_HARDWARE)
            .or_else(|_| create_d3d_device(D3D_DRIVER_TYPE_WARP))?;

        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let dxgi_device3: IDXGIDevice3 = dxgi_device.cast()?;

        // SAFETY: dxgi_device is a live DXGI device; adapter and parent factory are valid COM objects.
        let (adapter, dxgi_factory) = unsafe {
            let adapter = dxgi_device.GetAdapter()?;
            let factory: IDXGIFactory2 = adapter.GetParent()?;
            (adapter, factory)
        };
        drop(adapter);

        // SAFETY: single-threaded factory creation with no extra options; device and context are created on our live dxgi_device.
        let (d2d_device, dc, dw_factory) = unsafe {
            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d_device: ID2D1Device = d2d_factory.CreateDevice(&dxgi_device)?;
            let dc = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let dpi = 96.0 * scale;
            dc.SetDpi(dpi, dpi);
            let dw_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            (d2d_device, dc, dw_factory)
        };

        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w.max(1) as u32,
            Height: h.max(1) as u32,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
            ..Default::default()
        };

        // SAFETY: dxgi_device and desc are valid; composition swap chain is cast to IDXGISwapChain2 because FRAME_LATENCY_WAITABLE_OBJECT is set.
        let swap_chain1: IDXGISwapChain1 =
            unsafe { dxgi_factory.CreateSwapChainForComposition(&dxgi_device, &desc, None)? };
        let swap_chain: IDXGISwapChain2 = swap_chain1.cast()?;
        // SAFETY: swap_chain was created with FRAME_LATENCY_WAITABLE_OBJECT.
        let waitable = unsafe {
            swap_chain.SetMaximumFrameLatency(1)?;
            swap_chain.GetFrameLatencyWaitableObject()
        };

        // SAFETY: dxgi_device, hwnd, and swap_chain are valid COM/window handles owned by this thread.
        let (dcomp_device, dcomp_target, dcomp_visual) = unsafe {
            let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
            let dcomp_target = dcomp_device.CreateTargetForHwnd(hwnd, true)?;
            let dcomp_visual = dcomp_device.CreateVisual()?;
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp_device.Commit()?;
            (dcomp_device, dcomp_target, dcomp_visual)
        };

        Ok(Self {
            d3d_ctx,
            dxgi_device3,
            dc,
            d2d_device,
            dw_factory,
            swap_chain,
            waitable,
            scale,
            _dcomp_device: dcomp_device,
            _dcomp_target: dcomp_target,
            _dcomp_visual: dcomp_visual,
        })
    }

    pub fn dw_factory(&self) -> IDWriteFactory {
        self.dw_factory.clone()
    }

    /// Block on the swap chain frame-latency waitable object.
    pub fn wait_frame(&self) {
        // SAFETY: waitable is a valid swap-chain waitable handle owned by Gfx.
        unsafe {
            let _ = WaitForSingleObjectEx(self.waitable, 100, false);
        }
    }

    /// BeginDraw, clear transparent, run `f`, EndDraw, SetTarget(None), Present(1).
    /// Err means the device must be rebuilt.
    pub fn draw(
        &mut self,
        f: impl FnOnce(&ID2D1DeviceContext, &IDWriteFactory) -> Result<()>,
    ) -> Result<()> {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0 * self.scale,
            dpiY: 96.0 * self.scale,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };

        // SAFETY: back buffer 0 is a valid IDXGISurface matching BGRA8 premultiplied format.
        let (target, draw_res, end_res) = unsafe {
            let surface: IDXGISurface = self.swap_chain.GetBuffer(0)?;
            let target = self.dc.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
            self.dc.SetTarget(&target);
            self.dc.BeginDraw();
            self.dc.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            let draw_res = f(&self.dc, &self.dw_factory);
            let end_res = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            (target, draw_res, end_res)
        };
        drop(target);

        draw_res?;
        end_res?;
        // SAFETY: swap_chain is valid; sync interval 1 presents on the next vblank.
        unsafe {
            self.swap_chain.Present(1, DXGI_PRESENT(0)).ok()?;
        }
        Ok(())
    }

    /// Release driver-held memory (ClearResources, ClearState, Flush, IDXGIDevice3::Trim).
    pub fn trim(&self) {
        // SAFETY: dc, d2d_device, d3d_ctx, and dxgi_device3 are live COM interfaces.
        unsafe {
            self.dc.SetTarget(None);
            self.d2d_device.ClearResources(0);
            self.d3d_ctx.ClearState();
            self.d3d_ctx.Flush();
            self.dxgi_device3.Trim();
        }
        // Return free process-heap pages to the OS; the result is ignored on purpose.
        let info = HeapOptimizeInfo { version: 1, flags: 0 };
        // SAFETY: the process heap handle is valid for the process; info is a local #[repr(C)]
        // struct that lives across the call, and the length passed is its exact size.
        unsafe {
            if let Ok(heap) = GetProcessHeap() {
                let _ = HeapSetInformation(
                    Some(heap),
                    HeapOptimizeResources,
                    Some(&info as *const HeapOptimizeInfo as *const _),
                    std::mem::size_of::<HeapOptimizeInfo>(),
                );
            }
        }
    }
}

impl Drop for Gfx {
    fn drop(&mut self) {
        if !self.waitable.is_invalid() {
            // SAFETY: waitable is owned exclusively by Gfx and closed once on drop.
            let _ = unsafe { CloseHandle(self.waitable) };
        }
    }
}

fn create_d3d_device(driver: D3D_DRIVER_TYPE) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut device = None;
    let mut ctx = None;
    // SAFETY: out-pointers refer to local initialized Options; None adapter selects the default adapter.
    unsafe {
        D3D11CreateDevice(
            None,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut ctx),
        )?;
    }
    Ok((device.unwrap(), ctx.unwrap()))
}
