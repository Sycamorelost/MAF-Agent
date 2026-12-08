use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, IDataObject,
};
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_MOVE, IDropSource};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    ILClone, ILFindLastID, ILFree, ILRemoveLastID, SHCreateDataObject, SHDoDragDrop,
    SHParseDisplayName,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::core::{BOOL, GUID, HRESULT, Interface, PCWSTR};

use super::Outcome;

const S_OK_HR: HRESULT = HRESULT(0);
const S_DROP: HRESULT = HRESULT(0x0004_0100);
const S_CANCEL: HRESULT = HRESULT(0x0004_0101);
const S_USE_DEFAULT_CURSORS: HRESULT = HRESULT(0x0004_0102);
const E_NOINTERFACE_HR: HRESULT = HRESULT(0x8000_4002u32 as i32);
const IID_IUNKNOWN: GUID = GUID::from_u128(0x0000_0000_0000_0000_c000_0000_0000_0046);
/// MK_LBUTTON:左键仍按下的位。
const MK_LBUTTON: u32 = 0x0001;

/// 手写的 IDropSource。
///
/// 系统的默认拖放源只回报最终效果,而 shell 数据对象在资源管理器上会走异步传输、
/// 最终返回 NONE。这里自己实现一层:靠 `GiveFeedback` 记录「目标给出过的有效效果」,
/// 靠 `QueryContinueDrag` 分辨「松手放下」还是「Esc 取消」,从而判断是否真的投放成功。
#[repr(C)]
struct DropSource {
    vtbl: *const DropSourceVtbl,
    escaped: AtomicBool,
    dropped: AtomicBool,
    seen: AtomicU32,
}

#[repr(C)]
struct DropSourceVtbl {
    query_interface: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *const GUID,
        *mut *mut core::ffi::c_void,
    ) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32,
    release: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32,
    query_continue_drag: unsafe extern "system" fn(*mut core::ffi::c_void, BOOL, u32) -> HRESULT,
    give_feedback: unsafe extern "system" fn(*mut core::ffi::c_void, u32) -> HRESULT,
}

static DROP_SOURCE_VTBL: DropSourceVtbl = DropSourceVtbl {
    query_interface: ds_query_interface,
    add_ref: ds_add_ref,
    release: ds_release,
    query_continue_drag: ds_query_continue_drag,
    give_feedback: ds_give_feedback,
};

unsafe extern "system" fn ds_query_interface(
    this: *mut core::ffi::c_void,
    riid: *const GUID,
    ppv: *mut *mut core::ffi::c_void,
) -> HRESULT {
    if ppv.is_null() {
        return E_NOINTERFACE_HR;
    }
    // 只认 IUnknown / IDropSource。其它接口必须明确拒绝:OLE 还会问
    // IDropSourceNotify(用于拖放进入/离开目标的通知),若谎称支持,它会调用
    // 越过本 vtable 的虚函数,直接崩进程(实测 0xc0000409)。
    let iid = unsafe { *riid };
    if iid == IDropSource::IID || iid == IID_IUNKNOWN {
        unsafe { *ppv = this };
        S_OK_HR
    } else {
        unsafe { *ppv = std::ptr::null_mut() };
        E_NOINTERFACE_HR
    }
}

unsafe extern "system" fn ds_add_ref(_this: *mut core::ffi::c_void) -> u32 {
    1
}

unsafe extern "system" fn ds_release(_this: *mut core::ffi::c_void) -> u32 {
    1
}

unsafe extern "system" fn ds_query_continue_drag(
    this: *mut core::ffi::c_void,
    escape: BOOL,
    keys: u32,
) -> HRESULT {
    let s = unsafe { &*(this as *const DropSource) };
    if escape.as_bool() {
        s.escaped.store(true, Ordering::Relaxed);
        return S_CANCEL;
    }
    if keys & MK_LBUTTON == 0 {
        s.dropped.store(true, Ordering::Relaxed);
        return S_DROP;
    }
    S_OK_HR
}

unsafe extern "system" fn ds_give_feedback(this: *mut core::ffi::c_void, effect: u32) -> HRESULT {
    let s = unsafe { &*(this as *const DropSource) };
    s.seen.store(effect, Ordering::Relaxed);
    S_USE_DEFAULT_CURSORS
}

impl DropSource {
    fn new() -> Self {
        Self {
            vtbl: &DROP_SOURCE_VTBL,
            escaped: AtomicBool::new(false),
            dropped: AtomicBool::new(false),
            seen: AtomicU32::new(0),
        }
    }

    /// 转成 `IDropSource` 交给 shell。
    ///
    /// 注意:windows-rs 的接口封装里存的是**对象指针**,不是 vtable 指针。
    /// 所以这里要把 `this`(对象地址)塞进封装,而不是把 `self` 的地址当对象——
    /// 否则 OLE 会把 vtable 当成对象,调用到错误地址直接崩溃(实测 0xc0000005)。
    fn interface(&self) -> IDropSource {
        unsafe {
            std::mem::transmute::<*mut core::ffi::c_void, IDropSource>(
                self as *const Self as *mut core::ffi::c_void,
            )
        }
    }
}

/// 光标是否落在给定矩形内(用于拖放结束后决定浮窗要不要收起)。
pub fn cursor_in(rect: Option<(i32, i32, i32, i32)>) -> bool {
    let Some((x, y, w, h)) = rect else {
        return false;
    };
    let mut p = POINT::default();
    if unsafe { GetCursorPos(&mut p) }.is_err() {
        return false;
    }
    p.x >= x && p.x <= x + w && p.y >= y && p.y <= y + h
}

/// 把一个文件路径包装成 shell 数据对象。
///
/// 返回的 PIDL 必须活到拖放结束再释放:`SHCreateDataObject` 不保证复制它们,
/// 提前 `ILFree` 会让数据对象指向已释放内存,目标端拿不到文件。
unsafe fn data_object(
    path: &Path,
) -> windows::core::Result<(IDataObject, *const ITEMIDLIST, *const ITEMIDLIST)> {
    use std::os::windows::ffi::OsStrExt;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
    unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None)? };
    // 父目录 PIDL + 子项 PIDL 是 SHCreateDataObject 要求的组合
    let child = unsafe { ILFindLastID(pidl) };
    let folder = unsafe { ILClone(pidl) };
    let _ = unsafe { ILRemoveLastID(Some(folder)) };
    let obj: windows::core::Result<IDataObject> =
        unsafe { SHCreateDataObject(Some(folder), Some(&[child as *const _]), None) };
    match obj {
        // 失败时立即回收,成功则交给调用方在拖放结束后回收
        Err(e) => {
            unsafe {
                ILFree(Some(pidl as *const _));
                ILFree(Some(folder as *const _));
            }
            Err(e)
        }
        Ok(o) => Ok((o, pidl as *const _, folder as *const _)),
    }
}

/// 发起拖放并返回结果。阻塞到松手为止。
///
/// 关键约束:必须在**拥有窗口的线程**(主线程)上调用。OLE 的拖放是模态循环,
/// 只处理本线程消息队列;拖放期间鼠标被 `SetCapture` 到该窗口,消息进的是窗口
/// 所属线程。在后台线程调用时收不到任何鼠标消息,拖放会立刻返回「未放置」。
pub fn drag(hwnd: isize, path: &Path) -> Result<Outcome, String> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if hr.is_err() {
            return Err(format!("初始化 COM 失败: {hr:?}"));
        }
        let result = match data_object(path) {
            Ok((obj, pidl, folder)) => {
                let source = DropSource::new();
                let source_iface = source.interface();
                let r = SHDoDragDrop(
                    Some(HWND(hwnd as *mut core::ffi::c_void)),
                    &obj,
                    Some(&source_iface),
                    DROPEFFECT_COPY | DROPEFFECT_MOVE,
                );
                // PIDL 活到拖放结束再释放,数据对象可能仍引用它们
                ILFree(Some(pidl));
                ILFree(Some(folder));
                Ok(Outcome {
                    effect: r.as_ref().map(|e| e.0).unwrap_or(0),
                    target_effect: source.seen.load(Ordering::Relaxed),
                    dropped: source.dropped.load(Ordering::Relaxed),
                    escaped: source.escaped.load(Ordering::Relaxed),
                })
            }
            Err(e) => Err(format!("准备拖出数据失败: {e}")),
        };
        CoUninitialize();
        result
    }
}
