use std::collections::HashMap;
use std::path::Path;

use crate::Platform;

pub const SELECTED_CORE_FILE: &str = "Config/selected_core.txt";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Core {
    #[default]
    Mgba,
    Gpsp,
    Gambatte,
    #[cfg(feature = "nds")]
    Dsperate,
    /// A native port (a recompiled game) listed in `Config/native_ports.txt`: Slot hands the
    /// device to that program instead of running a libretro core.
    Native,
}

impl Core {
    #[cfg(not(feature = "nds"))]
    pub const ALL: [Core; 4] = [Core::Mgba, Core::Gpsp, Core::Gambatte, Core::Native];
    #[cfg(feature = "nds")]
    pub const ALL: [Core; 5] =
        [Core::Mgba, Core::Gpsp, Core::Gambatte, Core::Dsperate, Core::Native];

    pub fn as_str(&self) -> &'static str {
        match self {
            Core::Mgba => "mgba",
            Core::Gpsp => "gpsp",
            Core::Gambatte => "gambatte",
            #[cfg(feature = "nds")]
            Core::Dsperate => "dsperate",
            Core::Native => "native",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn text(self) -> &'static str {
        match self {
            Core::Mgba => "mGBA",
            Core::Gpsp => "gpSP",
            Core::Gambatte => "Gambatte",
            #[cfg(feature = "nds")]
            Core::Dsperate => "DSperate",
            Core::Native => "Native",
        }
    }

    pub fn parse(s: &str) -> Option<Core> {
        match s.trim().to_ascii_lowercase().as_str() {
            "mgba" => Some(Core::Mgba),
            "gpsp" => Some(Core::Gpsp),
            "gambatte" => Some(Core::Gambatte),
            #[cfg(feature = "nds")]
            "dsperate" => Some(Core::Dsperate),
            "native" => Some(Core::Native),
            _ => None,
        }
    }

    pub fn runs(self, platform: Platform) -> bool {
        match self {
            #[cfg(feature = "nds")]
            _ if platform == Platform::Nds => self == Core::Dsperate,
            Core::Mgba => true,
            Core::Gpsp => platform.hardware() == Platform::Gba,
            Core::Gambatte => matches!(platform, Platform::Gb | Platform::Gbc),
            #[cfg(feature = "nds")]
            Core::Dsperate => false,
            // Only for carts with a native port; see `native_port`.
            Core::Native => platform.hardware() == Platform::Gba,
        }
    }

    pub fn is_native(self) -> bool {
        self == Core::Native
    }

    pub fn pair(platform: Platform) -> [Core; 2] {
        match platform {
            Platform::Gba | Platform::Gbav => [Core::Mgba, Core::Gpsp],
            Platform::Gb | Platform::Gbc => [Core::Mgba, Core::Gambatte],
            #[cfg(feature = "nds")]
            Platform::Nds => [Core::Dsperate, Core::Dsperate],
        }
    }
}

/// Native ports: `stem=command` lines. The command is run by Slot's launcher in place of Slot.
pub const NATIVE_PORTS_FILE: &str = "Config/native_ports.txt";

/// The command of the native port registered for this cart, if any (GBA carts only).
pub fn native_port(root: &Path, platform: Platform, stem: &str) -> Option<String> {
    if platform.hardware() != Platform::Gba {
        return None;
    }
    crate::ini::read(root, NATIVE_PORTS_FILE)
        .remove(stem)
        .filter(|command| !command.is_empty())
}

/// The two cores the picker offers for this cart: a cart with a native port offers it in
/// place of mGBA.
pub fn pair_for(root: &Path, platform: Platform, stem: &str) -> [Core; 2] {
    match native_port(root, platform, stem) {
        Some(_) => [Core::Native, Core::Gpsp],
        None => Core::pair(platform),
    }
}

pub fn read_selected_cores(root: &Path) -> HashMap<String, Core> {
    crate::ini::read(root, SELECTED_CORE_FILE)
        .into_iter()
        .filter_map(|(stem, name)| Core::parse(&name).map(|core| (stem, core)))
        .collect()
}

pub fn core_for_platform(root: &Path, stem: &str, platform: Platform, gb_core: Core) -> Core {
    let mut lines = crate::ini::read(root, SELECTED_CORE_FILE);
    lines
        .remove(&core_key(platform, stem))
        .or_else(|| lines.remove(stem))
        .as_deref()
        .and_then(Core::parse)
        .filter(|core| core.runs(platform))
        .filter(|core| !core.is_native() || native_port(root, platform, stem).is_some())
        .unwrap_or_else(|| match platform {
            // A native port's own cart runs it unless gpSP was picked.
            _ if native_port(root, platform, stem).is_some() => Core::Native,
            Platform::Gb | Platform::Gbc if gb_core.runs(platform) => gb_core,
            #[cfg(feature = "nds")]
            Platform::Nds => Core::Dsperate,
            Platform::Gba | Platform::Gbav => default_gba_core(),
            _ => Core::Mgba,
        })
}

/// mGBA unless SLOT_GBA_CORE names another GBA core: the RetroPixel Pocket's launcher sets
/// gpsp, since mGBA can't hold full speed on its RK3326.
fn default_gba_core() -> Core {
    std::env::var("SLOT_GBA_CORE")
        .ok()
        .as_deref()
        .and_then(Core::parse)
        .filter(|c| c.runs(Platform::Gba))
        .unwrap_or(Core::Mgba)
}

pub fn write_selected_core(
    root: &Path,
    platform: Platform,
    stem: &str,
    core: Core,
) -> std::io::Result<()> {
    let path = root.join(SELECTED_CORE_FILE);
    let existing = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let bare = crate::ini::set(&existing, stem, None)?;
    let out = crate::ini::set(&bare, &core_key(platform, stem), Some(core.as_str()))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::atomic::atomic_write(&path, out.as_bytes())
}

fn core_key(platform: Platform, stem: &str) -> String {
    format!("{}/{stem}", platform.dir_name())
}
