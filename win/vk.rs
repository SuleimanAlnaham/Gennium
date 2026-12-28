//! Virtual key numbers, and the signs on the keys.
#![allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct VIRTUAL_KEY(pub u16);

macro_rules! keys {
    ($($n:ident $v:expr;)*) => { $(pub const $n: VIRTUAL_KEY = VIRTUAL_KEY($v);)* };
}
keys! {
    VK_BACK 0x08; VK_TAB 0x09; VK_RETURN 0x0d; VK_SHIFT 0x10; VK_CONTROL 0x11; VK_MENU 0x12; VK_CAPITAL 0x14; VK_ESCAPE 0x1b; VK_SPACE 0x20;
    VK_PRIOR 0x21; VK_NEXT 0x22; VK_END 0x23; VK_HOME 0x24; VK_LEFT 0x25; VK_UP 0x26; VK_RIGHT 0x27; VK_DOWN 0x28; VK_DELETE 0x2e;
    VK_0 0x30; VK_1 0x31; VK_2 0x32; VK_3 0x33; VK_4 0x34; VK_5 0x35; VK_6 0x36; VK_7 0x37; VK_8 0x38; VK_9 0x39;
    VK_A 0x41; VK_B 0x42; VK_C 0x43; VK_D 0x44; VK_E 0x45; VK_F 0x46; VK_G 0x47; VK_H 0x48; VK_I 0x49; VK_J 0x4a; VK_K 0x4b; VK_L 0x4c; VK_M 0x4d;
    VK_N 0x4e; VK_O 0x4f; VK_P 0x50; VK_Q 0x51; VK_R 0x52; VK_S 0x53; VK_T 0x54; VK_U 0x55; VK_V 0x56; VK_W 0x57; VK_X 0x58; VK_Y 0x59; VK_Z 0x5a;
    VK_LWIN 0x5b; VK_RWIN 0x5c;
    VK_F1 0x70; VK_F2 0x71; VK_F3 0x72; VK_F4 0x73; VK_F5 0x74; VK_F6 0x75; VK_F7 0x76; VK_F8 0x77; VK_F9 0x78; VK_F10 0x79; VK_F11 0x7a; VK_F12 0x7b; VK_F24 0x87;
    VK_NUMLOCK 0x90; VK_OEM_1 0xba; VK_OEM_PLUS 0xbb; VK_OEM_COMMA 0xbc; VK_OEM_MINUS 0xbd; VK_OEM_PERIOD 0xbe; VK_OEM_2 0xbf; VK_OEM_3 0xc0;
    VK_OEM_4 0xdb; VK_OEM_5 0xdc; VK_OEM_6 0xdd; VK_OEM_7 0xde; VK_OEM_102 0xe2; VK_PROCESSKEY 0xe5;
}

/// The signs printed on the keys that are neither letters nor digits.
pub const SIGNS: [(char, VIRTUAL_KEY); 11] = [
    (';', VK_OEM_1), ('=', VK_OEM_PLUS), (',', VK_OEM_COMMA), ('-', VK_OEM_MINUS), ('.', VK_OEM_PERIOD), ('/', VK_OEM_2), ('`', VK_OEM_3), ('[', VK_OEM_4),
    ('\\', VK_OEM_5), (']', VK_OEM_6), ('\'', VK_OEM_7),
];

/// The sign on a key, for showing a shortcut.
pub fn sign(k: VIRTUAL_KEY) -> Option<char> {
    match k.0 {
        0x30..=0x39 | 0x41..=0x5a => Some(k.0 as u8 as char),
        _ => SIGNS.iter().find(|s| s.1 == k).map(|s| s.0),
    }
}
