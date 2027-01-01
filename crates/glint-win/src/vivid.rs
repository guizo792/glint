//! Glass that keeps the color of what is behind it. Windows' own frosted glass adds a gray haze;
//! here the same blur gets its color boosted and sits under a tint of the theme's choosing.
//!
//! The recipe (blur, 1.7x color, low strength over a near-black or near-white tint) is adapted
//! from Reach, https://github.com/aymanervn/reach. See THIRD-PARTY-NOTICES.md.

use std::cell::RefCell;
use std::ffi::c_void;
use windows::core::{implement, s, w, Interface, Result, BOOL, GUID, HSTRING, PCWSTR};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
};
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::{E_BOUNDS, E_NOTIMPL, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BORDER_MODE_SOFT,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1ColorMatrix, CLSID_D2D1GaussianBlur, D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
};
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionColorBrush, CompositionEffectSourceParameter, Compositor, ContainerVisual,
    SpriteVisual,
};
use windows_numerics::Vector2;

const COLOR_BOOST: f32 = 1.7;
/// The backdrop already arrives blurred. This only hides the coarse steps of that blur.
const EXTRA_BLUR: f32 = 1.5;

/// The glass of one window. Use it only on the thread that created it.
pub struct Vivid {
    hwnd: HWND,
    target: DesktopWindowTarget,
    root: ContainerVisual,
    tint: CompositionColorBrush,
    backdrop: SpriteVisual,
    /// The compositor works only while this lives.
    _queue: DispatcherQueueController,
}

impl Vivid {
    /// Starts fully covered in black, until `set_tint` lets the backdrop through.
    pub fn new(hwnd: HWND) -> Result<Vivid> {
        // SAFETY: a correctly filled options struct. The thread pumps messages for its window.
        let queue = unsafe {
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?
        };
        let compositor = Compositor::new()?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        // SAFETY: a bad handle only returns an error. Not topmost, so the page stays above.
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };

        let tint = compositor.CreateColorBrushWithColor(Color {
            A: 255,
            R: 0,
            G: 0,
            B: 0,
        })?;
        let cover = compositor.CreateSpriteVisual()?;
        cover.SetBrush(&tint)?;

        let effect = vivid_effect()?;
        let brush = compositor.CreateEffectFactory(&effect)?.CreateBrush()?;
        brush.SetSourceParameter(&SOURCE.into(), &compositor.CreateHostBackdropBrush()?)?;
        let backdrop = compositor.CreateSpriteVisual()?;
        backdrop.SetBrush(&brush)?;
        backdrop.SetOpacity(0.0)?;

        let root = compositor.CreateContainerVisual()?;
        let full = Vector2 { X: 1.0, Y: 1.0 };
        root.SetRelativeSizeAdjustment(full)?;
        for visual in [&cover, &backdrop] {
            visual.SetRelativeSizeAdjustment(full)?;
            root.Children()?.InsertAtTop(visual)?;
        }
        Ok(Vivid {
            hwnd,
            target,
            root,
            tint,
            backdrop,
            _queue: queue,
        })
    }

    pub fn show(&self) -> Result<()> {
        self.target.SetRoot(&self.root)
    }

    pub fn hide(&self) -> Result<()> {
        set_underlay(self.hwnd, None);
        self.target.SetRoot(None)
    }

    /// Red, green, blue and how much the tint covers, each from 0 to 1.
    pub fn set_tint(&self, [r, g, b, strength]: [f32; 4]) -> Result<()> {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let under = [r, g, b, strength].map(byte);
        set_underlay(self.hwnd, Some(under));
        self.tint.SetColor(Color {
            A: 255,
            R: byte(r),
            G: byte(g),
            B: byte(b),
        })?;
        self.backdrop.SetOpacity(1.0 - strength.clamp(0.0, 1.0))
    }
}

/// Have Windows draw tinted blur under the glass, or stop. When the window grows, the glass fills
/// the new part a frame or two late, and without this the bare desktop flashes there. Windows
/// resizes the underlay together with the window. The color is red, green, blue and opacity.
///
/// The call is undocumented (the documented backdrops have a fixed tint, which still flashes), so
/// it is looked up at run time. Where it is missing or refused, only the cover is lost.
fn set_underlay(hwnd: HWND, color: Option<[u8; 4]>) {
    #[repr(C)]
    struct Accent {
        state: u32,
        flags: u32,
        color: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Attribute {
        id: u32,
        data: *mut c_void,
        size: usize,
    }
    type SetAttribute = unsafe extern "system" fn(HWND, *mut Attribute) -> BOOL;
    const ACCENT_POLICY: u32 = 19;
    const DISABLED: u32 = 0;
    const ACRYLIC_BLUR: u32 = 4;
    const USE_COLOR: u32 = 2;

    let mut accent = Accent {
        state: color.map_or(DISABLED, |_| ACRYLIC_BLUR),
        flags: USE_COLOR,
        color: u32::from_le_bytes(color.unwrap_or_default()),
        animation: 0,
    };
    let mut attribute = Attribute {
        id: ACCENT_POLICY,
        data: (&raw mut accent).cast(),
        size: std::mem::size_of::<Accent>(),
    };
    // SAFETY: user32 is loaded for as long as the process has windows, the signature is the one
    // Windows has used since version 10, and both structs outlive the call.
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else {
            return;
        };
        if let Some(found) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) {
            let set =
                std::mem::transmute::<unsafe extern "system" fn() -> isize, SetAttribute>(found);
            let _ = set(hwnd, &mut attribute);
        }
    }
}

const SOURCE: &str = "Backdrop";

fn vivid_effect() -> Result<IGraphicsEffect> {
    let backdrop = CompositionEffectSourceParameter::Create(&SOURCE.into())?;
    let blurred = effect(
        CLSID_D2D1GaussianBlur,
        "Blur",
        vec![
            PropertyValue::CreateSingle(EXTRA_BLUR)?.cast()?,
            PropertyValue::CreateUInt32(D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0 as u32)?
                .cast()?,
            PropertyValue::CreateUInt32(D2D1_BORDER_MODE_SOFT.0 as u32)?.cast()?,
        ],
        backdrop.cast()?,
    );
    Ok(effect(
        CLSID_D2D1ColorMatrix,
        "Vivid",
        vec![
            PropertyValue::CreateSingleArray(&color_boost(COLOR_BOOST))?.cast()?,
            PropertyValue::CreateUInt32(D2D1_ALPHA_MODE_PREMULTIPLIED.0 as u32)?.cast()?,
            PropertyValue::CreateBoolean(true)?.cast()?,
        ],
        blurred.cast()?,
    ))
}

/// A Direct2D color matrix (a row per input channel, then a row of offsets) that moves colors
/// away from gray without changing how bright they are.
fn color_boost(amount: f32) -> [f32; 20] {
    const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
    let mut matrix = [0.0; 20];
    for (input, luma) in LUMA.iter().enumerate() {
        for output in 0..3 {
            matrix[input * 4 + output] = (1.0 - amount) * luma;
        }
        matrix[input * 4 + input] += amount;
    }
    matrix[15] = 1.0;
    matrix
}

/// Describes one Direct2D effect to the compositor, which then runs it itself.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    id: GUID,
    name: RefCell<HSTRING>,
    /// In the order of the effect's Direct2D property indexes.
    properties: Vec<IPropertyValue>,
    source: IGraphicsEffectSource,
}

fn effect(
    id: GUID,
    name: &str,
    properties: Vec<IPropertyValue>,
    source: IGraphicsEffectSource,
) -> IGraphicsEffect {
    Effect {
        id,
        name: RefCell::new(name.into()),
        properties,
        source,
    }
    .into()
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.borrow().clone())
    }
    fn SetName(&self, name: &HSTRING) -> Result<()> {
        *self.name.borrow_mut() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    /// Only needed to animate properties by name.
    fn GetNamedPropertyMapping(
        &self,
        _: &PCWSTR,
        _: *mut u32,
        _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.properties.len() as u32)
    }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        self.properties
            .get(index as usize)
            .cloned()
            .ok_or_else(|| E_BOUNDS.into())
    }
    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(E_BOUNDS.into())
        }
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(m: &[f32; 20], rgb: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|out| (0..3).map(|i| rgb[i] * m[i * 4 + out]).sum())
    }

    #[test]
    fn color_boost_leaves_grays_alone_and_strengthens_colors() {
        let m = color_boost(COLOR_BOOST);
        for v in apply(&m, [0.4; 3]) {
            assert!((v - 0.4).abs() < 1e-5);
        }
        let [r, g, b] = apply(&m, [0.6, 0.4, 0.4]);
        assert!(r > 0.6 && g < 0.4 && b < 0.4);
        let luma = |[r, g, b]: [f32; 3]| 0.2126 * r + 0.7152 * g + 0.0722 * b;
        assert!((luma([r, g, b]) - luma([0.6, 0.4, 0.4])).abs() < 1e-5);
    }
}
