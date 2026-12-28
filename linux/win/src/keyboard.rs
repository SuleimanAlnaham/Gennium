//! How the virtual key numbers follow from the keys of GDK.
use gtk4::gdk;

pub use crate::vk::*;

/// The virtual key of a key press. Letters follow the keyboard layout. `plain`: what the same key gives without Shift, in
/// every layout the user has.
pub fn from_key(k: gdk::Key, plain: &[gdk::Key]) -> VIRTUAL_KEY {
    use gdk::Key as K;
    let special = match k {
        K::BackSpace => VK_BACK,
        K::Tab | K::ISO_Left_Tab | K::KP_Tab => VK_TAB,
        K::Return | K::KP_Enter | K::ISO_Enter => VK_RETURN,
        K::Escape => VK_ESCAPE,
        K::space | K::KP_Space => VK_SPACE,
        K::Page_Up | K::KP_Page_Up => VK_PRIOR,
        K::Page_Down | K::KP_Page_Down => VK_NEXT,
        K::End | K::KP_End => VK_END,
        K::Home | K::KP_Home => VK_HOME,
        K::Left | K::KP_Left => VK_LEFT,
        K::Up | K::KP_Up => VK_UP,
        K::Right | K::KP_Right => VK_RIGHT,
        K::Down | K::KP_Down => VK_DOWN,
        K::Delete | K::KP_Delete => VK_DELETE,
        K::F1 => VK_F1,
        K::F2 => VK_F2,
        K::F3 => VK_F3,
        K::F4 => VK_F4,
        K::F5 => VK_F5,
        K::F6 => VK_F6,
        K::F7 => VK_F7,
        K::F8 => VK_F8,
        K::F9 => VK_F9,
        K::F10 => VK_F10,
        K::F11 => VK_F11,
        K::F12 => VK_F12,
        _ => VIRTUAL_KEY(0),
    };
    if special.0 != 0 {
        return special;
    }
    let known = |k: &gdk::Key| match k.to_unicode()?.to_ascii_uppercase() {
        c @ ('A'..='Z' | '0'..='9') => Some(VIRTUAL_KEY(c as u16)),
        c => SIGNS.iter().find(|s| s.0 == c).map(|s| s.1),
    };
    // A letter as it is. Otherwise without Shift, so that "<" is the key of the comma, and also from another layout, so
    // that Ctrl+T works while the user writes Russian.
    let letter = |k: &gdk::Key| known(k).filter(|v| (0x41..=0x5a).contains(&v.0));
    letter(&k).or_else(|| plain.iter().find_map(known)).or_else(|| known(&k)).unwrap_or(VIRTUAL_KEY(0))
}

pub const MAPVK_VK_TO_CHAR: u32 = 2;

/// The sign on a key.
pub unsafe fn MapVirtualKeyW(k: u32, _how: u32) -> u32 {
    sign(VIRTUAL_KEY(k as u16)).map_or(0, |c| c as u32)
}

/// Negative while the key is down.
pub unsafe fn GetKeyState(k: i32) -> i16 {
    let now = crate::host::held();
    let want = match VIRTUAL_KEY(k as u16) {
        VK_CONTROL => gdk::ModifierType::CONTROL_MASK,
        VK_MENU => gdk::ModifierType::ALT_MASK,
        VK_SHIFT => gdk::ModifierType::SHIFT_MASK,
        VK_LWIN | VK_RWIN => gdk::ModifierType::SUPER_MASK,
        _ => return 0,
    };
    if now.contains(want) { -1 } else { 0 }
}
