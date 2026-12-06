#![windows_subsystem = "windows"]

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::slice;

use windows::core::{w, BOOL, Error, PCWSTR, PWSTR};
use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, COLORREF, ERROR_ALREADY_EXISTS, FILETIME, HWND, LPARAM, LRESULT,
    POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1PathGeometry,
    ID2D1SolidColorBrush, ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_CAP_STYLE_ROUND, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_LINE_JOIN_ROUND,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_METRICS,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW,
    MonitorFromWindow, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTONULL,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Environment::GetEnvironmentVariableW;
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA,
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA,
};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{CreateMutexW, GetSystemTimes};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuRadioItem, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, EnumChildWindows,
    FindWindowExW, FindWindowW, GetClassNameW, GetCursorPos, GetForegroundWindow, GetMessageW,
    GetWindowLongPtrW, GetWindowRect, IsIconic, IsWindow, IsWindowVisible, KillTimer, LoadCursorW,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TrackPopupMenu,
    TranslateMessage, UpdateLayeredWindow, CW_USEDEFAULT, GWL_USERDATA, HICON, HWND_TOPMOST,
    ICONINFO, IDC_ARROW, IDC_SIZEALL, MF_BYCOMMAND, MF_CHECKED, MF_DISABLED, MF_GRAYED,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_RIGHTALIGN, TPM_RIGHTBUTTON,
    ULW_ALPHA, WM_APP, WM_COMMAND, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCCREATE, WM_NULL, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

const TIMER_TELEMETRY_ID: usize = 1;
const TIMER_ZORDER_ID: usize = 2;
const TELEMETRY_INTERVAL_MS: u32 = 1000;
const ZORDER_INTERVAL_MS: u32 = 350;

const WM_TRAYICON: u32 = WM_APP + 1;
const WM_MOUSELEAVE: u32 = 0x02A3;
const TRAY_ICON_ID: u32 = 1001;

const IDM_HEADER: usize = 2000;
const IDM_TOGGLE_CPU: usize = 2001;
const IDM_TOGGLE_GPU: usize = 2002;
const IDM_TOGGLE_RAM: usize = 2003;
const IDM_POS_LEFT: usize = 2010;
const IDM_POS_RIGHT: usize = 2011;
const IDM_RAM_GB: usize = 2012;
const IDM_RAM_PERCENT: usize = 2013;
const IDM_REFRESH_NOW: usize = 2020;
const IDM_TOGGLE_LOCK: usize = 2021;
const IDM_RESET_POS: usize = 2022;
const IDM_AUTOSTART: usize = 2023;
const IDM_EXIT: usize = 2024;

const ERROR_SUCCESS_STATUS: u32 = 0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskbarPosition {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RamFormat {
    Gb,
    Percent,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MetricIcon {
    Cpu,
    Gpu,
    Ram,
}

struct HardwareInfo {
    cpu_name: String,
    gpu_name: String,
    ram_total_tenths_gb: u32,
}

impl HardwareInfo {
    fn detect() -> Self {
        let cpu_name = read_reg_string(
            HKEY_LOCAL_MACHINE,
            w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
            w!("ProcessorNameString"),
        )
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "CPU".to_string());

        let gpu_name = detect_primary_gpu_name().unwrap_or_else(|| "GPU".to_string());

        let (_, _, ram_total_tenths_gb) = sample_memory();

        Self {
            cpu_name,
            gpu_name,
            ram_total_tenths_gb,
        }
    }
}

fn detect_primary_gpu_name() -> Option<String> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut best_name: Option<String> = None;
        let mut best_vram: usize = 0;

        let mut idx = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(idx) {
            idx += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if (desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32)) != 0 {
                continue;
            }
            let len = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..len])
                .trim()
                .to_string();
            if name.is_empty() || name.contains("Microsoft Basic Render Driver") {
                continue;
            }
            if best_name.is_none() || desc.DedicatedVideoMemory > best_vram {
                best_vram = desc.DedicatedVideoMemory;
                best_name = Some(name);
            }
        }
        best_name
    }
}

struct Config {
    position: TaskbarPosition,
    ram_format: RamFormat,
    show_cpu: bool,
    show_gpu: bool,
    show_ram: bool,
    locked: bool,
    custom_offset: Option<(i32, i32)>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            position: TaskbarPosition::Left,
            ram_format: RamFormat::Gb,
            show_cpu: true,
            show_gpu: true,
            show_ram: true,
            locked: true,
            custom_offset: None,
        }
    }
}

impl Config {
    fn path() -> Option<PathBuf> {
        unsafe {
            let mut buf = [0u16; 512];
            let len = GetEnvironmentVariableW(w!("APPDATA"), Some(&mut buf)) as usize;
            if len == 0 || len >= buf.len() {
                return None;
            }
            let appdata = String::from_utf16_lossy(&buf[..len]);
            Some(PathBuf::from(appdata).join("SysTrayUsage").join("config.ini"))
        }
    }

    fn load() -> Self {
        let mut cfg = Self::default();
        let Some(path) = Self::path() else {
            return cfg;
        };
        let Ok(content) = fs::read_to_string(path) else {
            return cfg;
        };

        let mut custom_x: Option<i32> = None;
        let mut custom_y: Option<i32> = None;

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k.trim() {
                "position" => {
                    cfg.position = match v.trim() {
                        "right" => TaskbarPosition::Right,
                        _ => TaskbarPosition::Left,
                    };
                }
                "ram_format" => {
                    cfg.ram_format = match v.trim() {
                        "percent" => RamFormat::Percent,
                        _ => RamFormat::Gb,
                    };
                }
                "show_cpu" => cfg.show_cpu = v.trim() != "false",
                "show_gpu" => cfg.show_gpu = v.trim() != "false",
                "show_ram" => cfg.show_ram = v.trim() != "false",
                "locked" => cfg.locked = v.trim() != "false",
                "custom_offset_x" => custom_x = v.trim().parse::<i32>().ok(),
                "custom_offset_y" => custom_y = v.trim().parse::<i32>().ok(),
                _ => {}
            }
        }

        if !cfg.show_cpu && !cfg.show_gpu && !cfg.show_ram {
            cfg.show_cpu = true;
        }
        if let (Some(x), Some(y)) = (custom_x, custom_y) {
            cfg.custom_offset = Some((x, y));
        }
        cfg
    }

    fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let pos_str = match self.position {
            TaskbarPosition::Left => "left",
            TaskbarPosition::Right => "right",
        };
        let ram_str = match self.ram_format {
            RamFormat::Gb => "gb",
            RamFormat::Percent => "percent",
        };
        let mut text = format!(
            "position={}\nram_format={}\nshow_cpu={}\nshow_gpu={}\nshow_ram={}\nlocked={}\n",
            pos_str, ram_str, self.show_cpu, self.show_gpu, self.show_ram, self.locked
        );
        if let Some((ox, oy)) = self.custom_offset {
            text.push_str(&format!("custom_offset_x={}\ncustom_offset_y={}\n", ox, oy));
        }
        let _ = fs::write(path, text);
    }

    fn visible_count(&self) -> u8 {
        (self.show_cpu as u8) + (self.show_gpu as u8) + (self.show_ram as u8)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TelemetryData {
    cpu_pct: u32,
    gpu_pct: u32,
    ram_tenths_gb: u32,
    ram_pct: u32,
}

struct CpuFallback {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl CpuFallback {
    fn new() -> Self {
        let mut s = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            initialized: false,
        };
        let _ = s.sample();
        s
    }

    fn filetime_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn sample(&mut self) -> Option<f64> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return None;
            }
        }
        let i = Self::filetime_to_u64(idle);
        let k = Self::filetime_to_u64(kernel);
        let u = Self::filetime_to_u64(user);

        if !self.initialized {
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;
            self.initialized = true;
            return None;
        }

        let di = i.saturating_sub(self.prev_idle);
        let dk = k.saturating_sub(self.prev_kernel);
        let du = u.saturating_sub(self.prev_user);

        self.prev_idle = i;
        self.prev_kernel = k;
        self.prev_user = u;

        let total = dk.saturating_add(du);
        if total == 0 {
            return Some(0.0);
        }
        let busy = total.saturating_sub(di);
        Some(((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0))
    }
}

struct PdhSingleQuery {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    primed: bool,
}

impl PdhSingleQuery {
    fn open(counter_path: PCWSTR) -> Option<Self> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != ERROR_SUCCESS_STATUS {
                return None;
            }
            let mut counter = PDH_HCOUNTER::default();
            if PdhAddEnglishCounterW(query, counter_path, 0, &mut counter) != ERROR_SUCCESS_STATUS {
                let _ = PdhCloseQuery(query);
                return None;
            }
            let _ = PdhCollectQueryData(query);
            Some(Self {
                query,
                counter,
                primed: true,
            })
        }
    }

    fn collect_scalar(&mut self) -> Option<f64> {
        unsafe {
            if PdhCollectQueryData(self.query) != ERROR_SUCCESS_STATUS {
                return None;
            }
            if !self.primed {
                self.primed = true;
                return None;
            }
            let mut value = PDH_FMT_COUNTERVALUE::default();
            let status = PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, None, &mut value);
            if status != ERROR_SUCCESS_STATUS {
                return None;
            }
            if value.CStatus != PDH_CSTATUS_VALID_DATA && value.CStatus != PDH_CSTATUS_NEW_DATA {
                return None;
            }
            let v = value.Anonymous.doubleValue;
            if v.is_finite() {
                Some(v.clamp(0.0, 100.0))
            } else {
                None
            }
        }
    }

    fn collect_gpu_max_engine(&mut self, buf: &mut Vec<u8>) -> Option<f64> {
        unsafe {
            if PdhCollectQueryData(self.query) != ERROR_SUCCESS_STATUS {
                return None;
            }
            if !self.primed {
                self.primed = true;
                return None;
            }

            let mut buffer_size: u32 = 0;
            let mut item_count: u32 = 0;
            let mut status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                None,
            );
            if status != PDH_MORE_DATA as u32 && status != ERROR_SUCCESS_STATUS {
                return Some(0.0);
            }
            if buffer_size == 0 || item_count == 0 {
                return Some(0.0);
            }

            let align = align_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let mut aligned_ptr: *mut PDH_FMT_COUNTERVALUE_ITEM_W = null_mut();
            let mut attempts = 0;
            while attempts < 3 {
                let needed = (buffer_size as usize) + align;
                if buf.len() < needed {
                    buf.resize(needed, 0);
                }
                let base_ptr = buf.as_mut_ptr();
                let misalign = (base_ptr as usize) % align;
                let offset = if misalign == 0 { 0 } else { align - misalign };
                aligned_ptr = base_ptr.add(offset) as *mut PDH_FMT_COUNTERVALUE_ITEM_W;

                status = PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &mut buffer_size,
                    &mut item_count,
                    Some(aligned_ptr),
                );
                if status == ERROR_SUCCESS_STATUS {
                    break;
                }
                if status != PDH_MORE_DATA as u32 {
                    return None;
                }
                attempts += 1;
            }
            if status != ERROR_SUCCESS_STATUS || aligned_ptr.is_null() {
                return None;
            }

            let items = slice::from_raw_parts(aligned_ptr, item_count as usize);
            let mut engine_totals: HashMap<String, f64> = HashMap::new();

            for item in items {
                let cstatus = item.FmtValue.CStatus;
                if cstatus != PDH_CSTATUS_VALID_DATA && cstatus != PDH_CSTATUS_NEW_DATA {
                    continue;
                }
                let val = item.FmtValue.Anonymous.doubleValue;
                if !val.is_finite() || val <= 0.0 {
                    continue;
                }
                let name = pwstr_to_string(item.szName);
                let key = extract_gpu_engine_key(&name);
                *engine_totals.entry(key).or_insert(0.0) += val;
            }

            let max_util = engine_totals
                .values()
                .copied()
                .fold(0.0_f64, f64::max)
                .clamp(0.0, 100.0);
            Some(max_util)
        }
    }
}

impl Drop for PdhSingleQuery {
    fn drop(&mut self) {
        unsafe {
            let _ = PdhCloseQuery(self.query);
        }
    }
}

fn pwstr_to_string(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while *p.0.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(slice::from_raw_parts(p.0, len))
    }
}

fn extract_gpu_engine_key(instance_name: &str) -> String {
    if let Some(idx) = instance_name.find("luid_") {
        instance_name[idx..].to_string()
    } else {
        instance_name.to_string()
    }
}

fn sample_memory() -> (u32, u32, u32) {
    unsafe {
        let mut ms = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut ms).is_err() || ms.ullTotalPhys == 0 {
            return (0, 0, 0);
        }
        let used_bytes = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
        let used_gb = (used_bytes as f64) / (1024.0 * 1024.0 * 1024.0);
        let total_gb = (ms.ullTotalPhys as f64) / (1024.0 * 1024.0 * 1024.0);
        let used_tenths = (used_gb * 10.0).round().max(0.0) as u32;
        let total_tenths = (total_gb * 10.0).round().max(0.0) as u32;
        let pct = ms.dwMemoryLoad.min(100);
        (used_tenths, pct, total_tenths)
    }
}

struct Telemetry {
    cpu_pdh: Option<PdhSingleQuery>,
    gpu_pdh: Option<PdhSingleQuery>,
    cpu_fallback: CpuFallback,
    gpu_buf: Vec<u8>,
    cpu_fail_streak: u32,
    gpu_fail_streak: u32,
    last_cpu_retry_tick: u32,
    last_gpu_retry_tick: u32,
    ticks: u32,
}

impl Telemetry {
    fn new() -> Self {
        let cpu_pdh = PdhSingleQuery::open(w!("\\Processor(_Total)\\% Processor Time"));
        let gpu_pdh = PdhSingleQuery::open(w!("\\GPU Engine(*)\\Utilization Percentage"));
        Self {
            cpu_pdh,
            gpu_pdh,
            cpu_fallback: CpuFallback::new(),
            gpu_buf: Vec::with_capacity(16 * 1024),
            cpu_fail_streak: 0,
            gpu_fail_streak: 0,
            last_cpu_retry_tick: 0,
            last_gpu_retry_tick: 0,
            ticks: 0,
        }
    }

    fn sample(&mut self) -> TelemetryData {
        self.ticks = self.ticks.wrapping_add(1);

        if self.cpu_pdh.is_none() && self.ticks.saturating_sub(self.last_cpu_retry_tick) >= 15 {
            self.last_cpu_retry_tick = self.ticks;
            self.cpu_pdh = PdhSingleQuery::open(w!("\\Processor(_Total)\\% Processor Time"));
            self.cpu_fail_streak = 0;
        }

        let fallback_cpu = self.cpu_fallback.sample();
        let cpu = if let Some(ref mut q) = self.cpu_pdh {
            if let Some(v) = q.collect_scalar() {
                self.cpu_fail_streak = 0;
                v
            } else {
                self.cpu_fail_streak += 1;
                if self.cpu_fail_streak >= 10 {
                    self.cpu_pdh = None;
                    self.last_cpu_retry_tick = self.ticks;
                }
                fallback_cpu.unwrap_or(0.0)
            }
        } else {
            fallback_cpu.unwrap_or(0.0)
        };

        if self.gpu_pdh.is_none() && self.ticks.saturating_sub(self.last_gpu_retry_tick) >= 10 {
            self.last_gpu_retry_tick = self.ticks;
            self.gpu_pdh = PdhSingleQuery::open(w!("\\GPU Engine(*)\\Utilization Percentage"));
            self.gpu_fail_streak = 0;
        }

        let gpu = if let Some(ref mut q) = self.gpu_pdh {
            match q.collect_gpu_max_engine(&mut self.gpu_buf) {
                Some(v) => {
                    self.gpu_fail_streak = 0;
                    v
                }
                None => {
                    self.gpu_fail_streak += 1;
                    if self.gpu_fail_streak >= 10 {
                        self.gpu_pdh = None;
                        self.last_gpu_retry_tick = self.ticks;
                    }
                    0.0
                }
            }
        } else {
            0.0
        };

        let (ram_tenths_gb, ram_pct, _) = sample_memory();

        TelemetryData {
            cpu_pct: cpu.round() as u32,
            gpu_pct: gpu.round() as u32,
            ram_tenths_gb,
            ram_pct,
        }
    }
}

#[derive(Clone)]
struct MetricBlock {
    icon: MetricIcon,
    icon_w: f32,
    text: String,
    box_rect: D2D_RECT_F,
    content_x: f32,
}

struct DibSurface {
    hdc: HDC,
    hbmp: HBITMAP,
    dib_w: i32,
    dib_h: i32,
}

impl DibSurface {
    fn new() -> Self {
        unsafe {
            Self {
                hdc: CreateCompatibleDC(None),
                hbmp: HBITMAP::default(),
                dib_w: 0,
                dib_h: 0,
            }
        }
    }

    fn ensure(&mut self, px_w: i32, px_h: i32) -> bool {
        if self.dib_w == px_w && self.dib_h == px_h && !self.hbmp.is_invalid() {
            return true;
        }
        unsafe {
            if !self.hbmp.is_invalid() {
                let _ = DeleteObject(self.hbmp.into());
                self.hbmp = HBITMAP::default();
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: px_w,
                    biHeight: -px_h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = null_mut();
            let Ok(hbmp) = CreateDIBSection(Some(self.hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                return false;
            };
            SelectObject(self.hdc, hbmp.into());
            self.hbmp = hbmp;
            self.dib_w = px_w;
            self.dib_h = px_h;
            true
        }
    }
}

impl Drop for DibSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.hbmp.is_invalid() {
                let _ = DeleteObject(self.hbmp.into());
            }
            if !self.hdc.is_invalid() {
                let _ = DeleteDC(self.hdc);
            }
        }
    }
}

struct Renderer {
    d2d_factory: ID2D1Factory,
    dwrite_factory: IDWriteFactory,
    dc_target: ID2D1DCRenderTarget,
    tip_target: ID2D1DCRenderTarget,
    stroke_style: ID2D1StrokeStyle,
    text_format: IDWriteTextFormat,
    tip_text_format: IDWriteTextFormat,
    current_dpi: u32,
    tip_dpi: u32,
    surface: DibSurface,
    tip_surface: DibSurface,
}

impl Renderer {
    fn new(initial_dpi: u32) -> windows::core::Result<Self> {
        unsafe {
            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: initial_dpi as f32,
                dpiY: initial_dpi as f32,
                ..Default::default()
            };

            let dc_target = d2d_factory.CreateDCRenderTarget(&rt_props)?;
            dc_target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            dc_target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let tip_target = d2d_factory.CreateDCRenderTarget(&rt_props)?;
            tip_target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            tip_target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                ..Default::default()
            };
            let stroke_style = d2d_factory.CreateStrokeStyle(&stroke_props, None)?;

            let text_format =
                Self::create_text_format(&dwrite_factory, DWRITE_FONT_WEIGHT_SEMI_BOLD, 13.5)?;
            let tip_text_format =
                Self::create_text_format(&dwrite_factory, DWRITE_FONT_WEIGHT_NORMAL, 12.5)?;

            Ok(Self {
                d2d_factory,
                dwrite_factory,
                dc_target,
                tip_target,
                stroke_style,
                text_format,
                tip_text_format,
                current_dpi: initial_dpi,
                tip_dpi: initial_dpi,
                surface: DibSurface::new(),
                tip_surface: DibSurface::new(),
            })
        }
    }

    unsafe fn create_text_format(
        dwrite_factory: &IDWriteFactory,
        weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
        size: f32,
    ) -> windows::core::Result<IDWriteTextFormat> {
        let tf = unsafe {
            dwrite_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-US"),
            )?
        };
        unsafe {
            tf.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            tf.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        }
        Ok(tf)
    }

    fn measure_text_width(&self, text: &str, fmt: &IDWriteTextFormat) -> f32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            if let Ok(layout) = self.dwrite_factory.CreateTextLayout(&wide, fmt, 600.0, 40.0) {
                let mut metrics = DWRITE_TEXT_METRICS::default();
                if layout.GetMetrics(&mut metrics).is_ok() {
                    return metrics.widthIncludingTrailingWhitespace.ceil() + 1.5;
                }
            }
        }
        (text.len() as f32) * 8.0 + 2.0
    }

    fn build_blocks(&self, data: TelemetryData, cfg: &Config) -> Vec<MetricBlock> {
        let mut raw = Vec::with_capacity(3);
        if cfg.show_cpu {
            let t = format!("{}%", data.cpu_pct);
            let tw = self.measure_text_width(&t, &self.text_format).max(22.0);
            raw.push((MetricIcon::Cpu, 16.0_f32, t, tw));
        }
        if cfg.show_gpu {
            let t = format!("{}%", data.gpu_pct);
            let tw = self.measure_text_width(&t, &self.text_format).max(22.0);
            raw.push((MetricIcon::Gpu, 19.0_f32, t, tw));
        }
        if cfg.show_ram {
            let t = match cfg.ram_format {
                RamFormat::Gb => {
                    format!("{}.{} GB", data.ram_tenths_gb / 10, data.ram_tenths_gb % 10)
                }
                RamFormat::Percent => format!("{}%", data.ram_pct),
            };
            let tw = self.measure_text_width(&t, &self.text_format).max(22.0);
            raw.push((MetricIcon::Ram, 18.0_f32, t, tw));
        }

        let outer_margin = 2.0_f32;
        let box_pad_x = 6.0_f32;
        let icon_text_gap = 5.0_f32;
        let box_gap = 4.0_f32;
        let box_top = 2.0_f32;
        let box_bottom = 26.0_f32;

        let mut cur_x = outer_margin;
        let mut blocks = Vec::with_capacity(raw.len());
        for (i, (icon, icon_w, text, text_w)) in raw.into_iter().enumerate() {
            if i > 0 {
                cur_x += box_gap;
            }
            let box_w = box_pad_x + icon_w + icon_text_gap + text_w + box_pad_x;
            let box_rect = D2D_RECT_F {
                left: cur_x,
                top: box_top,
                right: cur_x + box_w,
                bottom: box_bottom,
            };
            let content_x = cur_x + box_pad_x;
            blocks.push(MetricBlock {
                icon,
                icon_w,
                text,
                box_rect,
                content_x,
            });
            cur_x += box_w;
        }
        blocks
    }

    fn compute_layout(&self, blocks: &[MetricBlock], dpi: u32) -> (i32, i32, f32, f32) {
        let outer_margin = 2.0_f32;
        let dip_w = blocks
            .last()
            .map(|b| b.box_rect.right + outer_margin)
            .unwrap_or(60.0);
        let dip_h = 28.0_f32;

        let scale = (dpi.max(96) as f32) / 96.0;
        let px_w = (dip_w * scale).ceil() as i32;
        let px_h = (dip_h * scale).ceil() as i32;
        (px_w, px_h, dip_w, dip_h)
    }

    fn render_to_window(
        &mut self,
        hwnd: HWND,
        pos_x: i32,
        pos_y: i32,
        blocks: &[MetricBlock],
        px_w: i32,
        px_h: i32,
        dip_w: f32,
        dip_h: f32,
        dpi: u32,
        unlocked: bool,
        hovered: Option<MetricIcon>,
    ) -> bool {
        unsafe {
            if self.current_dpi != dpi {
                self.current_dpi = dpi;
                self.dc_target.SetDpi(dpi as f32, dpi as f32);
            }

            if !self.surface.ensure(px_w, px_h) {
                return false;
            }

            let bind_rect = RECT {
                left: 0,
                top: 0,
                right: px_w,
                bottom: px_h,
            };
            if self.dc_target.BindDC(self.surface.hdc, &bind_rect).is_err() {
                return false;
            }

            let white = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            };
            let shadow = D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.55,
            };
            // Near-invisible hit-test fill so every pixel inside each box captures mouse events
            let box_idle_bg = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.015,
            };
            let box_hover_bg = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.14,
            };
            let box_hover_border = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.22,
            };

            let Ok(white_brush) = self.dc_target.CreateSolidColorBrush(&white, None) else {
                return false;
            };
            let Ok(shadow_brush) = self.dc_target.CreateSolidColorBrush(&shadow, None) else {
                return false;
            };
            let Ok(idle_brush) = self.dc_target.CreateSolidColorBrush(&box_idle_bg, None) else {
                return false;
            };
            let Ok(hover_brush) = self.dc_target.CreateSolidColorBrush(&box_hover_bg, None) else {
                return false;
            };
            let Ok(hover_border_brush) =
                self.dc_target.CreateSolidColorBrush(&box_hover_border, None)
            else {
                return false;
            };

            self.dc_target.BeginDraw();
            self.dc_target.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            if unlocked {
                let pill_bg = D2D1_COLOR_F {
                    r: 0.08,
                    g: 0.08,
                    b: 0.10,
                    a: 0.40,
                };
                let pill_border = D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.35,
                };
                if let (Ok(bg_brush), Ok(border_brush)) = (
                    self.dc_target.CreateSolidColorBrush(&pill_bg, None),
                    self.dc_target.CreateSolidColorBrush(&pill_border, None),
                ) {
                    let pill = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: 0.5,
                            top: 0.5,
                            right: dip_w - 0.5,
                            bottom: dip_h - 0.5,
                        },
                        radiusX: 6.0,
                        radiusY: 6.0,
                    };
                    self.dc_target.FillRoundedRectangle(&pill, &bg_brush);
                    self.dc_target
                        .DrawRoundedRectangle(&pill, &border_brush, 1.0, None);
                }
            }

            let icon_text_gap = 5.0_f32;
            let icon_y = (dip_h - 16.0) * 0.5;
            let sx = 0.8_f32;
            let sy = 1.0_f32;

            for b in blocks {
                let is_hovered = hovered == Some(b.icon);
                let box_rr = D2D1_ROUNDED_RECT {
                    rect: b.box_rect,
                    radiusX: 5.5,
                    radiusY: 5.5,
                };
                if is_hovered {
                    self.dc_target.FillRoundedRectangle(&box_rr, &hover_brush);
                    let border_rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: b.box_rect.left + 0.5,
                            top: b.box_rect.top + 0.5,
                            right: b.box_rect.right - 0.5,
                            bottom: b.box_rect.bottom - 0.5,
                        },
                        radiusX: 5.0,
                        radiusY: 5.0,
                    };
                    self.dc_target
                        .DrawRoundedRectangle(&border_rr, &hover_border_brush, 1.0, None);
                } else {
                    self.dc_target.FillRoundedRectangle(&box_rr, &idle_brush);
                }

                let text_x = b.content_x + b.icon_w + icon_text_gap;
                let wide: Vec<u16> = b.text.encode_utf16().collect();

                self.draw_icon(b.icon, b.content_x + sx, icon_y + sy, &shadow_brush);
                self.draw_text(&wide, text_x + sx, sy, dip_w, dip_h, &shadow_brush);

                self.draw_icon(b.icon, b.content_x, icon_y, &white_brush);
                self.draw_text(&wide, text_x, 0.0, dip_w, dip_h, &white_brush);
            }

            let _ = self.dc_target.EndDraw(None, None);

            update_layered_from_surface(hwnd, &self.surface, pos_x, pos_y, px_w, px_h);
            true
        }
    }

    fn render_tooltip(
        &mut self,
        tip_hwnd: HWND,
        text: &str,
        anchor_center_x: i32,
        widget_top_y: i32,
        widget_bottom_y: i32,
        monitor_rect: RECT,
        dpi: u32,
    ) -> bool {
        unsafe {
            if self.tip_dpi != dpi {
                self.tip_dpi = dpi;
                self.tip_target.SetDpi(dpi as f32, dpi as f32);
            }

            let pad_x = 10.0_f32;
            let text_w = self.measure_text_width(text, &self.tip_text_format);
            let dip_w = pad_x + text_w + pad_x;
            let dip_h = 28.0_f32;

            let scale = (dpi.max(96) as f32) / 96.0;
            let px_w = (dip_w * scale).ceil() as i32;
            let px_h = (dip_h * scale).ceil() as i32;

            if !self.tip_surface.ensure(px_w, px_h) {
                return false;
            }

            let bind_rect = RECT {
                left: 0,
                top: 0,
                right: px_w,
                bottom: px_h,
            };
            if self
                .tip_target
                .BindDC(self.tip_surface.hdc, &bind_rect)
                .is_err()
            {
                return false;
            }

            let bg_col = D2D1_COLOR_F {
                r: 0.14,
                g: 0.14,
                b: 0.16,
                a: 0.96,
            };
            let border_col = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.16,
            };
            let text_col = D2D1_COLOR_F {
                r: 0.96,
                g: 0.96,
                b: 0.96,
                a: 1.0,
            };

            let (Ok(bg_brush), Ok(border_brush), Ok(text_brush)) = (
                self.tip_target.CreateSolidColorBrush(&bg_col, None),
                self.tip_target.CreateSolidColorBrush(&border_col, None),
                self.tip_target.CreateSolidColorBrush(&text_col, None),
            ) else {
                return false;
            };

            self.tip_target.BeginDraw();
            self.tip_target.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let bg_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 0.5,
                    top: 0.5,
                    right: dip_w - 0.5,
                    bottom: dip_h - 0.5,
                },
                radiusX: 6.0,
                radiusY: 6.0,
            };
            self.tip_target.FillRoundedRectangle(&bg_rr, &bg_brush);
            self.tip_target
                .DrawRoundedRectangle(&bg_rr, &border_brush, 1.0, None);

            let wide: Vec<u16> = text.encode_utf16().collect();
            let rect = D2D_RECT_F {
                left: pad_x,
                top: -0.5,
                right: dip_w - pad_x + 2.0,
                bottom: dip_h - 0.5,
            };
            self.tip_target.DrawText(
                &wide,
                &self.tip_text_format,
                &rect,
                &text_brush,
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
            let _ = self.tip_target.EndDraw(None, None);

            let gap = (6.0 * scale).round() as i32;
            let tip_x = (anchor_center_x - px_w / 2)
                .max(monitor_rect.left + 4)
                .min((monitor_rect.right - px_w - 4).max(monitor_rect.left + 4));

            let mut tip_y = widget_top_y - px_h - gap;
            if tip_y < monitor_rect.top + 4 {
                tip_y = widget_bottom_y + gap;
            }

            update_layered_from_surface(tip_hwnd, &self.tip_surface, tip_x, tip_y, px_w, px_h);
            true
        }
    }

    unsafe fn draw_icon(&self, kind: MetricIcon, x: f32, y: f32, brush: &ID2D1SolidColorBrush) {
        unsafe {
            match kind {
                MetricIcon::Cpu => self.draw_cpu_icon(x, y, brush),
                MetricIcon::Gpu => self.draw_gpu_icon(x, y, brush),
                MetricIcon::Ram => self.draw_ram_icon(x, y, brush),
            }
        }
    }

    unsafe fn draw_text(
        &self,
        text: &[u16],
        x: f32,
        y: f32,
        dip_w: f32,
        dip_h: f32,
        brush: &ID2D1SolidColorBrush,
    ) {
        let rect = D2D_RECT_F {
            left: x,
            top: y - 0.5,
            right: dip_w,
            bottom: y + dip_h - 0.5,
        };
        unsafe {
            self.dc_target.DrawText(
                text,
                &self.text_format,
                &rect,
                brush,
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    unsafe fn draw_cpu_icon(&self, x: f32, y: f32, brush: &ID2D1SolidColorBrush) {
        unsafe {
            let stroke = 1.4_f32;
            let outer = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x + 3.0,
                    top: y + 3.0,
                    right: x + 13.0,
                    bottom: y + 13.0,
                },
                radiusX: 1.5,
                radiusY: 1.5,
            };
            self.dc_target
                .DrawRoundedRectangle(&outer, brush, stroke, Some(&self.stroke_style));

            let inner = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x + 6.0,
                    top: y + 6.0,
                    right: x + 10.0,
                    bottom: y + 10.0,
                },
                radiusX: 0.5,
                radiusY: 0.5,
            };
            self.dc_target
                .DrawRoundedRectangle(&inner, brush, 1.15, Some(&self.stroke_style));

            let pin_offsets = [5.3_f32, 8.0_f32, 10.7_f32];
            for &off in &pin_offsets {
                self.dc_target.DrawLine(
                    Vector2::new(x + off, y + 1.0),
                    Vector2::new(x + off, y + 2.8),
                    brush,
                    1.25,
                    Some(&self.stroke_style),
                );
                self.dc_target.DrawLine(
                    Vector2::new(x + off, y + 13.2),
                    Vector2::new(x + off, y + 15.0),
                    brush,
                    1.25,
                    Some(&self.stroke_style),
                );
                self.dc_target.DrawLine(
                    Vector2::new(x + 1.0, y + off),
                    Vector2::new(x + 2.8, y + off),
                    brush,
                    1.25,
                    Some(&self.stroke_style),
                );
                self.dc_target.DrawLine(
                    Vector2::new(x + 13.2, y + off),
                    Vector2::new(x + 15.0, y + off),
                    brush,
                    1.25,
                    Some(&self.stroke_style),
                );
            }
        }
    }

    unsafe fn draw_gpu_icon(&self, x: f32, y: f32, brush: &ID2D1SolidColorBrush) {
        unsafe {
            let stroke = 1.4_f32;
            if let Ok(path) = self.d2d_factory.CreatePathGeometry() {
                if let Ok(sink) = path.Open() {
                    sink.BeginFigure(
                        Vector2::new(x + 0.8, y + 2.0),
                        D2D1_FIGURE_BEGIN_HOLLOW,
                    );
                    sink.AddLine(Vector2::new(x + 2.5, y + 2.0));
                    sink.AddLine(Vector2::new(x + 2.5, y + 14.2));
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    let geom: ID2D1PathGeometry = path;
                    self.dc_target
                        .DrawGeometry(&geom, brush, stroke, Some(&self.stroke_style));
                }
            }

            let shroud = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x + 3.0,
                    top: y + 3.5,
                    right: x + 18.2,
                    bottom: y + 12.5,
                },
                radiusX: 1.5,
                radiusY: 1.5,
            };
            self.dc_target
                .DrawRoundedRectangle(&shroud, brush, stroke, Some(&self.stroke_style));

            let fan_centers = [x + 7.4, x + 13.8];
            let cy = y + 8.0;
            for &cx in &fan_centers {
                let fan = D2D1_ELLIPSE {
                    point: Vector2::new(cx, cy),
                    radiusX: 2.35,
                    radiusY: 2.35,
                };
                self.dc_target
                    .DrawEllipse(&fan, brush, 1.15, Some(&self.stroke_style));

                let hub = D2D1_ELLIPSE {
                    point: Vector2::new(cx, cy),
                    radiusX: 0.65,
                    radiusY: 0.65,
                };
                self.dc_target.FillEllipse(&hub, brush);
            }
        }
    }

    unsafe fn draw_ram_icon(&self, x: f32, y: f32, brush: &ID2D1SolidColorBrush) {
        unsafe {
            let stroke = 1.4_f32;
            let pcb = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x + 1.2,
                    top: y + 3.5,
                    right: x + 16.8,
                    bottom: y + 11.2,
                },
                radiusX: 1.2,
                radiusY: 1.2,
            };
            self.dc_target
                .DrawRoundedRectangle(&pcb, brush, stroke, Some(&self.stroke_style));

            let chip_xs = [3.6_f32, 7.8_f32, 12.0_f32];
            for &cx in &chip_xs {
                let chip = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: x + cx,
                        top: y + 5.6,
                        right: x + cx + 2.4,
                        bottom: y + 9.1,
                    },
                    radiusX: 0.4,
                    radiusY: 0.4,
                };
                self.dc_target
                    .DrawRoundedRectangle(&chip, brush, 1.1, Some(&self.stroke_style));
            }

            let pin_xs = [3.2_f32, 5.4_f32, 7.6_f32, 10.4_f32, 12.6_f32, 14.8_f32];
            for &px in &pin_xs {
                self.dc_target.DrawLine(
                    Vector2::new(x + px, y + 11.5),
                    Vector2::new(x + px, y + 13.6),
                    brush,
                    1.2,
                    Some(&self.stroke_style),
                );
            }
        }
    }
}

unsafe fn update_layered_from_surface(
    hwnd: HWND,
    surface: &DibSurface,
    pos_x: i32,
    pos_y: i32,
    px_w: i32,
    px_h: i32,
) {
    let pt_dst = POINT { x: pos_x, y: pos_y };
    let size = SIZE { cx: px_w, cy: px_h };
    let pt_src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };

    unsafe {
        let _ = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&pt_dst),
            Some(&size),
            Some(surface.hdc),
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
    }
}

struct AppState {
    hwnd: HWND,
    tooltip_hwnd: HWND,
    telemetry: Telemetry,
    renderer: Renderer,
    tray_icon: HICON,
    taskbar_created_msg: u32,
    hardware: HardwareInfo,
    data: TelemetryData,
    config: Config,
    blocks: Vec<MetricBlock>,
    hovered_metric: Option<MetricIcon>,
    tracking_mouse: bool,
    tooltip_visible: bool,
    widget_w: i32,
    widget_h: i32,
    pos_x: i32,
    pos_y: i32,
    dragging: bool,
    drag_start_cursor: POINT,
    drag_start_win: POINT,
    hidden_for_fullscreen: bool,
    needs_redraw: bool,
}

impl AppState {
    fn current_dpi(&self) -> u32 {
        unsafe {
            let tray = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
            let dpi = if !tray.0.is_null() {
                GetDpiForWindow(tray)
            } else {
                GetDpiForWindow(self.hwnd)
            };
            if dpi == 0 { 96 } else { dpi }
        }
    }

    fn compute_auto_position(&self, dpi: u32, w: i32, h: i32) -> Option<(i32, i32, RECT)> {
        unsafe {
            let shell_tray = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
            if shell_tray.0.is_null() || !IsWindowVisible(shell_tray).as_bool() {
                return None;
            }
            let mut tray_rect = RECT::default();
            if GetWindowRect(shell_tray, &mut tray_rect).is_err() {
                return None;
            }

            let scale = (dpi.max(96) as f32) / 96.0;
            let margin_16 = (16.0 * scale).round() as i32;
            let margin_14 = (14.0 * scale).round() as i32;

            let tray_notify =
                FindWindowExW(Some(shell_tray), None, w!("TrayNotifyWnd"), None).ok();
            let right_boundary = compute_tray_left_boundary(tray_notify, &tray_rect, scale);

            let x = match self.config.position {
                TaskbarPosition::Left => {
                    let mut left_x = tray_rect.left + margin_14;

                    let (taskbar_centered, widgets_enabled) = read_win11_taskbar_prefs();
                    if taskbar_centered && widgets_enabled {
                        let widgets_clear_x = tray_rect.left + (164.0 * scale).round() as i32;
                        if widgets_clear_x + w + margin_16 < right_boundary {
                            left_x = widgets_clear_x;
                        }
                    }

                    if let Ok(start_hwnd) = FindWindowExW(Some(shell_tray), None, w!("Start"), None)
                    {
                        if !start_hwnd.0.is_null() && IsWindowVisible(start_hwnd).as_bool() {
                            let mut start_rect = RECT::default();
                            if GetWindowRect(start_hwnd, &mut start_rect).is_ok()
                                && start_rect.right > start_rect.left
                            {
                                let overlaps_start =
                                    left_x < start_rect.right + (8.0 * scale) as i32
                                        && (left_x + w) > start_rect.left;
                                if overlaps_start {
                                    let after_start = start_rect.right + (12.0 * scale).round() as i32;
                                    if after_start + w + margin_16 <= right_boundary {
                                        left_x = after_start;
                                    }
                                }
                            }
                        }
                    }

                    left_x.min((right_boundary - margin_16 - w).max(tray_rect.left + 4))
                }
                TaskbarPosition::Right => {
                    (right_boundary - margin_16 - w).max(tray_rect.left + margin_14)
                }
            };

            let tray_h = tray_rect.bottom - tray_rect.top;
            let y = tray_rect.top + (tray_h - h) / 2;

            Some((x, y, tray_rect))
        }
    }

    fn update_position_and_render(&mut self, force_render: bool) {
        let dpi = self.current_dpi();
        let blocks = self.renderer.build_blocks(self.data, &self.config);
        let (px_w, px_h, dip_w, dip_h) = self.renderer.compute_layout(&blocks, dpi);

        let mut target_x = self.pos_x;
        let mut target_y = self.pos_y;

        if let Some((x, y, tray_rect)) = self.compute_auto_position(dpi, px_w, px_h) {
            if let Some((ox, oy)) = self.config.custom_offset {
                target_x = tray_rect.left + ox;
                target_y = tray_rect.top + oy;
            } else {
                target_x = x;
                target_y = y;
            }
        }

        let moved = target_x != self.pos_x || target_y != self.pos_y;
        let resized = px_w != self.widget_w || px_h != self.widget_h;
        self.pos_x = target_x;
        self.pos_y = target_y;
        self.widget_w = px_w;
        self.widget_h = px_h;
        self.blocks = blocks;

        if force_render || self.needs_redraw || moved || resized {
            if self.renderer.render_to_window(
                self.hwnd,
                self.pos_x,
                self.pos_y,
                &self.blocks,
                px_w,
                px_h,
                dip_w,
                dip_h,
                dpi,
                !self.config.locked,
                self.hovered_metric,
            ) {
                self.needs_redraw = false;
            }
        }
    }

    fn tooltip_text_for(&self, metric: MetricIcon) -> String {
        match metric {
            MetricIcon::Cpu => format!("{}: {}%", self.hardware.cpu_name, self.data.cpu_pct),
            MetricIcon::Gpu => format!("{}: {}%", self.hardware.gpu_name, self.data.gpu_pct),
            MetricIcon::Ram => format!(
                "RAM: {}.{} / {}.{} GB ({}%)",
                self.data.ram_tenths_gb / 10,
                self.data.ram_tenths_gb % 10,
                self.hardware.ram_total_tenths_gb / 10,
                self.hardware.ram_total_tenths_gb % 10,
                self.data.ram_pct
            ),
        }
    }

    fn hide_tooltip(&mut self) {
        if self.tooltip_visible && !self.tooltip_hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(self.tooltip_hwnd, SW_HIDE);
            }
            self.tooltip_visible = false;
        }
    }

    fn sync_tooltip(&mut self) {
        if self.hidden_for_fullscreen || self.dragging {
            self.hide_tooltip();
            return;
        }
        let Some(metric) = self.hovered_metric else {
            self.hide_tooltip();
            return;
        };
        let Some(block) = self.blocks.iter().find(|b| b.icon == metric).cloned() else {
            self.hide_tooltip();
            return;
        };

        let dpi = self.current_dpi();
        let scale = (dpi.max(96) as f32) / 96.0;
        let box_center_x =
            self.pos_x + (((block.box_rect.left + block.box_rect.right) * 0.5) * scale).round() as i32;

        let mon_rect = unsafe {
            let mon = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                mi.rcMonitor
            } else {
                RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                }
            }
        };

        let text = self.tooltip_text_for(metric);
        if self.renderer.render_tooltip(
            self.tooltip_hwnd,
            &text,
            box_center_x,
            self.pos_y,
            self.pos_y + self.widget_h,
            mon_rect,
            dpi,
        ) {
            unsafe {
                let _ = ShowWindow(self.tooltip_hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.tooltip_hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
            self.tooltip_visible = true;
        }
    }

    fn hit_test_box(&self, px_x: i32, px_y: i32) -> Option<MetricIcon> {
        let dpi = self.current_dpi();
        let scale = (dpi.max(96) as f32) / 96.0;
        let x = (px_x as f32) / scale;
        let y = (px_y as f32) / scale;
        for b in &self.blocks {
            if x >= b.box_rect.left
                && x <= b.box_rect.right
                && y >= b.box_rect.top
                && y <= b.box_rect.bottom
            {
                return Some(b.icon);
            }
        }
        None
    }

    fn check_fullscreen_and_zorder(&mut self) {
        unsafe {
            let is_fs = is_fullscreen_app_active();
            if is_fs != self.hidden_for_fullscreen {
                self.hidden_for_fullscreen = is_fs;
                if is_fs {
                    self.hide_tooltip();
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    return;
                } else {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    self.update_position_and_render(true);
                }
            }

            if self.hidden_for_fullscreen {
                return;
            }

            if !self.dragging {
                let dpi = self.current_dpi();
                if let Some((auto_x, auto_y, tray_rect)) =
                    self.compute_auto_position(dpi, self.widget_w, self.widget_h)
                {
                    let (nx, ny) = if let Some((ox, oy)) = self.config.custom_offset {
                        (tray_rect.left + ox, tray_rect.top + oy)
                    } else {
                        (auto_x, auto_y)
                    };
                    if nx != self.pos_x || ny != self.pos_y {
                        self.pos_x = nx;
                        self.pos_y = ny;
                        let _ = SetWindowPos(
                            self.hwnd,
                            Some(HWND_TOPMOST),
                            nx,
                            ny,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
                        );
                        return;
                    }
                }
            }

            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
            if self.tooltip_visible {
                let _ = SetWindowPos(
                    self.tooltip_hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
        }
    }

    fn toggle_component(&mut self, metric: MetricIcon) {
        let count = self.config.visible_count();
        match metric {
            MetricIcon::Cpu => {
                if self.config.show_cpu && count <= 1 {
                    return;
                }
                self.config.show_cpu = !self.config.show_cpu;
            }
            MetricIcon::Gpu => {
                if self.config.show_gpu && count <= 1 {
                    return;
                }
                self.config.show_gpu = !self.config.show_gpu;
            }
            MetricIcon::Ram => {
                if self.config.show_ram && count <= 1 {
                    return;
                }
                self.config.show_ram = !self.config.show_ram;
            }
        }
        self.hovered_metric = None;
        self.hide_tooltip();
        self.config.save();
        self.update_position_and_render(true);
    }

    fn refresh_now(&mut self) {
        self.data = self.telemetry.sample();
        self.needs_redraw = true;
        if !self.hidden_for_fullscreen {
            self.update_position_and_render(true);
            if self.hovered_metric.is_some() {
                self.sync_tooltip();
            }
        }
    }

    fn set_locked(&mut self, locked: bool) {
        self.config.locked = locked;
        self.config.save();
        self.update_position_and_render(true);
    }

    fn set_taskbar_position(&mut self, pos: TaskbarPosition) {
        self.config.position = pos;
        self.config.custom_offset = None;
        self.config.save();
        self.update_position_and_render(true);
    }

    fn set_ram_format(&mut self, fmt: RamFormat) {
        self.config.ram_format = fmt;
        self.config.save();
        self.update_position_and_render(true);
    }

    fn reset_position(&mut self) {
        self.config.custom_offset = None;
        self.set_locked(true);
    }

    fn add_tray_icon(&self) {
        add_or_delete_tray_icon(self.hwnd, self.tray_icon, true);
    }

    fn remove_tray_icon(&self) {
        add_or_delete_tray_icon(self.hwnd, self.tray_icon, false);
    }
}

fn read_reg_dword(hkey: HKEY, subkey: PCWSTR, value: PCWSTR) -> Option<u32> {
    unsafe {
        let mut data: u32 = 0;
        let mut size: u32 = size_of::<u32>() as u32;
        let status = RegGetValueW(
            hkey,
            subkey,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut c_void),
            Some(&mut size),
        );
        if status.is_ok() { Some(data) } else { None }
    }
}

fn read_reg_string(hkey: HKEY, subkey: PCWSTR, value: PCWSTR) -> Option<String> {
    unsafe {
        let mut size: u32 = 0;
        let st = RegGetValueW(hkey, subkey, value, RRF_RT_REG_SZ, None, None, Some(&mut size));
        if st.is_err() || size < 2 {
            return None;
        }
        let mut buf = vec![0u16; (size as usize).div_ceil(2)];
        let st2 = RegGetValueW(
            hkey,
            subkey,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        );
        if st2.is_err() {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

fn read_win11_taskbar_prefs() -> (bool, bool) {
    let adv = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");
    let centered = read_reg_dword(HKEY_CURRENT_USER, adv, w!("TaskbarAl")).unwrap_or(1) != 0;
    let widgets = read_reg_dword(HKEY_CURRENT_USER, adv, w!("TaskbarDa")).unwrap_or(0) != 0;
    (centered, widgets)
}

const RUN_SUBKEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE_NAME: PCWSTR = w!("SysTrayUsage");

fn is_autostart_enabled() -> bool {
    read_reg_string(HKEY_CURRENT_USER, RUN_SUBKEY, RUN_VALUE_NAME)
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
}

fn toggle_autostart() {
    unsafe {
        if is_autostart_enabled() {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_SUBKEY, RUN_VALUE_NAME);
        } else {
            let mut path_buf = [0u16; 1024];
            let len = GetModuleFileNameW(None, &mut path_buf) as usize;
            if len == 0 || len >= path_buf.len() {
                return;
            }
            let exe_path = String::from_utf16_lossy(&path_buf[..len]);
            let quoted = format!("\"{}\"", exe_path);
            let wide: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
            let byte_len = (wide.len() * size_of::<u16>()) as u32;
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_SUBKEY,
                RUN_VALUE_NAME,
                REG_SZ.0,
                Some(wide.as_ptr() as *const c_void),
                byte_len,
            );
        }
    }
}

unsafe fn compute_tray_left_boundary(
    tray_notify: Option<HWND>,
    tray_rect: &RECT,
    scale: f32,
) -> i32 {
    let mut boundary = tray_rect.right - (120.0 * scale) as i32;
    if let Some(notify) = tray_notify {
        if !notify.0.is_null() {
            let mut notify_rect = RECT::default();
            if unsafe { GetWindowRect(notify, &mut notify_rect) }.is_ok()
                && notify_rect.right > notify_rect.left
            {
                boundary = notify_rect.left;
            }
            if let Some(btn_rect) = unsafe { find_chevron_button_rect(notify, scale) } {
                boundary = boundary.min(btn_rect.left);
            }
        }
    }
    boundary
}

unsafe fn find_chevron_button_rect(tray_notify: HWND, scale: f32) -> Option<RECT> {
    struct SearchData {
        found: Option<RECT>,
        max_btn_w: i32,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let data = &mut *(lparam.0 as *mut SearchData);
            let mut cls = [0u16; 64];
            let len = GetClassNameW(hwnd, &mut cls);
            if len > 0 {
                let name = String::from_utf16_lossy(&cls[..len as usize]);
                if name == "Button" && IsWindowVisible(hwnd).as_bool() {
                    let mut rc = RECT::default();
                    if GetWindowRect(hwnd, &mut rc).is_ok()
                        && rc.right > rc.left
                        && rc.bottom > rc.top
                        && (rc.right - rc.left) <= data.max_btn_w
                    {
                        match data.found {
                            Some(prev) if prev.left <= rc.left => {}
                            _ => data.found = Some(rc),
                        }
                    }
                }
            }
            BOOL(1)
        }
    }

    let mut data = SearchData {
        found: None,
        max_btn_w: (64.0 * scale).ceil() as i32,
    };
    unsafe {
        let _ = EnumChildWindows(
            Some(tray_notify),
            Some(enum_proc),
            LPARAM(&mut data as *mut SearchData as isize),
        );
    }
    data.found
}

fn is_fullscreen_app_active() -> bool {
    unsafe {
        let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), None) else {
            return false;
        };
        if tray.0.is_null() {
            return false;
        }
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindow(Some(fg)).as_bool() || !IsWindowVisible(fg).as_bool() {
            return false;
        }
        if IsIconic(fg).as_bool() {
            return false;
        }

        let mut cls = [0u16; 128];
        let len = GetClassNameW(fg, &mut cls);
        if len > 0 {
            let name = String::from_utf16_lossy(&cls[..len as usize]);
            if matches!(
                name.as_str(),
                "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Progman"
                    | "WorkerW"
                    | "SysTrayUsageWidgetClass"
                    | "SysTrayUsageTooltipClass"
                    | "Windows.UI.Core.CoreWindow"
            ) {
                return false;
            }
        }

        let tray_mon = MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST);
        let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONULL);
        if fg_mon.is_invalid() || fg_mon != tray_mon {
            return false;
        }

        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(tray_mon, &mut mi).as_bool() {
            return false;
        }

        let mut fg_rect = RECT::default();
        if GetWindowRect(fg, &mut fg_rect).is_err() {
            return false;
        }

        fg_rect.left <= mi.rcMonitor.left
            && fg_rect.top <= mi.rcMonitor.top
            && fg_rect.right >= mi.rcMonitor.right
            && fg_rect.bottom >= mi.rcMonitor.bottom
    }
}

fn create_tray_icon_handle() -> HICON {
    unsafe {
        let w = 16i32;
        let h = 16i32;
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = null_mut();
        let hdc = CreateCompatibleDC(None);
        let Ok(color_bmp) = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(hdc);
            return HICON::default();
        };

        let pixels = slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        pixels.fill(0);

        let set_px = |px: &mut [u32], x: i32, y: i32, argb: u32| {
            if (0..16).contains(&x) && (0..16).contains(&y) {
                px[(y * 16 + x) as usize] = argb;
            }
        };

        let white = 0xFFFF_FFFFu32;
        for i in 3..=12 {
            set_px(pixels, i, 3, white);
            set_px(pixels, i, 12, white);
            set_px(pixels, 3, i, white);
            set_px(pixels, 12, i, white);
        }
        for y in 6..=9 {
            for x in 6..=9 {
                set_px(pixels, x, y, white);
            }
        }
        for &p in &[5, 8, 10] {
            set_px(pixels, p, 1, white);
            set_px(pixels, p, 2, white);
            set_px(pixels, p, 13, white);
            set_px(pixels, p, 14, white);
            set_px(pixels, 1, p, white);
            set_px(pixels, 2, p, white);
            set_px(pixels, 13, p, white);
            set_px(pixels, 14, p, white);
        }

        let mask_bmp = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
        let icon = if let Ok(mask) = mask_bmp {
            let info = ICONINFO {
                fIcon: BOOL(1),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask,
                hbmColor: color_bmp,
            };
            let hicon = CreateIconIndirect(&info).unwrap_or_default();
            let _ = DeleteObject(mask.into());
            hicon
        } else {
            HICON::default()
        };

        let _ = DeleteObject(color_bmp.into());
        let _ = DeleteDC(hdc);
        icon
    }
}

fn add_or_delete_tray_icon(hwnd: HWND, hicon: HICON, add: bool) {
    unsafe {
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAYICON,
            hIcon: hicon,
            ..Default::default()
        };
        let tip = "SysTrayUsage (CPU / GPU / RAM)";
        for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
            *dst = src;
        }
        let msg = if add { NIM_ADD } else { NIM_DELETE };
        let _ = Shell_NotifyIconW(msg, &nid);
    }
}

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn show_context_menu(hwnd: HWND, state: &mut AppState) {
    state.hide_tooltip();
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };

        let check_flag = |cond: bool| {
            if cond {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            }
        };

        // 1. Disabled header
        let _ = AppendMenuW(
            menu,
            MF_STRING | MF_GRAYED | MF_DISABLED,
            IDM_HEADER,
            w!("Click a component to show or hide it"),
        );

        // 2. Component visibility toggles with live values
        let cpu_label = to_wide_nul(&format!(
            "{}: {}%",
            state.hardware.cpu_name, state.data.cpu_pct
        ));
        let gpu_label = to_wide_nul(&format!(
            "{}: {}%",
            state.hardware.gpu_name, state.data.gpu_pct
        ));
        let ram_label = to_wide_nul(&format!(
            "RAM: {}.{} / {}.{} GB",
            state.data.ram_tenths_gb / 10,
            state.data.ram_tenths_gb % 10,
            state.hardware.ram_total_tenths_gb / 10,
            state.hardware.ram_total_tenths_gb % 10
        ));

        let _ = AppendMenuW(
            menu,
            check_flag(state.config.show_cpu),
            IDM_TOGGLE_CPU,
            PCWSTR(cpu_label.as_ptr()),
        );
        let _ = AppendMenuW(
            menu,
            check_flag(state.config.show_gpu),
            IDM_TOGGLE_GPU,
            PCWSTR(gpu_label.as_ptr()),
        );
        let _ = AppendMenuW(
            menu,
            check_flag(state.config.show_ram),
            IDM_TOGGLE_RAM,
            PCWSTR(ram_label.as_ptr()),
        );

        // 3. Separator
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

        // 4. Position & RAM format radio buttons
        let _ = AppendMenuW(menu, MF_STRING, IDM_POS_LEFT, w!("Позиція: Зліва"));
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            IDM_POS_RIGHT,
            w!("Позиція: Справа біля трею"),
        );
        let active_pos = match state.config.position {
            TaskbarPosition::Left => IDM_POS_LEFT as u32,
            TaskbarPosition::Right => IDM_POS_RIGHT as u32,
        };
        let _ = CheckMenuRadioItem(
            menu,
            IDM_POS_LEFT as u32,
            IDM_POS_RIGHT as u32,
            active_pos,
            MF_BYCOMMAND.0,
        );

        let _ = AppendMenuW(menu, MF_STRING, IDM_RAM_GB, w!("Формат RAM: ГБ"));
        let _ = AppendMenuW(menu, MF_STRING, IDM_RAM_PERCENT, w!("Формат RAM: %"));
        let active_ram = match state.config.ram_format {
            RamFormat::Gb => IDM_RAM_GB as u32,
            RamFormat::Percent => IDM_RAM_PERCENT as u32,
        };
        let _ = CheckMenuRadioItem(
            menu,
            IDM_RAM_GB as u32,
            IDM_RAM_PERCENT as u32,
            active_ram,
            MF_BYCOMMAND.0,
        );

        // 5. Separator
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

        // 6-8. Refresh, Lock/Reset, Autostart
        let _ = AppendMenuW(menu, MF_STRING, IDM_REFRESH_NOW, w!("Refresh now"));
        let lock_label = if state.config.locked {
            w!("Unlock Position")
        } else {
            w!("Lock Position")
        };
        let _ = AppendMenuW(menu, MF_STRING, IDM_TOGGLE_LOCK, lock_label);
        let _ = AppendMenuW(menu, MF_STRING, IDM_RESET_POS, w!("Reset Position"));
        let _ = AppendMenuW(
            menu,
            check_flag(is_autostart_enabled()),
            IDM_AUTOSTART,
            w!("Start with Windows"),
        );

        // 9. Separator + Exit
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT, w!("Exit"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWL_USERDATA, cs.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }

        let ptr = GetWindowLongPtrW(hwnd, GWL_USERDATA) as *mut AppState;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state = &mut *ptr;

        if msg == state.taskbar_created_msg && state.taskbar_created_msg != 0 {
            state.add_tray_icon();
            state.update_position_and_render(true);
            return LRESULT(0);
        }

        match msg {
            WM_TIMER => {
                match wparam.0 {
                    TIMER_TELEMETRY_ID => {
                        let new_data = state.telemetry.sample();
                        let changed = new_data != state.data;
                        state.data = new_data;
                        if changed {
                            state.needs_redraw = true;
                        }
                        if !state.hidden_for_fullscreen {
                            state.update_position_and_render(changed);
                            if changed && state.hovered_metric.is_some() {
                                state.sync_tooltip();
                            }
                        }
                    }
                    TIMER_ZORDER_ID => {
                        state.check_fullscreen_and_zorder();
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                state.hide_tooltip();
                state.update_position_and_render(true);
                LRESULT(0)
            }
            WM_SETCURSOR => {
                if !state.config.locked {
                    if let Ok(cur) = LoadCursorW(None, IDC_SIZEALL) {
                        SetCursor(Some(cur));
                        return LRESULT(1);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONDOWN => {
                if !state.config.locked {
                    state.hide_tooltip();
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    state.dragging = true;
                    state.drag_start_cursor = pt;
                    state.drag_start_win = POINT {
                        x: state.pos_x,
                        y: state.pos_y,
                    };
                    SetCapture(hwnd);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if !state.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut tme).is_ok() {
                        state.tracking_mouse = true;
                    }
                }

                if state.dragging && !state.config.locked {
                    let mut pt = POINT::default();
                    if GetCursorPos(&mut pt).is_ok() {
                        let dx = pt.x - state.drag_start_cursor.x;
                        let dy = pt.y - state.drag_start_cursor.y;
                        let nx = state.drag_start_win.x + dx;
                        let ny = state.drag_start_win.y + dy;
                        state.pos_x = nx;
                        state.pos_y = ny;

                        if let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), None) {
                            let mut tr = RECT::default();
                            if GetWindowRect(tray, &mut tr).is_ok() {
                                state.config.custom_offset = Some((nx - tr.left, ny - tr.top));
                            }
                        }

                        let _ = SetWindowPos(
                            hwnd,
                            Some(HWND_TOPMOST),
                            nx,
                            ny,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_NOSIZE,
                        );
                    }
                } else {
                    let px_x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let px_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let new_hover = state.hit_test_box(px_x, px_y);
                    if new_hover != state.hovered_metric {
                        state.hovered_metric = new_hover;
                        state.update_position_and_render(true);
                        state.sync_tooltip();
                    }
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                state.tracking_mouse = false;
                if state.hovered_metric.is_some() {
                    state.hovered_metric = None;
                    state.hide_tooltip();
                    state.update_position_and_render(true);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                if state.dragging {
                    state.dragging = false;
                    let _ = ReleaseCapture();
                    state.config.save();
                }
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                show_context_menu(hwnd, state);
                LRESULT(0)
            }
            WM_TRAYICON => {
                if lparam.0 as u32 == WM_RBUTTONUP {
                    show_context_menu(hwnd, state);
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                let cmd = wparam.0 & 0xFFFF;
                match cmd {
                    IDM_TOGGLE_CPU => state.toggle_component(MetricIcon::Cpu),
                    IDM_TOGGLE_GPU => state.toggle_component(MetricIcon::Gpu),
                    IDM_TOGGLE_RAM => state.toggle_component(MetricIcon::Ram),
                    IDM_POS_LEFT => state.set_taskbar_position(TaskbarPosition::Left),
                    IDM_POS_RIGHT => state.set_taskbar_position(TaskbarPosition::Right),
                    IDM_RAM_GB => state.set_ram_format(RamFormat::Gb),
                    IDM_RAM_PERCENT => state.set_ram_format(RamFormat::Percent),
                    IDM_REFRESH_NOW => state.refresh_now(),
                    IDM_TOGGLE_LOCK => state.set_locked(!state.config.locked),
                    IDM_RESET_POS => state.reset_position(),
                    IDM_AUTOSTART => toggle_autostart(),
                    IDM_EXIT => {
                        let _ = DestroyWindow(hwnd);
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = KillTimer(Some(hwnd), TIMER_TELEMETRY_ID);
                let _ = KillTimer(Some(hwnd), TIMER_ZORDER_ID);
                state.hide_tooltip();
                if !state.tooltip_hwnd.0.is_null() {
                    let _ = DestroyWindow(state.tooltip_hwnd);
                    state.tooltip_hwnd = HWND::default();
                }
                state.remove_tray_icon();
                if !state.tray_icon.is_invalid() {
                    let _ = DestroyIcon(state.tray_icon);
                }
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe extern "system" fn tip_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn run() -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let mutex = CreateMutexW(None, false, w!("Local\\SysTrayUsage_SingleInstance_Mutex"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(mutex);
            return Ok(());
        }

        let com_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();

        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("SysTrayUsageWidgetClass");
        let tip_class_name = w!("SysTrayUsageTooltipClass");
        let arrow_cursor = LoadCursorW(None, IDC_ARROW)?;

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hCursor: arrow_cursor,
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let tip_wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(tip_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: arrow_cursor,
            lpszClassName: tip_class_name,
            ..Default::default()
        };
        RegisterClassExW(&tip_wc);

        let tray = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
        let initial_dpi = if !tray.0.is_null() {
            let d = GetDpiForWindow(tray);
            if d == 0 { 96 } else { d }
        } else {
            96
        };

        let hardware = HardwareInfo::detect();
        let config = Config::load();
        let telemetry = Telemetry::new();
        let (ram_tenths_gb, ram_pct, _) = sample_memory();
        let data = TelemetryData {
            cpu_pct: 0,
            gpu_pct: 0,
            ram_tenths_gb,
            ram_pct,
        };
        let renderer = Renderer::new(initial_dpi)?;
        let tray_icon = create_tray_icon_handle();
        let taskbar_created_msg = RegisterWindowMessageW(w!("TaskbarCreated"));

        let tooltip_hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            tip_class_name,
            w!("SysTrayUsageTooltip"),
            WS_POPUP,
            0,
            0,
            100,
            28,
            None,
            None,
            Some(hinstance.into()),
            None,
        )?;

        let mut state = Box::new(AppState {
            hwnd: HWND::default(),
            tooltip_hwnd,
            telemetry,
            renderer,
            tray_icon,
            taskbar_created_msg,
            hardware,
            data,
            config,
            blocks: Vec::new(),
            hovered_metric: None,
            tracking_mouse: false,
            tooltip_visible: false,
            widget_w: 180,
            widget_h: 28,
            pos_x: 0,
            pos_y: 0,
            dragging: false,
            drag_start_cursor: POINT::default(),
            drag_start_win: POINT::default(),
            hidden_for_fullscreen: false,
            needs_redraw: true,
        });

        let ex_style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

        let hwnd = CreateWindowExW(
            ex_style,
            class_name,
            w!("SysTrayUsage"),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            180,
            28,
            None,
            None,
            Some(hinstance.into()),
            Some((&mut *state) as *mut AppState as *const c_void),
        )?;

        state.hwnd = hwnd;
        state.add_tray_icon();
        state.update_position_and_render(true);

        if !is_fullscreen_app_active() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                state.pos_x,
                state.pos_y,
                state.widget_w,
                state.widget_h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        } else {
            state.hidden_for_fullscreen = true;
        }

        let _ = SetTimer(Some(hwnd), TIMER_TELEMETRY_ID, TELEMETRY_INTERVAL_MS, None);
        let _ = SetTimer(Some(hwnd), TIMER_ZORDER_ID, ZORDER_INTERVAL_MS, None);

        let mut msg: MSG = zeroed();
        loop {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        SetWindowLongPtrW(hwnd, GWL_USERDATA, 0);
        drop(state);

        if com_init {
            CoUninitialize();
        }
        let _ = CloseHandle(mutex);
        Ok(())
    }
}

fn main() {
    if let Err(err) = run() {
        let _ = Error::from(err);
    }
}
