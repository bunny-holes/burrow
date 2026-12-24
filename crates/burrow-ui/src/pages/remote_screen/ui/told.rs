use saseon::notification::Notification;

/// How to get the keyboard back, said once over the first screen of `name`: the keys that let captured input go do so
/// everywhere. `keys` are the four left modifiers, as this computer's keyboard names them.
pub(crate) fn told(name: &str, keys: [&'static str; 4]) -> Notification {
    let said = format!("Your keyboard now types on {name}.");
    let how = format!("To get it back, hold the left {}.", keys.join(" + "));
    Notification::new()
        .accessibility_label(format!("{said} {how}"))
        .title(said)
        .message(how)
}
