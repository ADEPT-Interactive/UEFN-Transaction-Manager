use crate::model::Draft;
use std::{cell::Cell, path::PathBuf, ptr::null_mut as nil};
use utm::{catalog::Result, edit};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Controls::{Dialogs::*, *},
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
};
const FAMILIES: i32 = 127;
const AGE: i32 = 128;
const POLICY: i32 = 129;
const AREA: i32 = 130;
const RANDOM: i32 = 131;
const GAMEPLAY: i32 = 132;
const DISCOVER: i32 = 133;
const POLICIES: [(i32, &str, &str); 3] = [
    (AREA, "paidArea", "Paid area"),
    (RANDOM, "paidRandomItem", "Paid random item"),
    (GAMEPLAY, "consequentialToGameplay", "Affects gameplay"),
];
const OPEN: i32 = 101;
const SAMPLE: i32 = 102;
const EXPORT: i32 = 103;
const THEME: i32 = 104;
const SEARCH: i32 = 105;
const LIST: i32 = 106;
const NAME: i32 = 107;
const PRICE: i32 = 108;
const DESC: i32 = 109;
const APPLY: i32 = 110;
const UNDO: i32 = 111;
const CHECK: i32 = 112;
const PREVIEW: i32 = 113;
const CODE: i32 = 114;
const SHORT: i32 = 115;
const APPROVE: i32 = 125;
const BLANK: i32 = 126;
const SETTINGS: i32 = 120;
const CONNECT: i32 = 121;
const SYNC: i32 = 122;
const BUILD: i32 = 123;
const HISTORY: i32 = 124;
const NEW: i32 = 116;
const MORE: i32 = 117;
const TOOLS: i32 = 118;
const SAVE_CODE: i32 = 119;
const ACTION: u32 = WM_APP + 1;
thread_local! {
static CONTRAST:Cell<bool>=const{Cell::new(false)};
static DARK:Cell<bool>=const{Cell::new(true)};
static DPI:Cell<i32>=const{Cell::new(96)};
static FONTS:Cell<[HFONT;6]>=const{Cell::new([nil();6])};
static HOME:Cell<bool>=const{Cell::new(false)};
}
fn px(x: i32) -> i32 {
    x * DPI.get() / 96
}
unsafe fn system_colors() {
    let mut hc: HIGHCONTRASTW = std::mem::zeroed();
    hc.cbSize = std::mem::size_of::<HIGHCONTRASTW>() as u32;
    if SystemParametersInfoW(
        SPI_GETHIGHCONTRAST,
        hc.cbSize,
        (&mut hc as *mut HIGHCONTRASTW).cast(),
        0,
    ) != 0
    {
        CONTRAST.set(hc.dwFlags & HCF_HIGHCONTRASTON != 0);
    }
}
fn col(i: usize) -> u32 {
    if CONTRAST.get() {
        let role = match i {
            0..=2 | 6 => COLOR_WINDOW,
            5 => COLOR_HIGHLIGHT,
            8 => COLOR_HIGHLIGHTTEXT,
            _ => COLOR_WINDOWTEXT,
        };
        return unsafe { GetSysColor(role) };
    }
    let c = if DARK.get() {
        [
            0x0c101a, 0x151b28, 0x222b3d, 0xf2f6ff, 0xaab9d1, 0x75e6cc, 0x193b40, 0x35435a,
            0x092622, 0xffb597,
        ]
    } else {
        [
            0xeff3f7, 0xffffff, 0xe7edf4, 0x152335, 0x475d74, 0x006c60, 0xd8f3ee, 0xcbd7e4,
            0xffffff, 0xa03b17,
        ]
    }[i];
    (c >> 16) | (c & 0xff00) | ((c & 255) << 16)
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn get(h: HWND, id: i32) -> String {
    let c = GetDlgItem(h, id);
    let mut buf = vec![0; GetWindowTextLengthW(c) as usize + 1];
    let n = GetWindowTextW(c, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..n as usize])
}
unsafe fn set(h: HWND, id: i32, s: &str) {
    SetDlgItemTextW(h, id, wide(s).as_ptr());
}
unsafe fn rect(dc: HDC, r: RECT, index: usize) {
    SetDCBrushColor(dc, col(index));
    FillRect(dc, &r, GetStockObject(DC_BRUSH) as HBRUSH);
}
unsafe fn label(dc: HDC, mut r: RECT, s: &str, font: usize, color: usize, align: u32) {
    let old = SelectObject(dc, FONTS.get()[font]);
    SetTextColor(
        dc,
        col(if CONTRAST.get() && color == 5 {
            3
        } else {
            color
        }),
    );
    SetBkMode(dc, TRANSPARENT as i32);
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut r,
        DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | align,
    );
    SelectObject(dc, old);
}
unsafe fn tile(dc: HDC, r: RECT, c: usize) {
    let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    SetDCBrushColor(dc, col(c));
    RoundRect(dc, r.left, r.top, r.right, r.bottom, px(14), px(14));
    SelectObject(dc, brush);
    SelectObject(dc, pen);
}
unsafe fn draw(d: &DRAWITEMSTRUCT) {
    let dc = d.hDC;
    let mut r = d.rcItem;
    let selected = d.itemState & ODS_SELECTED != 0;
    if d.CtlType == ODT_LISTBOX {
        if d.itemID == u32::MAX {
            return;
        }
        let n = SendMessageW(d.hwndItem, LB_GETTEXTLEN, d.itemID as usize, 0);
        if n < 0 {
            return;
        }
        let mut buf = vec![0; n as usize + 1];
        SendMessageW(
            d.hwndItem,
            LB_GETTEXT,
            d.itemID as usize,
            buf.as_mut_ptr() as isize,
        );
        let value = String::from_utf16_lossy(&buf[..n as usize]);
        let mut fields = value.split('\t');
        rect(dc, r, if selected { 6 } else { 1 });
        if selected {
            rect(
                dc,
                RECT {
                    right: r.left + px(3),
                    ..r
                },
                5,
            );
        }
        let name = fields.next().unwrap_or("");
        let kind = fields.next().unwrap_or("");
        let badge = RECT {
            left: r.left + px(12),
            top: r.top + px(12),
            right: r.left + px(49),
            bottom: r.top + px(49),
        };
        tile(dc, badge, if selected { 5 } else { 2 });
        label(
            dc,
            badge,
            match kind {
                "Bundle" => "▦",
                "Alternate offer" => "↳",
                "Consumable" => "◈",
                _ => "◆",
            },
            3,
            if selected { 8 } else { 5 },
            DT_CENTER,
        );
        r.left += px(61);
        r.right -= px(12);
        label(
            dc,
            RECT {
                top: r.top + px(6),
                bottom: r.top + px(31),
                ..r
            },
            name,
            1,
            3,
            0,
        );
        r.top += px(25);
        label(dc, r, kind, 2, 4, 0);
        label(
            dc,
            r,
            fields.next().unwrap_or(""),
            2,
            if selected { 5 } else { 4 },
            DT_RIGHT,
        );
    } else {
        let id = d.CtlID as i32;
        let title = get(GetParent(d.hwndItem), id);
        let primary = id == APPLY
            || id == NEW
            || id == BUILD
            || HOME.get() && id == OPEN
            || matches!(id, AREA | GAMEPLAY | RANDOM) && title.starts_with("On ");
        rect(dc, r, if id == NEW { 0 } else { 1 });
        tile(
            dc,
            r,
            if selected && !CONTRAST.get() {
                7
            } else if primary {
                5
            } else {
                2
            },
        );
        label(
            dc,
            r,
            &title,
            1,
            if primary && (!selected || CONTRAST.get()) {
                8
            } else {
                3
            },
            DT_CENTER,
        );
    }
    if d.itemState & ODS_FOCUS != 0 {
        DrawFocusRect(dc, &d.rcItem);
    }
}
unsafe fn welcome(h: HWND, on: bool) {
    HOME.set(on);
    for id in (1..=22).chain(101..=126).chain([DISCOVER]) {
        let show = if on {
            matches!(
                id,
                1 | 2 | 12 | 16..=22 | OPEN | SAMPLE | BLANK | DISCOVER | THEME
            )
        } else {
            !matches!(id, 16..=22 | BLANK | DISCOVER | CODE | SAVE_CODE | APPROVE)
        };
        ShowWindow(GetDlgItem(h, id), if show { SW_SHOWNA } else { SW_HIDE });
    }
    set(h, SAMPLE, if on { "Explore sample" } else { "Sample" });
    set(
        h,
        OPEN,
        if on {
            "Open project   Ctrl+O"
        } else {
            "Open project"
        },
    );
    layout(h);
    SetFocus(GetDlgItem(h, if on { OPEN } else { SEARCH }));
}
unsafe fn home_paint(dc: HDC, r: RECT) {
    let width = r.right * 96 / DPI.get();
    let height = r.bottom * 96 / DPI.get();
    let w = (width - 120).min(940);
    let x = (width - w) / 2;
    let y = ((height - 470) / 2).max(92);
    let card = |x, y, w, h| RECT {
        left: px(x),
        top: px(y),
        right: px(x + w),
        bottom: px(y + h),
    };
    tile(dc, card(x, y, w, 272), 1);
    let half = (w - 18) / 2;
    for n in 0..2 {
        tile(dc, card(x + n * (half + 18), y + 290, half, 186), 1);
    }
    let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    let cx = x + w - 122;
    let cy = y + 135;
    let point = |a, b| POINT {
        x: px(cx + a),
        y: px(cy + b),
    };
    for (dy, color) in [(48, 2), (24, 6), (0, 5)] {
        SetDCBrushColor(dc, col(color));
        let points = [
            point(-81, dy - 17),
            point(0, dy - 65),
            point(81, dy - 17),
            point(0, dy + 32),
        ];
        Polygon(dc, points.as_ptr(), 4);
    }
    SetDCBrushColor(dc, col(8));
    let points = [point(-32, -17), point(0, -36), point(32, -17), point(0, 2)];
    Polygon(dc, points.as_ptr(), 4);
    SelectObject(dc, brush);
    SelectObject(dc, pen);
}
unsafe fn layout(h: HWND) {
    let mut area = std::mem::zeroed::<RECT>();
    GetClientRect(h, &mut area);
    let width = area.right * 96 / DPI.get();
    let height = area.bottom * 96 / DPI.get();
    let left = (width * 36 / 100).clamp(265, 430);
    let x = left + 42;
    let w = width - x - 28;
    let place = |id, x, y, w: i32, height: i32| {
        let y = if (4..=11).contains(&id) && id != 11
            || id == 13
            || matches!(
                id,
                SEARCH | LIST | MORE | NAME | PRICE | SHORT | DESC | CODE
            ) {
            y + 58
        } else {
            y
        };
        MoveWindow(
            GetDlgItem(h, id),
            px(x),
            px(y),
            px(w.max(1)),
            px(height.max(1)),
            1,
        );
    };
    if HOME.get() {
        let w = (width - 120).min(940);
        let x = (width - w) / 2;
        let y = ((height - 470) / 2).max(92);
        place(1, x, 27, 42, 40);
        place(2, x + 56, 33, 310, 26);
        place(THEME, x + w - 74, 29, 74, 34);
        place(16, x + 34, y + 35, w - 260, 24);
        place(17, x + 34, y + 72, w - 260, 54);
        place(18, x + 34, y + 136, w - 260, 30);
        place(OPEN, x + 34, y + 195, 186, 44);
        place(DISCOVER, x + 232, y + 195, 186, 44);
        let half = (w - 18) / 2;
        for (n, id) in [(0, BLANK), (1, SAMPLE)] {
            let offset = x + n * (half + 18) + 24;
            place(19 + 2 * n, offset, y + 322, half - 40, 29);
            place(20 + 2 * n, offset, y + 359, half - 42, 25);
            place(id, offset, y + 407, 172, 39);
        }
        place(12, x, height - 53, w, 30);
        InvalidateRect(h, nil(), 1);
        return;
    }
    place(14, 24, 78, width - 545, 23);
    place(15, 24, 102, width - 545, 20);
    place(APPROVE, width - 190, height - 42, 166, 32);
    place(CONNECT, width - 506, 84, 132, 34);
    place(SYNC, width - 365, 84, 100, 34);
    place(HISTORY, width - 256, 84, 106, 34);
    place(BUILD, width - 141, 84, 117, 34);
    place(1, 24, 16, 42, 40);
    place(2, 80, 13, width - 614, 27);
    place(3, 81, 40, width - 614, 20);
    place(TOOLS, width - 522, 20, 126, 34);
    place(SAMPLE, width - 389, 20, 82, 34);
    place(OPEN, width - 296, 20, 114, 34);
    place(EXPORT, width - 174, 20, 81, 34);
    place(THEME, width - 85, 20, 61, 34);
    place(4, 24, 96, left - 95, 24);
    place(5, left - 68, 96, 68, 24);
    place(SEARCH, 24, 132, left - 24, 32);
    place(LIST, 24, 177, left - 24, height - 356);
    place(NEW, 24, height - 108, left - 24, 38);
    place(MORE, x + w - 129, 100, 129, 34);
    place(SETTINGS, x + 172, height - 124, 94, 36);
    place(SAVE_CODE, x, height - 124, 132, 36);
    place(6, x, 96, w - 140, 30);
    place(7, x, 129, w - 134, 23);
    place(8, x, 176, w - 152, 22);
    place(9, x + w - 134, 176, 134, 22);
    place(NAME, x, 202, w - 150, 34);
    place(PRICE, x + w - 134, 202, 134, 34);
    place(13, x, 250, w, 22);
    place(SHORT, x, 274, w, 33);
    place(10, x, 317, w, 22);
    let settings = IsWindowVisible(GetDlgItem(h, AGE)) != 0;
    place(DESC, x, 342, w, height - if settings { 630 } else { 584 });
    place(23, x, height - 216, w - 150, 21);
    place(24, x + w - 134, height - 216, 134, 21);
    place(FAMILIES, x, height - 192, w - 150, 33);
    place(AGE, x + w - 134, height - 192, 134, 33);
    place(11, x, height - 170, w - 140, 24);
    place(POLICY, x + w - 136, height - 176, 136, 34);
    for (idx, (id, _, _)) in POLICIES.iter().enumerate() {
        place(*id, x, 225 + idx as i32 * 45, w, 36);
    }
    place(UNDO, x, height - 124, 72, 36);
    place(CHECK, x + 80, height - 124, 82, 36);
    place(APPLY, x + w - 116, height - 124, 116, 36);
    place(PREVIEW, x + w - 203, height - 124, 79, 36);
    place(CODE, x, 166, w, height - 361);
    place(12, 24, height - 40, width - 222, 28);
    InvalidateRect(h, nil(), 1);
}
unsafe extern "system" fn proc(h: HWND, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
            system_colors();
            RedrawWindow(
                h,
                nil(),
                nil(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
            0
        }
        WM_GETMINMAXINFO => {
            (*(b as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                x: px(870),
                y: px(713),
            };
            0
        }
        WM_DPICHANGED => {
            DPI.set((a & 65535) as i32);
            let old = FONTS.get();
            fonts();
            for id in (1..=24).chain(101..=133) {
                style(GetDlgItem(h, id), id);
            }
            SendMessageW(GetDlgItem(h, LIST), LB_SETITEMHEIGHT, 0, px(60) as isize);
            for f in old {
                DeleteObject(f);
            }
            let r = &*(b as *const RECT);
            SetWindowPos(
                h,
                nil(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            layout(h);
            0
        }
        WM_TIMER if a == 44 => {
            PostMessageW(h, ACTION, 997, 0);
            0
        }
        WM_SIZE => {
            layout(h);
            0
        }
        WM_CLOSE => {
            PostMessageW(h, ACTION, 999, 0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_COMMAND => {
            let id = (a & 65535) as i32;
            let event = (a >> 16) as u32;
            if matches!(id, NAME | SHORT | DESC | PRICE | CODE | AGE | FAMILIES)
                && event == EN_CHANGE
                && GetFocus() == GetDlgItem(h, id)
            {
                set(h, 12, "Editing draft   /   Ctrl+Enter to apply changes.");
            }
            if id == LIST && event == LBN_SELCHANGE
                || id == SEARCH && event == EN_CHANGE
                || event == 0
                    && matches!(
                        id,
                        OPEN | SAMPLE
                            | POLICY
                            | AREA
                            | RANDOM
                            | DISCOVER
                            | GAMEPLAY
                            | BLANK
                            | EXPORT
                            | THEME
                            | CHECK
                            | UNDO
                            | APPLY
                            | PREVIEW
                            | MORE
                            | NEW
                            | TOOLS
                            | APPROVE
                            | CONNECT
                            | SYNC
                            | HISTORY
                            | BUILD
                            | SETTINGS
                            | SAVE_CODE
                    )
            {
                PostMessageW(h, ACTION, id as usize, 0);
            }
            0
        }
        WM_MEASUREITEM => {
            (*(b as *mut MEASUREITEMSTRUCT)).itemHeight = px(60) as u32;
            1
        }
        WM_DRAWITEM => {
            draw(&*(b as *const DRAWITEMSTRUCT));
            1
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
            let dc = BeginPaint(h, &mut ps);
            let mut r = std::mem::zeroed::<RECT>();
            GetClientRect(h, &mut r);
            rect(dc, r, 0);
            if HOME.get() {
                home_paint(dc, r);
                EndPaint(h, &ps);
                return 0;
            }
            rect(
                dc,
                RECT {
                    bottom: px(130),
                    ..r
                },
                1,
            );
            rect(
                dc,
                RECT {
                    top: px(71),
                    bottom: px(72),
                    ..r
                },
                7,
            );
            let split = px(((r.right * 96 / DPI.get()) * 36 / 100).clamp(265, 430) + 18);
            tile(
                dc,
                RECT {
                    left: split,
                    top: px(144),
                    right: r.right - px(12),
                    bottom: r.bottom - px(56),
                },
                1,
            );
            rect(
                dc,
                RECT {
                    top: r.bottom - px(49),
                    bottom: r.bottom - px(48),
                    ..r
                },
                7,
            );
            EndPaint(h, &ps);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let dc = a as HDC;
            let id = GetDlgCtrlID(b as HWND);
            let bg = match id {
                1 => 5,
                2 if HOME.get() => 0,
                4 | 5 | 12 => 0,
                FAMILIES | AGE | SEARCH | NAME | SHORT | PRICE | DESC | CODE => 2,
                _ => 1,
            };
            let fg = match id {
                1 => 8,
                23 | 24 | 18 | 20 | 22 | 15 | 3 | 13 | 7 | 8 | 9 | 10 | 11 => 4,
                5 | 12 | 14 | 16 => 5,
                _ => 3,
            };
            SetTextColor(dc, col(if CONTRAST.get() && fg == 5 { 3 } else { fg }));
            SetBkColor(dc, col(bg));
            SetDCBrushColor(dc, col(bg));
            GetStockObject(DC_BRUSH) as isize
        }
        _ => DefWindowProcW(h, m, a, b),
    }
}
unsafe fn fonts() {
    FONTS.set(
        [
            (15, 400),
            (15, 600),
            (13, 400),
            (22, 600),
            (14, 400),
            (34, 600),
        ]
        .map(|(size, weight)| {
            CreateFontW(
                -px(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                if size == 14 {
                    w!("Consolas")
                } else {
                    w!("Segoe UI")
                },
            )
        }),
    );
}
unsafe fn style(c: HWND, id: i32) {
    let font = match id {
        17 => 5,
        16 => 1,
        18 | 20 | 22 => 0,
        1 | 6 | 19 | 21 => 3,
        2 | 4 | 5 | 14 => 1,
        15 | 3 | 13 | 7 | 8 | 9 | 10 | 11 | 12 => 2,
        CODE => 4,
        _ => 0,
    };
    SendMessageW(c, WM_SETFONT, FONTS.get()[font] as usize, 1);
    if id == CODE {
        SendMessageW(c, 0xc5, 16 * 1024 * 1024, 0);
    }
    if matches!(
        id,
        AGE | FAMILIES | NAME | SHORT | PRICE | DESC | SEARCH | CODE
    ) {
        SendMessageW(c, 0xd3, 3, (px(8) * 65537) as isize);
    }
}
unsafe fn create(h: HWND) {
    fonts();
    for (id, title) in [
        (1, "◆"),
        (16, "PROJECT WORKSPACE"),
        (17, "Build your island catalog"),
        (
            18,
            "Open a UEFN project, managed Verse file or saved catalog.",
        ),
        (19, "Start from scratch"),
        (20, "Create offers and bundles in a blank draft."),
        (21, "Try a sample island"),
        (22, "Explore an example without changing any files."),
        (BLANK, "New catalog"),
        (2, "Transaction Manager"),
        (3, "Offline workspace"),
        (OPEN, "Open project"),
        (DISCOVER, "Find UEFN project"),
        (TOOLS, "Workspace  ▾"),
        (14, "○   Workflow not checked"),
        (15, "Agent access off   /   Workspace to configure"),
        (APPROVE, "Approve agent save"),
        (CONNECT, "Check editor"),
        (SYNC, "Sync draft"),
        (HISTORY, "Restore…"),
        (BUILD, "Compile  F7"),
        (NEW, "＋   Create offer"),
        (MORE, "Offer tools  ▾"),
        (SAVE_CODE, "Save Verse…"),
        (SAMPLE, "Sample"),
        (EXPORT, "Export"),
        (THEME, "Light"),
        (4, "Search catalog"),
        (5, ""),
        (SEARCH, ""),
        (LIST, ""),
        (6, "Offer details"),
        (7, ""),
        (8, "Display name"),
        (NAME, ""),
        (9, "Price · V-Bucks"),
        (PRICE, ""),
        (13, "Short description   /   100 characters"),
        (SHORT, ""),
        (10, "Description"),
        (DESC, ""),
        (23, "Blocked platforms   /   Xbox, iOS"),
        (FAMILIES, ""),
        (24, "Minimum age"),
        (AGE, ""),
        (11, ""),
        (POLICY, "Flags and odds"),
        (AREA, "Paid area"),
        (RANDOM, "Paid random item"),
        (GAMEPLAY, "Affects gameplay"),
        (UNDO, "Undo"),
        (CHECK, "Validate"),
        (SETTINGS, "Settings"),
        (PREVIEW, "Verse"),
        (APPLY, "Apply draft"),
        (CODE, ""),
        (12, ""),
    ] {
        let (class, flags) = match id {
            FAMILIES | AGE | SEARCH | NAME | SHORT | PRICE => {
                (w!("EDIT"), WS_TABSTOP | ES_AUTOHSCROLL as u32)
            }
            DESC | CODE => (
                w!("EDIT"),
                WS_TABSTOP
                    | WS_VSCROLL
                    | (ES_MULTILINE
                        | ES_AUTOVSCROLL
                        | ES_WANTRETURN
                        | if id == CODE { ES_READONLY } else { 0 }) as u32,
            ),
            LIST => (
                w!("LISTBOX"),
                WS_TABSTOP
                    | WS_VSCROLL
                    | (LBS_HASSTRINGS | LBS_OWNERDRAWFIXED | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT)
                        as u32,
            ),
            1..=24 => (w!("STATIC"), if id == 1 { 0x201 } else { 0x4080 }),
            _ => (w!("BUTTON"), WS_TABSTOP | BS_OWNERDRAW as u32),
        };
        let c = CreateWindowExW(
            0,
            class,
            wide(title).as_ptr(),
            WS_CHILD | WS_VISIBLE | flags,
            0,
            0,
            1,
            1,
            h,
            id as HMENU,
            nil(),
            nil(),
        );
        style(c, id);
    }
    SendMessageW(
        GetDlgItem(h, SEARCH),
        0x1501,
        1,
        w!("Search name or Verse key") as isize,
    );
    for id in [
        23, 24, FAMILIES, AGE, POLICY, AREA, RANDOM, GAMEPLAY, DISCOVER,
    ] {
        ShowWindow(GetDlgItem(h, id), SW_HIDE);
    }
    ShowWindow(GetDlgItem(h, APPROVE), SW_HIDE);
    ShowWindow(GetDlgItem(h, CODE), SW_HIDE);
    ShowWindow(GetDlgItem(h, SAVE_CODE), SW_HIDE);
    layout(h);
}
unsafe fn choose(h: HWND, save: bool, verse: bool) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut buf = vec![0u16; 32768];
    let mut dlg = std::mem::zeroed::<OPENFILENAMEW>();
    dlg.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dlg.hwndOwner = h;
    dlg.lpstrFile = buf.as_mut_ptr();
    dlg.nMaxFile = buf.len() as u32;
    dlg.lpstrFilter = if verse {
        w!("Verse source\0*.verse\0")
    } else if save {
        w!("Catalog JSON\0*.json\0")
    } else {
        w!("Project, catalog or Verse\0*.uefnproject;*.json;*.verse;*.snapshot\0All files\0*.*\0")
    };
    dlg.lpstrDefExt = if verse { w!("verse") } else { w!("json") };
    dlg.Flags = OFN_EXPLORER
        | OFN_PATHMUSTEXIST
        | OFN_NOCHANGEDIR
        | if save { 0 } else { OFN_FILEMUSTEXIST };
    let ok = if save {
        GetSaveFileNameW(&mut dlg)
    } else {
        GetOpenFileNameW(&mut dlg)
    };
    if ok == 0 {
        return None;
    }
    Some(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|x| *x == 0)?]).into())
}
unsafe fn menu(h: HWND, id: i32, titles: &[&str]) -> i32 {
    let m = CreatePopupMenu();
    let mut r = std::mem::zeroed::<RECT>();
    GetWindowRect(GetDlgItem(h, id), &mut r);
    for (i, t) in titles.iter().enumerate() {
        AppendMenuW(m, MF_STRING, i + 1, wide(t).as_ptr());
    }
    let choice = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_NONOTIFY,
        r.left,
        r.bottom,
        0,
        h,
        nil(),
    );
    DestroyMenu(m);
    choice
}
type EditorReply = (
    Draft,
    Option<utm_desktop::agent::Agent>,
    std::result::Result<String, String>,
);
struct App {
    editor: Option<std::sync::mpsc::Receiver<EditorReply>>,
    h: HWND,
    d: Draft,
    agent: Option<utm_desktop::agent::Agent>,
    ids: Vec<String>,
    task: Option<std::sync::mpsc::Receiver<(String, String)>>,
    review: bool,
    flags: Option<utm::Value>,
    settings: bool,
    preview: bool,
    patch: Option<utm::Value>,
    source: Option<PathBuf>,
}
impl App {
    unsafe fn background(
        &mut self,
        label: &str,
        work: impl FnOnce(&mut Draft, &mut Option<utm_desktop::agent::Agent>) -> Result<String>
            + Send
            + 'static,
    ) {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.editor = Some(rx);
        let mut agent = self.agent.take();
        let mut draft = self.d.clone();
        let window = self.h as usize;
        self.status(label);
        for id in [NAME, PRICE, SHORT, DESC, AGE, FAMILIES, LIST, SEARCH, CODE] {
            EnableWindow(GetDlgItem(self.h, id), 0);
        }
        std::thread::spawn(move || {
            let outcome = work(&mut draft, &mut agent).map_err(|e| e.to_string());
            let _ = tx.send((draft, agent, outcome));
            PostMessageW(window as HWND, ACTION, 996, 0);
        });
    }
    unsafe fn enable_agent(&mut self, port: u16) -> Result<()> {
        if self.d.managed_path().is_none() {
            return Err("Open a project with managed Verse to enable agent access.".into());
        }
        let path = self.source.as_ref().ok_or("Choose a project")?;
        let window = self.h as usize;
        let agent = utm_desktop::agent::Agent::start(path, port, move || {
            PostMessageW(window as HWND, ACTION, 997, 0);
        })?;
        self.agent = Some(agent);
        self.agent_label();
        Ok(())
    }
    unsafe fn agent_label(&self) {
        if let Some(agent) = self.agent.as_ref() {
            ShowWindow(
                GetDlgItem(self.h, APPROVE),
                if agent.active && self.d.unsynced() {
                    SW_SHOWNA
                } else {
                    SW_HIDE
                },
            );
            let text = format!(
                "{}   /   {}   /   {}",
                if agent.active { "Agent active" } else { "MCP" },
                agent.endpoint,
                agent.revision(&self.d)
            );
            if get(self.h, 15) != text {
                set(self.h, 15, &text);
            }
        }
    }
    unsafe fn status(&self, s: &str) {
        set(self.h, 12, s)
    }
    unsafe fn refresh(&mut self) {
        let h = self.h;
        set(
            h,
            3,
            &format!(
                "{}{}",
                self.d.label,
                if self.d.dirty {
                    "   /   Unsaved draft"
                } else {
                    ""
                }
            ),
        );
        let list = GetDlgItem(h, LIST);
        SendMessageW(list, WM_SETREDRAW, 0, 0);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        self.ids.clear();
        for (id, title) in self.d.rows(&get(h, SEARCH)) {
            SendMessageW(list, LB_ADDSTRING, 0, wide(&title).as_ptr() as isize);
            self.ids.push(id);
        }
        let idx = self
            .ids
            .iter()
            .position(|id| id == &self.d.selection)
            .unwrap_or(0);
        SendMessageW(list, LB_SETCURSEL, idx, 0);
        SendMessageW(list, WM_SETREDRAW, 1, 0);
        InvalidateRect(list, nil(), 1);
        set(
            h,
            5,
            &format!(
                "{} offer{}",
                self.ids.len(),
                if self.ids.len() == 1 { "" } else { "s" }
            ),
        );
        self.select(idx);
    }
    unsafe fn select(&mut self, idx: usize) {
        self.d.selection = self.ids.get(idx).cloned().unwrap_or_default();
        let h = self.h;
        let policy = self
            .d
            .selected()
            .is_some_and(|(r, _)| r.get("itemType").is_some())
            && !self.preview
            && !self.review
            && !self.settings
            && self.flags.is_none();
        ShowWindow(
            GetDlgItem(h, POLICY),
            if policy { SW_SHOWNA } else { SW_HIDE },
        );
        if let Some((r, _)) = self.d.selected() {
            set(h, 6, edit::text(&r["name"]));
            set(
                h,
                7,
                &format!("Verse key    /    {}", edit::text(&r["verseKey"])),
            );
            set(h, NAME, edit::text(&r["name"]));
            set(h, SHORT, edit::text(&r["shortDescription"]));
            set(h, PRICE, &r["priceVBucks"].to_string());
            set(
                h,
                DESC,
                &edit::text(&r["description"])
                    .replace("\r\n", "\n")
                    .replace('\n', "\r\n"),
            );
            set(
                h,
                11,
                &format!("Texture    /    {}", edit::text(&r["iconTexture"])),
            );
        } else {
            set(
                h,
                6,
                if get(h, SEARCH).is_empty() {
                    "Create your first offer"
                } else {
                    "No matching offers"
                },
            );
            for id in [7, NAME, PRICE, SHORT, DESC, 11] {
                set(h, id, "")
            }
        }
    }
    unsafe fn pending(&self) -> bool {
        if self.settings || self.flags.is_some() || self.patch.is_some() {
            return true;
        }
        self.d.selected().is_some_and(|(r, _)| {
            get(self.h, NAME) != edit::text(&r["name"])
                || get(self.h, SHORT) != edit::text(&r["shortDescription"])
                || get(self.h, PRICE) != r["priceVBucks"].to_string()
                || get(self.h, DESC).replace("\r\n", "\n")
                    != edit::text(&r["description"]).replace("\r\n", "\n")
        })
    }
    unsafe fn confirm(&self) -> bool {
        !self.d.dirty && !self.pending()
            || MessageBoxW(
                self.h,
                w!("Discard the unsaved draft? Export a copy first to keep it."),
                w!("Unsaved changes"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            ) == IDYES
    }
    unsafe fn config(&mut self, on: bool) -> Result<()> {
        let h = self.h;
        self.settings = on;
        ShowWindow(GetDlgItem(h, POLICY), SW_HIDE);
        for id in [23, 24, FAMILIES, AGE] {
            ShowWindow(GetDlgItem(h, id), if on { SW_SHOW } else { SW_HIDE });
        }
        layout(h);
        for id in [11, CHECK, MORE, UNDO, SETTINGS] {
            ShowWindow(GetDlgItem(h, id), if on { SW_HIDE } else { SW_SHOW });
        }
        for (id, normal, extra) in [
            (
                8,
                "Display name",
                "Texture expression or /Mount/Folder/Icon.Icon",
            ),
            (9, "Price · V-Bucks", "Max count"),
            (
                13,
                "Short description   /   100 characters",
                "Duration description",
            ),
            (
                10,
                "Description",
                "Purchase restrictions   /   Country codes separated by commas",
            ),
            (PREVIEW, "Verse", "Cancel"),
            (APPLY, "Apply draft", "Save settings"),
        ] {
            set(h, id, if on { extra } else { normal })
        }
        if on {
            let r = self.d.selected().ok_or("Select an offer")?.0;
            let k = if r.get("itemType").is_some() {
                "offerRestrictions"
            } else {
                "restrictions"
            };
            set(h, NAME, edit::text(&r["iconTexture"]));
            set(
                h,
                PRICE,
                &r["maxCount"]
                    .as_u64()
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            );
            EnableWindow(
                GetDlgItem(h, PRICE),
                i32::from(r["itemType"] == "consumable"),
            );
            set(h, SHORT, edit::text(&r["durationDescription"]));
            set(
                h,
                DESC,
                &edit::list(&r[k]["blockedCountryCodes"])
                    .map(edit::text)
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            set(
                h,
                FAMILIES,
                &edit::list(&r[k]["blockedPlatformFamilies"])
                    .map(edit::text)
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            set(
                h,
                AGE,
                &r[k]["minimumPurchaseAge"]
                    .as_u64()
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            );
            SetFocus(GetDlgItem(h, NAME));
        } else {
            EnableWindow(GetDlgItem(h, PRICE), 1);
            self.refresh();
        }
        Ok(())
    }
    unsafe fn showcode(&mut self, on: bool) {
        self.preview = on;
        let policy = !on
            && !self.review
            && self
                .d
                .selected()
                .is_some_and(|(r, _)| r.get("itemType").is_some());
        ShowWindow(
            GetDlgItem(self.h, POLICY),
            if policy { SW_SHOWNA } else { SW_HIDE },
        );
        if !on {
            self.patch = None;
            SendMessageW(GetDlgItem(self.h, CODE), EM_SETREADONLY, 1, 0);
        }
        ShowWindow(
            GetDlgItem(self.h, SAVE_CODE),
            if on { SW_SHOW } else { SW_HIDE },
        );
        set(self.h, SAVE_CODE, "Save Verse…");
        set(self.h, PREVIEW, if on { "Details" } else { "Verse" });
        for id in [
            8, 9, 10, 11, 13, NAME, PRICE, SHORT, DESC, APPLY, UNDO, CHECK, MORE, SETTINGS,
        ] {
            ShowWindow(GetDlgItem(self.h, id), if on { SW_HIDE } else { SW_SHOW });
        }
        ShowWindow(GetDlgItem(self.h, CODE), if on { SW_SHOW } else { SW_HIDE });
        InvalidateRect(self.h, nil(), 1);
    }
    unsafe fn sheet(&mut self, op: utm::Value, fields: utm::Value, title: &str) -> Result<()> {
        self.showcode(true);
        self.patch = Some(op);
        set(self.h, 6, title);
        set(
            self.h,
            7,
            "Edit the values below. Identity fields are locked.",
        );
        set(self.h, SAVE_CODE, "Apply changes");
        set(self.h, PREVIEW, "Cancel");
        SendMessageW(GetDlgItem(self.h, CODE), EM_SETREADONLY, 0, 0);
        set(self.h, CODE, &utm::pretty(&fields)?.replace('\n', "\r\n"));
        SetFocus(GetDlgItem(self.h, CODE));
        self.status("Changes are validated together. Cancel returns to the offer.");
        Ok(())
    }
    unsafe fn display_flags(&mut self, on: bool) {
        let h = self.h;
        for id in [
            8, 9, 13, NAME, SHORT, PRICE, SETTINGS, POLICY, UNDO, MORE, CHECK,
        ] {
            ShowWindow(GetDlgItem(h, id), if on { SW_HIDE } else { SW_SHOWNA });
        }
        for (id, _, _) in POLICIES {
            ShowWindow(GetDlgItem(h, id), if on { SW_SHOWNA } else { SW_HIDE });
        }
        set(
            h,
            10,
            if on {
                "Odds disclosure   /   Shown for paid random items"
            } else {
                "Description"
            },
        );
        set(h, APPLY, if on { "Save flags" } else { "Apply draft" });
        set(h, PREVIEW, if on { "Cancel" } else { "Verse" });
        if on {
            self.flag_labels();
            set(
                h,
                DESC,
                edit::text(&self.flags.as_ref().unwrap()["paidRandomItemOdds"]),
            );
            set(h, 11, "Changes apply to this entitlement.");
            SetFocus(GetDlgItem(h, AREA));
        } else {
            self.flags = None;
            self.refresh();
            SetFocus(GetDlgItem(h, POLICY));
        }
    }
    unsafe fn flag_labels(&self) {
        if let Some(flags) = &self.flags {
            for (id, key, label) in POLICIES {
                set(
                    self.h,
                    id,
                    &format!(
                        "{}   /   {label}",
                        if flags[key] == true { "On" } else { "Off" }
                    ),
                );
            }
        }
    }
    unsafe fn command(&mut self, id: i32) -> Result<()> {
        let h = self.h;
        if self.editor.is_some() {
            if id != 996 {
                if id != 997 {
                    self.status(
                        "Waiting for the editor. Finish this check before editing or closing.",
                    );
                }
                return Ok(());
            }
            let (draft, agent, outcome) = self.editor.take().unwrap().recv()?;
            self.agent = agent;
            let changed = draft.revision != self.d.revision;
            self.d = draft;
            for control in [NAME, PRICE, SHORT, DESC, AGE, FAMILIES, LIST, SEARCH, CODE] {
                EnableWindow(GetDlgItem(h, control), 1);
            }
            if self.settings {
                if changed {
                    self.config(false)?;
                } else {
                    EnableWindow(
                        GetDlgItem(h, PRICE),
                        i32::from(
                            self.d
                                .selected()
                                .is_some_and(|(r, _)| r["itemType"] == "consumable"),
                        ),
                    );
                }
            } else if changed {
                self.refresh();
            }
            if changed {
                set(h, 14, "Workflow   /   Verify before compile");
            }
            PostMessageW(h, ACTION, 997, 0);
            self.status(&outcome?);
            return Ok(());
        }
        if self.review && !matches!(id, THEME | LIST | SEARCH | CHECK | PREVIEW | 999) {
            return Err("This migration review is read-only.".into());
        }
        let id = if HOME.get() && id == NEW { BLANK } else { id };
        if HOME.get() && !matches!(id, BLANK | SAMPLE | OPEN | DISCOVER | THEME | 999) {
            return Ok(());
        }
        if let Some(flags) = self.flags.as_mut() {
            if let Some((_, key, _)) = POLICIES.iter().find(|t| t.0 == id) {
                flags[*key] = utm::json!(flags[*key] != true);
                self.flag_labels();
                return Ok(());
            }
            if id == APPLY {
                flags["paidRandomItemOdds"] = utm::json!(get(h, DESC).replace("\r\n", "\n"));
                if let Err(e) = self.d.apply_details(utm::json!({"flags":flags})) {
                    SetFocus(GetDlgItem(h, DESC));
                    return Err(e);
                }
                self.display_flags(false);
                self.status("Entitlement flags updated.");
                return Ok(());
            }
            if id == PREVIEW {
                self.display_flags(false);
                self.status("Flags unchanged.");
                return Ok(());
            }
        }
        if self.settings && id == PREVIEW {
            self.config(false)?;
            self.status("Settings unchanged.");
            return Ok(());
        }
        if self.settings && id == APPLY {
            let fields = self.d.settings_fields(
                &get(h, NAME),
                &get(h, PRICE),
                &get(h, SHORT),
                &get(h, DESC),
                &get(h, FAMILIES),
                &get(h, AGE),
            )?;
            let source = get(h, NAME);
            if source.starts_with('/') {
                let message=format!("Import this Texture2D into the project through UEFN?\n\n{source}\n\nThe new package stays in Content if you undo the draft. Existing packages will not be replaced.");
                if MessageBoxW(
                    h,
                    wide(&message).as_ptr(),
                    w!("Adopt project texture"),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
                {
                    self.background(
                        "Checking project and importing the selected Texture2D…",
                        move |draft, _| {
                            draft.import_settings(fields, &source)?;
                            Ok("Texture imported. Review the settings and sync the draft.".into())
                        },
                    );
                }
                return Ok(());
            }
            self.d.apply_details(fields)?;
            self.config(false)?;
            self.status("Settings updated.");
            return Ok(());
        }
        if self.patch.is_some() && id == PREVIEW {
            self.showcode(false);
            self.refresh();
            self.status("Changes cancelled.");
            return Ok(());
        }
        if matches!(
            id,
            SEARCH
                | POLICY
                | LIST
                | CHECK
                | PREVIEW
                | EXPORT
                | UNDO
                | MORE
                | NEW
                | TOOLS
                | APPROVE
                | CONNECT
                | SYNC
                | HISTORY
                | BUILD
                | SETTINGS
        ) && self.pending()
        {
            if id == UNDO && !self.settings && self.flags.is_none() && self.patch.is_none() {
                self.refresh();
                self.status("Unapplied changes cleared.");
                return Ok(());
            }
            if id == LIST {
                if let Some(i) = self.ids.iter().position(|id| id == &self.d.selection) {
                    SendMessageW(GetDlgItem(h, LIST), LB_SETCURSEL, i, 0);
                }
            }
            return Err("Apply changes or undo the edits first.".into());
        }
        match id {
            POLICY => {
                let r = self.d.selected().ok_or("Select an entitlement")?.0;
                if !r["flags"].is_object() || self.preview {
                    return Err("Select an entitlement first".into());
                }
                self.flags = Some(r["flags"].clone());
                self.display_flags(true);
                self.status("Review each disclosure. Press Space to toggle a focused flag.");
            }
            SETTINGS => {
                self.d.target()?;
                self.config(true)?;
                self.status("Update offer settings. Save settings to apply, or cancel to return.");
            }
            NEW => {
                let choice = menu(
                    h,
                    NEW,
                    &[
                        "Durable entitlement",
                        "Consumable entitlement",
                        "Alternate for selected entitlement",
                        "Bundle with selected offer",
                    ],
                );
                if choice == 0 {
                    return Ok(());
                }
                self.d
                    .add(["durable", "consumable", "alternate", "bundle"][(choice - 1) as usize])?;
                self.showcode(false);
                set(h, SEARCH, "");
                self.refresh();
                SetFocus(GetDlgItem(h, NAME));
                SendMessageW(GetDlgItem(h, NAME), EM_SETSEL, 0, -1);
                self.status("Created in draft. Review the name, texture and price before export.");
            }
            MORE => {
                let shown = self.d.reference().is_ok_and(|v| {
                    edit::list(&self.d.data["storefrontMembership"]["allOffers"]).any(|e| e == &v)
                });
                let visibility = if shown {
                    "Hide from All Offers"
                } else {
                    "Show in All Offers"
                };
                let choice = menu(
                    h,
                    MORE,
                    &[
                        "Offer configuration…",
                        visibility,
                        "Remove and retire Verse key…",
                        "Bundle membership…",
                        "Storefront membership…",
                        "Runtime and bindings…",
                        "Edit storefront…",
                        "Remove storefront…",
                    ],
                );
                match choice {
                    1 => {
                        let op = self.d.target()?;
                        let mut v = self.d.selected().ok_or("Select an offer")?.0.clone();
                        let fields = v.as_object_mut().ok_or("Invalid offer")?;
                        for k in [
                            "id",
                            "verseKey",
                            "publicIdentity",
                            "alternateOffers",
                            "iconImageData",
                        ] {
                            fields.remove(k);
                        }
                        let rules = if op["group"] == "entitlements" {
                            "offerRestrictions"
                        } else {
                            "restrictions"
                        };
                        for k in ["durationDescription", "dynamicOffer", rules] {
                            fields.entry(k).or_insert(utm::Value::Null);
                        }
                        return self.sheet(op, v, "Offer configuration");
                    }
                    2 => {
                        self.d.membership()?;
                        self.status(if shown {
                            "Removed from All Offers."
                        } else {
                            "Added to All Offers."
                        });
                    }
                    3 => {
                        let message=w!("Remove this offer and retire its Verse key? Referenced offers must be unlinked first.");
                        if MessageBoxW(h, message, w!("Remove offer"), MB_YESNO | MB_DEFBUTTON2)
                            == IDYES
                        {
                            self.d.remove()?;
                            self.status("Offer removed. Undo restores its identity.");
                        }
                    }
                    4 | 5 => {
                        let group = if choice == 4 { "bundles" } else { "focused" };
                        let options = self.d.group_actions(group)?;
                        if options.is_empty() {
                            return Err("Create a bundle from an offer first.".into());
                        }
                        let labels: Vec<String> =
                            options.iter().map(|o| o.0.replace('&', "&&")).collect();
                        let i = menu(
                            h,
                            MORE,
                            &labels.iter().map(String::as_str).collect::<Vec<_>>(),
                        );
                        if i <= 0 {
                            return Ok(());
                        }
                        let (_, key, action) = &options[i as usize - 1];
                        self.d.group_change(group, key, action)?;
                        self.status(
                            "Membership updated. Use Undo to restore the previous arrangement.",
                        );
                    }
                    6 => {
                        let op = self.d.target()?;
                        let r = self.d.selected().ok_or("Select an offer")?.0;
                        let mut choices = vec![("Runtime price", "dynamicOffer")];
                        if op["group"] == "entitlements" {
                            choices.extend([
                                ("Purchase button", "generateButtonBinding"),
                                ("Purchase trigger", "generateTriggerBinding"),
                                ("Success trigger", "generateSuccessTriggerBinding"),
                            ]);
                            if r["itemType"] == "durable" {
                                choices.push((
                                    "Ownership confirmed trigger",
                                    "generateOwnershipConfirmedTriggerBinding",
                                ))
                            }
                            if r["itemType"] == "consumable" {
                                choices.push(("Auto consume", "autoConsume"))
                            }
                        }
                        let state = |k: &str| match k {
                            "dynamicOffer" => r[k]["priceBehavior"] == "runtime",
                            "autoConsume" => r[k] == true,
                            _ => r["triggers"][k] == true,
                        };
                        let labels: Vec<String> = choices
                            .iter()
                            .map(|(name, k)| {
                                let verb = if state(k) { "Disable" } else { "Enable" };
                                format!("{verb}   {name}")
                            })
                            .collect();
                        let i = menu(
                            h,
                            MORE,
                            &labels.iter().map(String::as_str).collect::<Vec<_>>(),
                        );
                        if i <= 0 {
                            return Ok(());
                        }
                        let k = choices[i as usize - 1].1;
                        let on = !state(k);
                        let fields = match k {
                            "dynamicOffer" if on => {
                                utm::json!({"dynamicOffer":{"priceBehavior":"runtime"}})
                            }
                            "dynamicOffer" => utm::json!({"dynamicOffer":null}),
                            "autoConsume" => utm::json!({"autoConsume":on}),
                            _ => {
                                let mut t = r["triggers"].clone();
                                if !t.is_null() && !t.is_object() {
                                    return Err("Malformed trigger bindings".into());
                                }
                                t[k] = utm::json!(on);
                                utm::json!({"triggers":t})
                            }
                        };
                        self.d.apply_details(fields)?;
                        self.status("Runtime setting updated. Inspect Verse before compiling.");
                    }
                    7 | 8 => {
                        let rows = &self.d.data["storefrontMembership"]["focused"];
                        let labels: Vec<_> = edit::list(rows)
                            .map(|r| edit::text(&r["name"]).replace('&', "&&"))
                            .collect();
                        if labels.is_empty() {
                            return Err(
                                "Use Storefront membership to create a storefront first.".into()
                            );
                        }
                        let index = menu(
                            h,
                            MORE,
                            &labels.iter().map(String::as_str).collect::<Vec<_>>(),
                        );
                        if index <= 0 {
                            return Ok(());
                        }
                        let row = &rows[index as usize - 1];
                        if choice == 7 {
                            let op = utm::json!({"op":"update","group":"focused","id":row["id"]});
                            let fields = utm::json!({"name":row["name"],"entries":row["entries"],"generateTriggerBinding":row["generateTriggerBinding"]==true});
                            return self.sheet(op, fields, "Storefront configuration");
                        }
                        let msg = format!(
                            "Remove {} and retire its Verse key? The underlying offers remain.",
                            edit::text(&row["name"])
                        );
                        if MessageBoxW(
                            h,
                            wide(&msg).as_ptr(),
                            w!("Remove storefront"),
                            MB_YESNO | MB_DEFBUTTON2,
                        ) == IDYES
                        {
                            self.d.transact(
                                utm::json!([{"op":"delete","group":"focused","id":row["id"]}]),
                            )?;
                            self.status("Storefront removed. Undo restores its identity.");
                        }
                    }
                    _ => return Ok(()),
                }
                self.showcode(false);
                self.refresh();
            }
            APPROVE => {
                if self.task.is_some() || self.preview {
                    return Err("Finish the current action first.".into());
                }
                let dir =
                    PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("No recovery folder")?)
                        .join("UTM5-preview")
                        .join("Recovery")
                        .join(
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)?
                                .as_millis()
                                .to_string(),
                        );
                let agent = self.agent.as_mut().ok_or("No active agent")?;
                let detail=format!("Allow the active agent to save exactly revision {} once in the next 25 seconds?\n\n{}\n\nBackup location\n{}",agent.revision(&self.d),self.d.managed_path().ok_or("No managed file")?.display(),dir.display());
                if MessageBoxW(
                    h,
                    wide(&detail).as_ptr(),
                    w!("Approve agent save"),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
                {
                    agent.approve_save(&self.d, dir)?;
                    self.status("Approved one save of this revision for 25 seconds.");
                }
            }
            SYNC | HISTORY => {
                if self.task.is_some() {
                    return Err("Wait for the current Workflow request".into());
                }
                let source = self
                    .d
                    .managed_path()
                    .ok_or("Open a UEFN project or a managed Verse source first.")?;
                if id == SYNC {
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_millis();
                    let recovery = PathBuf::from(
                        std::env::var_os("LOCALAPPDATA").ok_or("No local recovery location")?,
                    )
                    .join("UTM5-preview")
                    .join("Recovery");
                    let dir = recovery.join(stamp.to_string());
                    let message = if self.d.first_source() {
                        format!("Create the first managed Verse file here?\n\n{}\n\nKeep the recovery record in {} to undo creation.",source.display(),dir.display())
                    } else {
                        format!("Replace the saved managed Verse file with the validated draft?\n\n{}\n\nOriginal source and operations will be retained in\n{}\n\nCompile separately after syncing.",source.display(),dir.display())
                    };
                    if MessageBoxW(
                        h,
                        wide(&message).as_ptr(),
                        w!("Sync reviewed changes"),
                        MB_YESNO | MB_DEFBUTTON2,
                    ) != IDYES
                    {
                        return Ok(());
                    }
                    std::fs::create_dir_all(&recovery)?;
                    if self.d.first_source() && !edit::rows(&self.d.data).is_empty() {
                        self.background(
                            "Checking textures in UEFN before creating managed Verse…",
                            move |draft, _| {
                                draft.sync_to(&dir)?;
                                Ok(format!(
                                    "Created managed Verse. Recovery copy in {}",
                                    dir.display()
                                ))
                            },
                        );
                        return Ok(());
                    }
                    self.d.sync_to(&dir)?;
                    self.status(&format!(
                        "Saved. Recovery copy in {}. Compile to check Verse.",
                        dir.display()
                    ));
                } else {
                    let Some(file) = choose(h, false, false) else {
                        return Ok(());
                    };
                    if file
                        .file_name()
                        .is_none_or(|name| name != "operations.json")
                    {
                        return Err("Select operations.json from the recovery directory.".into());
                    }
                    if MessageBoxW(h,wide(&format!("Restore {} and discard the current draft? The saved source must match this recovery record.",source.display())).as_ptr(),w!("Restore backup"),MB_YESNO|MB_DEFBUTTON2)!=IDYES{return Ok(())}
                    self.d
                        .restore_from(file.parent().ok_or("No recovery directory")?)?;
                    self.status(if self.d.first_source() {
                        "Initial creation undone. Generated bytes retained in recovery."
                    } else {
                        "Restored original Verse. Compile to verify."
                    });
                }
                self.showcode(false);
                self.refresh();
            }
            TOOLS | CONNECT | BUILD => {
                let choice = if id == CONNECT {
                    7
                } else if id == BUILD {
                    8
                } else {
                    menu(
                        h,
                        TOOLS,
                        &[
                            "Reload source",
                            "All Offers ordering…",
                            "Read editor log…",
                            "Inspect Workflow response…",
                            "Agent configuration",
                            "Toggle storefront button binding",
                            "Check UEFN Workflow",
                            "Compile saved project…",
                        ],
                    )
                };
                match choice {
                    1 if self.agent.is_some() => {
                        return Err(
                            "Restart with the project to reload while agent access is enabled."
                                .into(),
                        )
                    }
                    1 => {
                        if self.confirm() {
                            self.d =
                                Draft::open(self.source.as_ref().ok_or("Open a project first")?)?;
                            self.showcode(false);
                            self.refresh();
                            self.status("Source reloaded.")
                        }
                    }
                    2 => {
                        return self.sheet(
                            utm::json!({"op":"set","group":"allOffers"}),
                            self.d.data["storefrontMembership"]["allOffers"].clone(),
                            "All Offers",
                        )
                    }
                    3 => {
                        if let Some(path) = choose(h, false, false) {
                            let v = utm::host::lifecycle(&path)?;
                            self.status(&v.to_string());
                        }
                    }
                    4 => {
                        if let Some(path) = choose(h, false, false) {
                            let v = utm::workflow::report(&utm::catalog::read(&path)?)?;
                            self.status(&v.to_string());
                        }
                    }
                    5 => {
                        if self.agent.is_none() {
                            if MessageBoxW(h,w!("Allow local MCP clients to read this project and edit the shared draft until this window closes? Agent writes require preflight and an active activity. Saving requires separate review."),w!("Enable local agent access"),MB_YESNO|MB_DEFBUTTON2)!=IDYES{return Ok(())}
                            self.enable_agent(8001)?;
                        }
                        let config = utm::json!({"mcpServers":{"utm-mcp":{"type":"http","url":self.agent.as_ref().unwrap().endpoint}}});
                        MessageBoxW(h,wide(&format!("Project access enabled until this window closes. Use Ctrl+C to copy this dialog.\n\n{config}")).as_ptr(),w!("Agent integration"),MB_OK);
                    }
                    7 | 8 if self.task.is_some() => {
                        return Err("A Workflow check is already running".into())
                    }
                    action @ (7 | 8) => {
                        let path = self
                            .source
                            .clone()
                            .ok_or("Open a project descriptor first")?;
                        if !path
                            .extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("uefnproject"))
                        {
                            return Err("Use Open project to select a .uefnproject file".into());
                        }
                        let build = action == 8;
                        if build && MessageBoxW(h,w!("Compile the saved project in UEFN? This does not sync or compile any unsaved offers in this workspace."),w!("Compile saved Verse"),MB_YESNO|MB_DEFBUTTON2)!=IDYES{return Ok(())}
                        let (send, receive) = std::sync::mpsc::channel();
                        let window = h as usize;
                        std::thread::spawn(move || {
                            let report = match utm::native::windows_workflow(&path, build) {
                                Ok(r) if build => {
                                    let errors = r["errors"].as_u64().unwrap_or_default();
                                    let hint = edit::list(&r["diagnostics"])
                                        .find(|x| {
                                            edit::text(&x["severity"])
                                                .to_ascii_lowercase()
                                                .contains("error")
                                        })
                                        .map(|x| edit::text(&x["message"]))
                                        .unwrap_or_else(|| edit::text(&r["next"]));
                                    (
                                        if errors == 0 {
                                            "●   Last build passed"
                                        } else {
                                            "●   Build needs attention"
                                        }
                                        .to_string(),
                                        format!(
                                            "{} errors, {} warnings. {}",
                                            errors, r["warnings"], hint
                                        ),
                                    )
                                }
                                Ok(r) => (
                                    format!("●   Workflow verified   /   PID {}", r["pid"]),
                                    "Editor and project matched. Compile checks the saved source."
                                        .to_string(),
                                ),
                                Err(e) => ("●   Editor unavailable".into(), e.to_string()),
                            };
                            let _ = send.send(report);
                            PostMessageW(window as HWND, ACTION, 998, 0);
                        });
                        self.task = Some(receive);
                        set(h, 14, "●   Checking UEFN…");
                        self.status("Checking the active UEFN project and Workflow listener…");
                    }
                    6 => {
                        self.d.toggle_binding()?;
                        self.refresh();
                        self.showcode(false);
                        self.status(if self.d.store_binding {
                            "Storefront binding enabled in this draft."
                        } else {
                            "Storefront binding disabled in this draft."
                        })
                    }
                    _ => (),
                }
            }
            SAVE_CODE => {
                if let Some(mut op) = self.patch.clone() {
                    op["value"] = utm::parse_fields(&get(h, CODE))?;
                    self.d.transact(utm::json!([op]))?;
                    self.showcode(false);
                    self.refresh();
                    self.status("Configuration applied.");
                } else if let Some(path) = choose(h, true, true) {
                    use std::io::Write;
                    if !path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("verse"))
                    {
                        return Err("Choose a new .verse filename".into());
                    }
                    if path
                        .parent()
                        .ok_or("Choose a directory")?
                        .canonicalize()?
                        .ancestors()
                        .any(|p| {
                            p.file_name()
                                .is_some_and(|f| f.eq_ignore_ascii_case("Content"))
                        })
                    {
                        return Err(
                            "Export outside Content. Use Sync draft for managed project changes."
                                .into(),
                        );
                    }
                    let result = utm::verse::generate(&self.d.data, self.d.store_binding)?;
                    let mut f = std::fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(path)?;
                    f.write_all(edit::text(&result["verse"]).as_bytes())?;
                    f.sync_all()?;
                    self.status("New Verse source exported. Compile in UEFN before use.");
                }
            }
            997 => {
                let pending = self.pending() || self.preview || self.task.is_some();
                let old = self.d.revision;
                if let Some(agent) = self.agent.as_mut() {
                    if let Some(job) = agent.take_editor_job(&mut self.d, pending) {
                        self.background(
                            "Processing the agent request and checking the project…",
                            move |d, agent| {
                                let revision = d.revision;
                                agent
                                    .as_mut()
                                    .ok_or("Agent disconnected")?
                                    .complete(job, d, false);
                                Ok(if d.revision == revision {
                                    "Agent request finished. Draft unchanged."
                                } else if d.unsynced() {
                                    "Agent updated the shared draft. Review before syncing."
                                } else {
                                    "Agent saved the reviewed revision. Backup retained."
                                }
                                .into())
                            },
                        );
                        return Ok(());
                    }
                    if agent.active {
                        SetTimer(h, 44, 1000, None);
                    } else {
                        KillTimer(h, 44);
                    }
                }
                if old != self.d.revision {
                    self.refresh();
                    self.status(if self.d.unsynced() {
                        "Agent updated the shared draft. Review before syncing."
                    } else {
                        "Agent saved the reviewed revision. Backup retained."
                    });
                }
                self.agent_label();
            }
            998 => {
                if let Some(task) = self.task.take() {
                    if let Ok((state, report)) = task.try_recv() {
                        set(h, 14, &state);
                        self.status(&report)
                    }
                }
            }
            999 => {
                if self.confirm() {
                    DestroyWindow(h);
                }
            }
            THEME if CONTRAST.get() => self.status("Windows contrast colors are active."),
            THEME => {
                DARK.set(!DARK.get());
                let dark = DARK.get() as i32;
                DwmSetWindowAttribute(h, 20, (&dark as *const i32).cast(), 4);
                set(h, THEME, if DARK.get() { "Light" } else { "Dark" });
                RedrawWindow(
                    h,
                    nil(),
                    nil(),
                    RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
                );
            }
            OPEN | SAMPLE | BLANK | DISCOVER if self.agent.is_some() => {
                return Err(
                    "Agent access is bound to this project. Reopen the app to switch.".into(),
                )
            }
            OPEN | SAMPLE | BLANK | DISCOVER if self.task.is_some() => {
                return Err("Wait for the active Workflow request".into())
            }
            OPEN | SAMPLE | BLANK | DISCOVER => {
                if !self.confirm() {
                    return Ok(());
                }
                let draft = if id == BLANK {
                    self.source = None;
                    Draft::empty("Untitled catalog".into())
                } else if id == SAMPLE {
                    self.source = None;
                    Draft::sample()
                } else if id == DISCOVER {
                    let log = PathBuf::from(
                        std::env::var_os("LOCALAPPDATA").ok_or("Choose Open project instead.")?,
                    )
                    .join(r"UnrealEditorFortnite\Saved\Logs\UnrealEditorFortnite.log");
                    let report = utm::host::lifecycle(&log).map_err(|_| {
                        "No readable UEFN log. Choose Open project to browse instead."
                    })?;
                    if report["state"] != "opened" {
                        return Err("No open project in the latest UEFN log. Choose Open project to browse.".into());
                    }
                    let path = PathBuf::from(edit::text(&report["project"]));
                    if !matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
                        || !path.is_absolute()
                        || path
                            .components()
                            .any(|c| matches!(c, std::path::Component::ParentDir))
                    {
                        return Err("Choose the descriptor manually with Open project.".into());
                    }
                    let message=format!("Open the project last reported by UEFN?\n\n{}\n\nThe log can be out of date. Check the editor separately before compiling.",path.display());
                    if MessageBoxW(
                        h,
                        wide(&message).as_ptr(),
                        w!("Open detected project"),
                        MB_YESNO | MB_DEFBUTTON2,
                    ) != IDYES
                    {
                        return Ok(());
                    }
                    let draft = Draft::open(&path)?;
                    self.source = Some(path);
                    draft
                } else if let Some(path) = choose(h, false, false) {
                    let draft = Draft::open(&path)?;
                    self.source = Some(path);
                    draft
                } else {
                    return Ok(());
                };
                if self.flags.is_some() {
                    self.display_flags(false);
                }
                if self.settings {
                    self.config(false)?;
                }
                set(h, 14, "●   No editor checked");
                self.d = draft;
                if HOME.get() {
                    welcome(h, false);
                }
                self.showcode(false);
                set(h, SEARCH, "");
                self.refresh();
                self.status("Catalog opened. Export a copy to keep your changes.");
            }
            EXPORT => {
                if let Some(path) = choose(h, true, false) {
                    self.d.export(&path)?;
                    self.d.dirty = self.d.unsynced();
                    self.refresh();
                    self.status("Catalog exported. Original files are unchanged.");
                }
            }
            SEARCH => self.refresh(),
            LIST => self.select(SendMessageW(GetDlgItem(h, LIST), LB_GETCURSEL, 0, 0) as usize),
            APPLY => {
                self.d.apply(
                    &get(h, NAME),
                    &get(h, PRICE),
                    &get(h, SHORT),
                    &get(h, DESC).replace("\r\n", "\n"),
                )?;
                self.refresh();
                self.status("Draft updated. Export a copy to keep these changes.");
            }
            UNDO => {
                if self.d.revert()? {
                    self.refresh();
                    self.status("Last change undone.")
                } else {
                    self.status("No changes to undo.")
                }
            }
            CHECK => {
                let report = edit::validate(&self.d.data);
                let detail = utm_desktop::report::summary(&report);
                if detail.is_empty() {
                    self.status(
                        "Catalog checks passed. Editor assets and compilation are unverified.",
                    )
                } else {
                    MessageBoxW(
                        h,
                        wide(&detail.replace('\n', "\r\n")).as_ptr(),
                        w!("Catalog issues"),
                        MB_OK | MB_ICONWARNING,
                    );
                }
            }
            PREVIEW => {
                if !self.preview {
                    let code = self.d.preview()?;
                    set(h, CODE, &code.replace('\n', "\r\n"));
                    self.status("Generated Verse   /   Not compiled")
                } else {
                    self.status("Editing the offline catalog.")
                }
                self.showcode(!self.preview);
            }
            _ => (),
        }
        Ok(())
    }
}
pub unsafe fn run() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    system_colors();
    DPI.set(GetDpiForSystem() as i32);
    let instance = GetModuleHandleW(nil());
    let mut class: WNDCLASSW = std::mem::zeroed();
    class.hInstance = instance;
    class.lpszClassName = w!("UtmDraftWindow");
    class.lpfnWndProc = Some(proc);
    class.hCursor = LoadCursorW(nil(), IDC_ARROW);
    RegisterClassW(&class);
    let h = CreateWindowExW(
        0,
        class.lpszClassName,
        w!("UEFN Transaction Manager  /  Catalog studio"),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        px(1140),
        px(818),
        nil(),
        nil(),
        instance,
        nil(),
    );
    if h.is_null() {
        return;
    }
    DPI.set(GetDpiForWindow(h) as i32);
    create(h);
    let dark = 1i32;
    DwmSetWindowAttribute(h, 20, (&dark as *const i32).cast(), 4);
    let mut app = App {
        editor: None,
        h,
        d: Draft::empty("Untitled catalog".into()),
        agent: None,
        ids: vec![],
        task: None,
        review: std::env::args_os().nth(2).as_deref()
            == Some(std::ffi::OsStr::new("--review-handoff")),
        flags: None,
        settings: false,
        preview: false,
        patch: None,
        source: None,
    };
    app.status(
        "Sample island   /   Open a project, catalog or managed Verse file to start editing.",
    );
    let show_home = std::env::args_os().nth(1).is_none();
    if let Some(path) = std::env::args_os().nth(1) {
        let resume =
            std::env::args_os().nth(2).as_deref() == Some(std::ffi::OsStr::new("--resume-handoff"));
        let opened = if resume {
            let Some(snapshot) = std::env::args_os().nth(3) else {
                return;
            };
            let Ok(pin) = std::env::var("UTM_REVIEWED_SNAPSHOT") else {
                return;
            };
            Draft::resume(&PathBuf::from(&path), &PathBuf::from(snapshot), &pin)
        } else {
            Draft::open(&PathBuf::from(&path))
        };
        match opened {
            Ok(d) => {
                app.source = Some(path.into());
                app.d = d;
                if resume {
                    set(h, 14, "Migrated project   /   Backup retained");
                    app.status(&format!("Reviewed project opened   /   {} preference groups   /   Original retained.",app.d.preferences.as_object().map_or(0,|o|o.len())));
                } else if app.d.preferences.is_object() {
                    set(h, 14, "Migration review   /   Original preserved");
                    app.status(&format!("Snapshot reopened   /   {} preference groups   /   {} retired keys   /   Review Verse before accepting.",app.d.preferences.as_object().unwrap().len(), edit::list(&app.d.data["retiredVerseKeys"]).count()));
                } else {
                    app.status("Catalog opened offline.")
                }
            }
            Err(_) if resume => {
                DestroyWindow(h);
                return;
            }
            Err(e) => app.status(&format!(
                "Showing empty catalog. Could not open source: {e}"
            )),
        }
    }
    app.refresh();
    if show_home {
        welcome(h, true);
        app.status("Ctrl+O   Open project          Ctrl+N   New catalog          F1   Shortcuts");
    }
    if std::env::args_os().nth(2).as_deref() == Some(std::ffi::OsStr::new("--agent-port")) {
        if let Some(port) = std::env::args_os()
            .nth(3)
            .and_then(|p| p.to_str()?.parse::<u16>().ok())
        {
            if let Err(e) = app.enable_agent(port) {
                app.status(&format!("Agent access unavailable   /   {e}"))
            }
        } else {
            app.status("Agent access requires a numeric port.");
        }
    }
    if app.review {
        for id in [
            NEW, OPEN, TOOLS, SAMPLE, EXPORT, CONNECT, SYNC, HISTORY, BUILD, APPLY, UNDO, MORE,
            SETTINGS,
        ] {
            ShowWindow(GetDlgItem(h, id), SW_HIDE);
        }
        for id in [NAME, PRICE, SHORT, DESC] {
            SendMessageW(GetDlgItem(h, id), EM_SETREADONLY, 1, 0);
        }
        set(
            h,
            15,
            "Read only   /   Inspect Verse, then close this window to return.",
        );
        set(h, PREVIEW, "Verse");
        if !app.d.preferences.is_object() {
            DestroyWindow(h);
            return;
        }
    }
    ShowWindow(h, SW_SHOW);
    UpdateWindow(h);
    if std::env::args_os().nth(2).as_deref() == Some(std::ffi::OsStr::new("--resume-handoff")) {
        use std::io::Write;
        let Some(challenge) = std::env::var("UTM_HANDOFF_NONCE")
            .ok()
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        else {
            return;
        };
        let mut output = std::io::stdout().lock();
        if writeln!(
            output,
            "{}",
            utm::json!({"pid":std::process::id(),"challenge":challenge,"loaded":true})
        )
        .and_then(|_| output.flush())
        .is_err()
        {
            return;
        }
    }
    let mut reported = false;
    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, nil(), 0, 0) > 0 {
        if msg.message == ACTION && msg.hwnd == h {
            let command = app.command(msg.wParam as i32);
            if app.review && command.is_ok() && msg.wParam == PREVIEW as usize {
                for id in [APPLY, UNDO, MORE, SETTINGS, SAVE_CODE] {
                    ShowWindow(GetDlgItem(h, id), SW_HIDE);
                }
                if app.preview && !reported {
                    use std::io::Write;
                    let reply = (|| -> Result<()> {
                        let proof = app.d.review_proof(&std::env::var("UTM_HANDOFF_NONCE")?)?;
                        let mut pipe = std::io::stdout().lock();
                        writeln!(pipe, "{proof}")?;
                        pipe.flush()?;
                        Ok(())
                    })();
                    if reply.is_err() {
                        app.status("Could not verify the handoff. Keep using the previous client.");
                    }
                    reported = true;
                }
            }
            app.agent_label();
            if let Err(e) = command {
                let raw = e.to_string();
                let hint = match raw.as_str() {
                    "EDITOR_PROJECT_MISMATCH" => "Choose a texture from the open project.",
                    "MISSING_EDITOR_ASSET" => "Check the asset path in the UEFN Content Browser.",
                    "EXPECTED_TEXTURE2D" => "Choose a Texture2D asset in the open project.",
                    "INVALID_TEXTURE_PATH" => "Copy a project object path ending in /Name.Name.",
                    "TARGET_EXISTS" => {
                        "This icon already exists. Use its Verse expression to keep it."
                    }
                    "RGBA_PNG_REQUIRED" => "Export did not preserve alpha. Choose an RGBA texture.",
                    _ => "",
                };
                if !hint.is_empty() {
                    if app.settings {
                        SetFocus(GetDlgItem(h, NAME));
                    }
                    app.status(&format!("{hint}   /   {raw}"))
                } else {
                    app.status(&format!("Check draft   /   {e}"))
                }
            }
        } else if msg.message == WM_KEYDOWN
            && msg.wParam == VK_ESCAPE as usize
            && !HOME.get()
            && app.editor.is_none()
        {
            if app.settings || app.flags.is_some() || app.preview {
                PostMessageW(h, ACTION, PREVIEW as usize, 0);
            } else if GetFocus() == GetDlgItem(h, SEARCH) {
                set(h, SEARCH, "");
            }
        } else if msg.message == WM_KEYDOWN
            && msg.wParam == VK_F1 as usize
            && msg.lParam & (1 << 30) == 0
        {
            MessageBoxW(h,w!("Ctrl+O    Open a project or catalog\nCtrl+N    Create a catalog or offer\nCtrl+F    Find by name or Verse key\nCtrl+Enter    Apply edits\nEscape    Leave a detail sheet or clear search\nCtrl+S    Export a new copy\nF7    Compile saved Verse after confirmation\n\nSync draft writes to the project with a backup. Export does not sync."),w!("Keyboard shortcuts"),MB_OK);
        } else if msg.message == WM_KEYDOWN
            && msg.wParam == VK_F7 as usize
            && msg.lParam & (1 << 30) == 0
        {
            PostMessageW(h, ACTION, BUILD as usize, 0);
        } else if msg.message == WM_KEYDOWN
            && GetKeyState(VK_CONTROL as i32) < 0
            && matches!(msg.wParam, 70 | 79 | 83 | 78 | 13)
        {
            if msg.wParam == 70 && !HOME.get() {
                SetFocus(GetDlgItem(h, SEARCH));
            } else {
                PostMessageW(
                    h,
                    ACTION,
                    match msg.wParam {
                        79 => OPEN,
                        78 => NEW,
                        13 if app.patch.is_some() => SAVE_CODE,
                        13 if !app.preview => APPLY,
                        13 => PREVIEW,
                        _ => EXPORT,
                    } as usize,
                    0,
                );
            }
        } else if IsDialogMessageW(h, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    for f in FONTS.get() {
        DeleteObject(f);
    }
}
