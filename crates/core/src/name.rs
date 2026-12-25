/// The product name. The only place it is written down in the source.
pub const APP_NAME: &str = "TagLeap";

/// The letter of the icon, and of the first button of the installer.
pub fn initial() -> &'static str {
    &APP_NAME[..1]
}
