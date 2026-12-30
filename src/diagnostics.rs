use std::fs;
#[link(name = "winmm")]
extern "system" {
    fn waveOutGetNumDevs() -> u32;
    fn waveOutMessage(device: usize, message: u32, param: usize, size: usize) -> u32;
}
fn endpoint(id: usize) -> Option<String> {
    // mmddk.h DRV_QUERYFUNCTIONINSTANCEIDSIZE and DRV_QUERYFUNCTIONINSTANCEID.
    let mut bytes = 0u32;
    if unsafe { waveOutMessage(id, 0x812, (&mut bytes as *mut u32) as usize, 0) } != 0
        || !(2..=65536).contains(&bytes)
        || bytes % 2 != 0
    {
        return None;
    }
    let mut wide = vec![0u16; bytes as usize / 2];
    if unsafe { waveOutMessage(id, 0x811, wide.as_mut_ptr() as usize, bytes as usize) } != 0 {
        return None;
    }
    Some(
        String::from_utf16_lossy(&wide)
            .trim_end_matches('\0')
            .to_string(),
    )
}
pub fn playback() -> bool {
    route() == Route::Headset
}
fn summary(text: &str) -> &'static str {
    let line = text
        .lines()
        .rev()
        .find_map(|s| s.split_once(" --boot ").map(|(_, t)| t.trim()));
    match line.and_then(|s| s.split_whitespace().last().map(|result| (s, result))) {
        Some((s, "final=Ready")) if s.contains("cycle=") => {
            "Son görevde onarım sonrası USB sesi hazırdı."
        }
        Some((_, "Ready")) => "Son görevde USB sürücüsü çalışıyordu. Müdahale gerekmedi.",
        Some((_, "Failed" | "final=Failed")) => "Son görevde Kod 43 devam etti. Günlüğü inceleyin.",
        Some((_, "Partial" | "final=Partial")) => "Son görevde ses arabirimi başlamadı.",
        Some((_, "Absent" | "final=Absent")) => "Son görevde hedef aygıt bulunamadı.",
        Some((_, "OtherPort" | "final=OtherPort")) => {
            "Son görevde kulaklık farklı bir USB yuvasındaydı."
        }
        _ => "Henüz okunabilir bir görev sonucu yok.",
    }
}
pub fn last_run() -> &'static str {
    summary(&fs::read_to_string(crate::LOG).unwrap_or_default())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_ids() {
        let n = unsafe { waveOutGetNumDevs() };
        println!("Output count {n}, Cloud III visible {}", playback());
        for i in 0..n {
            let key = endpoint(i as usize).unwrap();
            println!("{key}");
            assert!(!key.is_empty());
        }
    }
    #[test]
    fn distinguishes_repair() {
        assert!(
            summary("timestamp --boot Failed cycle=Ok(()) final=Ready").contains("onarım sonrası")
        );
        assert!(
            summary("timestamp --boot Ready \ntimestamp --repair Failed")
                .contains("Müdahale gerekmedi")
        );
        assert!(summary(
            "timestamp --boot Ready \ntimestamp --boot Failed cycle=Err(5) final=Failed"
        )
        .contains("43"));
        assert!(summary("timestamp --boot Absent Absent").contains("bulunamadı"));
        assert!(summary("timestamp --boot Partial").contains("başlamadı"));
        assert!(summary("").contains("Henüz"));
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Route {
    Headset,
    Remote,
    Missing,
}
fn classify(ids: impl Iterator<Item = String>) -> Route {
    let mut route = Route::Missing;
    for name in ids {
        if name.eq_ignore_ascii_case(crate::devices::Port::Headphones.id()) {
            return Route::Headset;
        }
        if name.starts_with("{3.0.") {
            route = Route::Remote
        }
    }
    route
}
pub fn route() -> Route {
    classify((0..unsafe { waveOutGetNumDevs() }).filter_map(|i| endpoint(i as usize)))
}
#[test]
fn redirect_cases() {
    let remote = "{3.0.0.00000002}.{00000000-0000-0000-0000-000000000000}".to_string();
    assert_eq!(classify([remote.clone()].into_iter()), Route::Remote);
    assert_eq!(
        classify([remote, crate::devices::Port::Headphones.id().to_uppercase()].into_iter()),
        Route::Headset
    );
    assert_eq!(classify(std::iter::empty()), Route::Missing);
    println!("Current route {:?}", route());
}
