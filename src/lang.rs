use std::{
    collections::HashMap,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    sync::LazyLock,
};
static INDEX: AtomicUsize = AtomicUsize::new(0);
static TRANSLATIONS: LazyLock<HashMap<&'static str, [&'static str; 2]>> = LazyLock::new(|| {
    include_str!("languages.tsv")
        .lines()
        .map(|line| {
            let mut fields = line.split('\t');
            (
                fields.next().unwrap(),
                [fields.next().unwrap(), fields.next().unwrap()],
            )
        })
        .collect()
});
pub fn init(dir: &Path) {
    let v = std::fs::read_to_string(dir.join("language")).unwrap_or_default();
    INDEX.store(
        match v.trim() {
            "en" => 1,
            "de" => 2,
            _ => 0,
        },
        Relaxed,
    )
}
pub fn index() -> usize {
    INDEX.load(Relaxed)
}
pub fn set(dir: &Path, i: usize) -> std::io::Result<()> {
    std::fs::write(dir.join("language"), ["tr", "en", "de"][i])?;
    INDEX.store(i, Relaxed);
    Ok(())
}
pub fn tr(s: &str) -> &str {
    match index() {
        0 => s,
        i => TRANSLATIONS.get(s).map_or(s, |pair| pair[i - 1]),
    }
}
pub fn msg(s: &str) -> String {
    if index() == 0 {
        return s.to_owned();
    }
    for key in [
"Profil yazıldı, ayarlar kaydedilemedi. {e}",
"APO dosyası yazılamadı • {e}",
"Ön kazanç    {} dB",
"{n} oturum güncellendi.",
"Kuyruk süresi toplam gecikmenin yalnızca bir kısmıdır. Saat uyumu için yeniden örneklenen kare farkı  {}",
"{} profili uygulandı.",
"Profil işlemi başarısız. {e}",
"Mikrofon yolu açılamadı • {e}",
"Bağlantı bekleniyor • {e}",
"Kaydedildi • {}"]{
let (prefix,tail)=key.split_once('{').unwrap();let (_,suffix)=tail.split_once('}').unwrap();
if let Some(v)=s.strip_prefix(prefix).and_then(|v|v.strip_suffix(suffix)){let local=tr(key);let (first,right)=local.split_once('{').unwrap();let (_,last)=right.split_once('}').unwrap();return format!("{first}{}{last}",tr(v))}}
    tr(s).to_owned()
}
#[test]
fn catalog() {
    assert_eq!(TRANSLATIONS.len(), 209);
    for (key, pair) in TRANSLATIONS.iter() {
        for val in pair {
            assert!(!val.is_empty());
            assert_eq!(val.matches('{').count(), key.matches('{').count());
        }
    }
}
