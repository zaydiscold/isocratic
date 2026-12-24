//! Keys for Ask. The page keeps a key in memory only. When the person ticks "Remember it in the
//! Keychain", the Mac's own Keychain keeps it, through the system's framework: never a file of
//! ours, and never a command line, which every program on the computer could read.

const SERVICE: &str = "Isocratic Ask";

/// The page may only name these three, so it cannot ask for anything else the Keychain holds.
fn known(from: &str) -> Result<&str, String> {
    ["anthropic", "openai", "openrouter"].into_iter().find(|w| *w == from).ok_or_else(|| "there is no such provider".into())
}

#[cfg(target_os = "macos")]
mod kept {
    use security_framework::{base::Error, passwords};
    const MISSING: i32 = -25300; // errSecItemNotFound

    fn missing_is_none<T>(r: Result<T, Error>) -> Result<Option<T>, String> {
        match r {
            Err(e) if e.code() == MISSING => Ok(None),
            r => r.map(Some).map_err(|e| e.to_string()),
        }
    }
    pub fn set(service: &str, from: &str, key: &str) -> Result<(), String> {
        passwords::set_generic_password(service, from, key.as_bytes()).map_err(|e| e.to_string())
    }
    pub fn get(service: &str, from: &str) -> Result<Option<String>, String> {
        let found = missing_is_none(passwords::generic_password(passwords::PasswordOptions::new_generic_password(service, from)))?;
        found.map(|b| String::from_utf8(b).map_err(|_| "what the Keychain holds is not a key".into())).transpose()
    }
    pub fn forget(service: &str, from: &str) -> Result<(), String> {
        missing_is_none(passwords::delete_generic_password(service, from)).map(|_| ())
    }
}

#[cfg(not(target_os = "macos"))]
mod kept {
    const NO: &str = "keys can be remembered only on a Mac so far";
    pub fn set(_: &str, _: &str, _: &str) -> Result<(), String> { Err(NO.into()) }
    pub fn get(_: &str, _: &str) -> Result<Option<String>, String> { Ok(None) }
    pub fn forget(_: &str, _: &str) -> Result<(), String> { Ok(()) }
}

// Off the main thread, because the Mac may ask the person first and wait for the answer.
#[tauri::command(async)]
pub fn remember_key(from: &str, key: &str) -> Result<(), String> {
    if key.is_empty() || key.len() > 1000 { return Err("that is not a key".into()) }
    kept::set(SERVICE, known(from)?, key)
}
#[tauri::command(async)]
pub fn remembered_key(from: &str) -> Result<Option<String>, String> { kept::get(SERVICE, known(from)?) }
#[tauri::command(async)]
pub fn forget_key(from: &str) -> Result<(), String> { kept::forget(SERVICE, known(from)?) }

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_three_providers_have_a_place() {
        for from in ["anthropic", "openai", "openrouter"] { assert_eq!(super::known(from), Ok(from)) }
        for from in ["", "ollama", "Anthropic", "anthropic ", "login", "anthropic\0x"] {
            assert!(super::known(from).is_err(), "{from}");
            assert!(super::remember_key(from, "x").is_err() && super::remembered_key(from).is_err() && super::forget_key(from).is_err(), "{from}");
        }
        assert!(super::remember_key("openai", "").is_err() && super::remember_key("openai", &"x".repeat(1001)).is_err());
    }

    /// Writes one item to the login Keychain under a name of its own, and takes it out again.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "uses the login Keychain: cargo test -- --ignored"]
    fn the_keychain_keeps_replaces_and_forgets() {
        use super::kept::*;
        let place = format!("Isocratic test, safe to delete {}", std::process::id());
        assert_eq!(get(&place, "openai"), Ok(None));
        let went = set(&place, "openai", "made-up-1").and_then(|_| set(&place, "openai", "made-up-2")).and_then(|_| get(&place, "openai"));
        let gone = forget(&place, "openai");
        assert_eq!((went, gone), (Ok(Some("made-up-2".into())), Ok(())));
        assert_eq!((get(&place, "openai"), forget(&place, "openai")), (Ok(None), Ok(())));
    }
}
