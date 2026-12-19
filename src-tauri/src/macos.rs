//! Applying custom icons to folders.
//!
//! On macOS this uses `NSWorkspace.setIcon(_:forFile:options:)`, the same
//! call Finder uses for "Get Info → paste icon". It writes the icon into the
//! folder (a hidden `Icon\r` file plus a Finder flag), so it survives reboots
//! and shows up everywhere: Desktop, Finder, Dock stacks and Open dialogs.

#[cfg(target_os = "macos")]
pub fn set_icon(path: &str, png: Option<&[u8]>) -> Result<(), String> {
    use objc2::AnyThread;
    use objc2_app_kit::{NSImage, NSWorkspace, NSWorkspaceIconCreationOptions};
    use objc2_foundation::{NSData, NSString};

    let workspace = NSWorkspace::sharedWorkspace();
    let target = NSString::from_str(path);
    let options = NSWorkspaceIconCreationOptions(0);

    let ok = match png {
        Some(bytes) => {
            let data = NSData::with_bytes(bytes);
            let image = NSImage::initWithData(NSImage::alloc(), &data)
                .ok_or("macOS couldn't read the rendered icon")?;
            workspace.setIcon_forFile_options(Some(&image), &target, options)
        }
        // Passing nil restores the standard folder icon.
        None => workspace.setIcon_forFile_options(None, &target, options),
    };

    if ok {
        Ok(())
    } else {
        let name = std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string());
        if path.ends_with(".app") {
            Err(format!(
                "Couldn't change {name}. Apple's built-in apps can't be restyled, and App Store apps \
                 are read-only for your account. For other apps, turn on App Management for ProtoArt Fold \
                 in System Settings → Privacy & Security."
            ))
        } else {
            Err(format!(
                "Couldn't change {name}. Make sure the folder isn't locked or read-only, and that ProtoArt Fold \
                 can access it in System Settings → Privacy & Security → Files and Folders."
            ))
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn set_icon(_path: &str, _png: Option<&[u8]>) -> Result<(), String> {
    Err("Changing folder icons is only supported on macOS.".into())
}
