//! 键码与修饰掩码（后端无关）。
//!
//! 值取自 X11 `keysymdef.h` 与 rime 的修饰位定义，libxime 与 librime 通用，
//! 所以放在这一层，不让调用方去依赖某个具体后端。

pub type KeyCode = u32;
pub type Modifier = u32;

pub const XK_BACK_SPACE: KeyCode = 65288;
pub const XK_TAB: KeyCode = 65289;
pub const XK_RETURN: KeyCode = 65293;
pub const XK_ESCAPE: KeyCode = 65307;
pub const XK_DELETE: KeyCode = 65535;
pub const XK_SPACE: KeyCode = 32;
pub const XK_LEFT: KeyCode = 65361;
pub const XK_UP: KeyCode = 65362;
pub const XK_RIGHT: KeyCode = 65363;
pub const XK_DOWN: KeyCode = 65364;
pub const XK_PRIOR: KeyCode = 65365;
pub const XK_NEXT: KeyCode = 65366;
pub const XK_HOME: KeyCode = 65360;
pub const XK_END: KeyCode = 65367;

pub const XK_SHIFT_L: KeyCode = 65505;
pub const XK_SHIFT_R: KeyCode = 65506;

pub const XK_A: KeyCode = 97;
pub const XK_B: KeyCode = 98;
pub const XK_C: KeyCode = 99;
pub const XK_D: KeyCode = 100;
pub const XK_E: KeyCode = 101;
pub const XK_F: KeyCode = 102;
pub const XK_G: KeyCode = 103;
pub const XK_H: KeyCode = 104;
pub const XK_I: KeyCode = 105;
pub const XK_J: KeyCode = 106;
pub const XK_K: KeyCode = 107;
pub const XK_L: KeyCode = 108;
pub const XK_M: KeyCode = 109;
pub const XK_N: KeyCode = 110;
pub const XK_O: KeyCode = 111;
pub const XK_P: KeyCode = 112;
pub const XK_Q: KeyCode = 113;
pub const XK_R: KeyCode = 114;
pub const XK_S: KeyCode = 115;
pub const XK_T: KeyCode = 116;
pub const XK_U: KeyCode = 117;
pub const XK_V: KeyCode = 118;
pub const XK_W: KeyCode = 119;
pub const XK_X: KeyCode = 120;
pub const XK_Y: KeyCode = 121;
pub const XK_Z: KeyCode = 122;

pub const XK_0: KeyCode = 48;
pub const XK_1: KeyCode = 49;
pub const XK_2: KeyCode = 50;
pub const XK_3: KeyCode = 51;
pub const XK_4: KeyCode = 52;
pub const XK_5: KeyCode = 53;
pub const XK_6: KeyCode = 54;
pub const XK_7: KeyCode = 55;
pub const XK_8: KeyCode = 56;
pub const XK_9: KeyCode = 57;

pub const K_SHIFT_MASK: Modifier = 1;
pub const K_LOCK_MASK: Modifier = 2;
pub const K_CONTROL_MASK: Modifier = 4;
pub const K_ALT_MASK: Modifier = 8;
pub const K_RELEASE_MASK: Modifier = 1073741824;

pub const VK_PRIOR: u16 = 0x21;
pub const VK_NEXT: u16 = 0x22;
pub const VK_END: u16 = 0x23;
pub const VK_HOME: u16 = 0x24;
pub const VK_LEFT: u16 = 0x25;
pub const VK_UP: u16 = 0x26;
pub const VK_RIGHT: u16 = 0x27;
pub const VK_DOWN: u16 = 0x28;
pub const VK_RETURN: u16 = 0x0D;
pub const VK_BACK: u16 = 0x08;
pub const VK_TAB: u16 = 0x09;
pub const VK_ESCAPE: u16 = 0x1B;
pub const VK_SPACE: u16 = 0x20;
pub const VK_DELETE: u16 = 0x2E;
pub const VK_CAPITAL: u16 = 0x14;
pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;
pub const VK_OEM_1: u16 = 0xBA;
pub const VK_OEM_7: u16 = 0xDE;
pub const VK_OEM_4: u16 = 0xDB;
pub const VK_OEM_6: u16 = 0xDD;
pub const VK_OEM_COMMA: u16 = 0xBC;
pub const VK_OEM_PERIOD: u16 = 0xBE;
pub const VK_OEM_MINUS: u16 = 0xBD;
pub const VK_OEM_PLUS: u16 = 0xBB;
pub const VK_OEM_2: u16 = 0xBF;
pub const VK_OEM_5: u16 = 0xDC;
pub const VK_OEM_3: u16 = 0xC0;

// 小键盘：VK_NUMPAD0..9 是 0x60..=0x69，和 ASCII 小写字母区间**数值重叠**。
pub const VK_NUMPAD0: u16 = 0x60;
pub const VK_NUMPAD9: u16 = 0x69;
pub const VK_MULTIPLY: u16 = 0x6A;
pub const VK_ADD: u16 = 0x6B;
pub const VK_SUBTRACT: u16 = 0x6D;
pub const VK_DECIMAL: u16 = 0x6E;
pub const VK_DIVIDE: u16 = 0x6F;

// X11 小键盘 keysym（rime 的 key_binder 用 `KP_0`/`KP_Divide` 这些名字）。
pub const XK_KP_0: i32 = 0xFFB0;
pub const XK_KP_DECIMAL: i32 = 0xFFAE;
pub const XK_KP_DIVIDE: i32 = 0xFFAF;
pub const XK_KP_MULTIPLY: i32 = 0xFFAA;
pub const XK_KP_ADD: i32 = 0xFFAB;
pub const XK_KP_SUBTRACT: i32 = 0xFFAD;

pub const XK_SEMICOLON: i32 = 0x3B;
pub const XK_APOSTROPHE: i32 = 0x27;
pub const XK_BRACKETLEFT: i32 = 0x5B;
pub const XK_BRACKETRIGHT: i32 = 0x5D;
pub const XK_COMMA: i32 = 0x2C;
pub const XK_PERIOD: i32 = 0x2E;
pub const XK_MINUS: i32 = 0x2D;
pub const XK_EQUAL: i32 = 0x3D;
pub const XK_SLASH: i32 = 0x2F;
pub const XK_BACKSLASH: i32 = 0x5C;
pub const XK_GRAVE: i32 = 0x60;
pub const XK_CAPS_LOCK: i32 = 65509;

// 0x61..=0x7A 这段**不是**字母：字母的 VK 是 0x41..=0x5A（大写区），
// 0x60..=0x69 是小键盘 0..9。之前把 0x61..=0x7A 当字母放在前面，导致
// 小键盘 1 → 'a'、小键盘 /（0x6F，未覆盖）→ 'o' 这类错位（用户实测）。
pub fn vk_to_xk(vk: u16) -> i32 {
    match vk {
        VK_BACK => XK_BACK_SPACE as i32,
        VK_TAB => XK_TAB as i32,
        VK_RETURN => XK_RETURN as i32,
        VK_ESCAPE => XK_ESCAPE as i32,
        VK_SPACE => XK_SPACE as i32,
        VK_DELETE => XK_DELETE as i32,
        VK_PRIOR => XK_PRIOR as i32,
        VK_NEXT => XK_NEXT as i32,
        VK_HOME => XK_HOME as i32,
        VK_END => XK_END as i32,
        VK_LEFT => XK_LEFT as i32,
        VK_UP => XK_UP as i32,
        VK_RIGHT => XK_RIGHT as i32,
        VK_DOWN => XK_DOWN as i32,
        VK_CAPITAL => XK_CAPS_LOCK,
        VK_OEM_1 => XK_SEMICOLON,
        VK_OEM_7 => XK_APOSTROPHE,
        VK_OEM_4 => XK_BRACKETLEFT,
        VK_OEM_6 => XK_BRACKETRIGHT,
        VK_OEM_COMMA => XK_COMMA,
        VK_OEM_PERIOD => XK_PERIOD,
        VK_OEM_MINUS => XK_MINUS,
        VK_OEM_PLUS => XK_EQUAL,
        VK_OEM_2 => XK_SLASH,
        VK_OEM_5 => XK_BACKSLASH,
        VK_OEM_3 => XK_GRAVE,
        // 小键盘必须先于任何"数值区间"分支判断（见上面的注释）。
        VK_NUMPAD0..=VK_NUMPAD9 => XK_KP_0 + (vk - VK_NUMPAD0) as i32,
        VK_DECIMAL => XK_KP_DECIMAL,
        VK_DIVIDE => XK_KP_DIVIDE,
        VK_MULTIPLY => XK_KP_MULTIPLY,
        VK_ADD => XK_KP_ADD,
        VK_SUBTRACT => XK_KP_SUBTRACT,
        0x41..=0x5A => XK_A as i32 + (vk - 0x41) as i32,
        0x30..=0x39 => XK_0 as i32 + (vk - 0x30) as i32,
        _ => vk as i32,
    }
}

#[cfg(target_os = "windows")]
pub fn get_key_modifiers(is_key_up: bool) -> i32 {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState};

    unsafe {
        let mut modifiers = 0i32;
        if GetAsyncKeyState(VK_SHIFT as i32) < 0 {
            modifiers |= K_SHIFT_MASK as i32;
        }
        if GetAsyncKeyState(VK_CONTROL as i32) < 0 {
            modifiers |= K_CONTROL_MASK as i32;
        }
        if GetAsyncKeyState(VK_MENU as i32) < 0 {
            modifiers |= K_ALT_MASK as i32;
        }
        if GetKeyState(VK_CAPITAL as i32) & 0x01 != 0 {
            modifiers |= K_LOCK_MASK as i32;
        }
        if is_key_up {
            modifiers |= K_RELEASE_MASK as i32;
        }
        modifiers
    }
}

#[cfg(not(target_os = "windows"))]
pub fn get_key_modifiers(_is_key_up: bool) -> i32 {
    0
}

#[derive(Debug, Clone, Copy)]
pub struct KeyEvent {
    pub key_code: KeyCode,
    pub modifiers: Modifier,
}

impl KeyEvent {
    pub fn new(key_code: KeyCode, modifiers: Modifier) -> Self {
        Self {
            key_code,
            modifiers,
        }
    }

    pub fn from_char(c: char) -> Self {
        let key_code = match c {
            'a'..='z' => XK_A + (c as KeyCode - 'a' as KeyCode),
            'A'..='Z' => XK_A + (c as KeyCode - 'A' as KeyCode),
            '0'..='9' => XK_0 + (c as KeyCode - '0' as KeyCode),
            ' ' => XK_SPACE,
            _ => c as KeyCode,
        };
        Self {
            key_code,
            modifiers: 0,
        }
    }
}

