use crate::{voice::Voice, *};
use egui::*;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static COLOR: AtomicUsize = AtomicUsize::new(0);
pub fn accent() -> C {
    [
        C::from_rgb(72, 222, 201),
        C::from_rgb(190, 158, 255),
        C::from_rgb(255, 164, 105),
        C::from_rgb(104, 190, 255),
    ][COLOR.load(Relaxed) % 4]
}
pub struct Studio {
    pub tab: usize,
    pub mic: Option<(i32, bool)>,
    voice: Voice,
    clean: Option<bool>,
    map: meters::Map,
    mask: u32,
    name: String,
    path: String,
    mini: bool,
    game: usize,
    chat: [i32; 2],
    mixers: [bool; 2],
    files: Vec<PathBuf>,
    theme: usize,
    autostart: bool,
}
impl Studio {
    pub fn new(d: &Path) -> Self {
        let theme = fs::read_to_string(d.join("theme"))
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0)
            % 4;
        COLOR.store(theme, Relaxed);
        Self {
            tab: 0,
            autostart: crate::routing::panel_enabled(),
            mic: volume::mic(None, None).ok(),
            voice: Voice::new(),
            clean: voice::clean_enabled(),
            map: meters::Map::new(),
            mask: fs::read_to_string(d.join("visual"))
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(7),
            name: String::new(),
            path: String::new(),
            mini: false,
            game: 7,
            chat: [100, 70],
            mixers: [false; 2],
            files: list(d),
            theme,
        }
    }
}
fn list(d: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = fs::read_dir(d.join("profiles"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|x| x.path())
        .filter(|p| p.extension().is_some_and(|s| s == "cloud"))
        .collect();
    files.sort();
    files
}
pub fn render(a: &mut Panel, ctx: &Context) {
    let mini = tray::MINI.load(Relaxed);
    if mini != a.studio.mini {
        a.studio.mini = mini;
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(if mini {
            vec2(340., 170.)
        } else {
            vec2(880., 530.)
        }));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(if mini {
            vec2(380., 205.)
        } else {
            vec2(1030., 808.)
        }));
    }
    a.studio.voice.update();
    if !mini {
        crate::design::draw(a, ctx);
        return;
    }
    CentralPanel::default()
        .frame(
            Frame::none()
                .inner_margin(18.)
                .fill(C::from_rgb(14, 19, 28)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(RichText::new("Cloud III").color(accent()));
                if ui.button(lang::tr("Tam panel")).clicked() {
                    tray::MINI.store(false, Relaxed);
                }
            });
            if let Some((mut v, _)) = a.volume {
                if ui
                    .add(
                        Slider::new(&mut v, 0..=100)
                            .text(lang::tr("Kulaklık"))
                            .suffix("%"),
                    )
                    .changed()
                {
                    a.volume = volume::level(Some(v)).ok()
                }
            }
            ui.horizontal_wrapped(|ui| {
                for i in [0, 1, 2, 7, 8, 9] {
                    if ui
                        .selectable_label(a.mix.eq == PRESETS[i].1, lang::tr(PRESETS[i].0))
                        .clicked()
                    {
                        profiles::select(i)
                    }
                }
            });
            if ui
                .button(if a.mix.fx.on(64) {
                    lang::tr("Efektleri aç")
                } else {
                    lang::tr("Efektleri kapat")
                })
                .clicked()
            {
                profiles::bypass()
            }
            ui.small(lang::msg(&a.msg));
        });
}
pub fn tabs(a: &mut Panel, ui: &mut Ui, r: Rect) {
    let mut bar = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::left_to_right(Align::Center)),
    );
    bar.spacing_mut().item_spacing.x = 5.;
    for (i, label) in [
        lang::tr("Ekolayzır"),
        lang::tr("Ses motoru"),
        lang::tr("Oyunlar ve profiller"),
        lang::tr("Mikrofon ve sohbet"),
        lang::tr("Canlı analiz"),
        lang::tr("Kişiselleştir"),
    ]
    .iter()
    .enumerate()
    {
        let current = a.studio.tab == i && !a.prefs;
        if bar
            .add(
                Button::new(RichText::new(*label).size(14.).color(if current {
                    C::BLACK
                } else {
                    C::LIGHT_GRAY
                }))
                .fill(if current {
                    accent()
                } else {
                    C::from_rgb(32, 40, 54)
                })
                .min_size(vec2(98., 31.))
                .rounding(7.),
            )
            .clicked()
        {
            a.studio.tab = i;
            a.prefs = false;
        }
    }
    bar.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let mut i = lang::index();
        ComboBox::from_id_salt("locale")
            .width(86.)
            .selected_text(["Türkçe", "English", "Deutsch"][i])
            .show_ui(ui, |ui| {
                for (k, name) in ["Türkçe", "English", "Deutsch"].iter().enumerate() {
                    if ui.selectable_value(&mut i, k, *name).changed() {
                        choose_language(&a.dir, &mut a.msg, i, ui.ctx())
                    }
                }
            });
    });
}
fn choose_language(dir: &Path, msg: &mut String, i: usize, ctx: &Context) {
    if lang::set(dir, i).is_err() {
        *msg = "Dil kaydedilemedi.".into()
    } else {
        *msg = "Hazır".into();
        tray::refresh();
        ctx.request_repaint();
    }
}
fn card(ui: &mut Ui, name: &str, f: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(C::from_rgb(24, 31, 43))
        .rounding(13.)
        .inner_margin(19.)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(name).size(18.).strong().color(accent()));
            ui.add_space(5.);
            f(ui);
        });
    ui.add_space(8.);
}
fn tick(ui: &mut Ui, b: &mut i32, k: i32, label: &str) {
    let mut on = *b & k != 0;
    if ui.checkbox(&mut on, label).changed() {
        *b ^= k
    }
}
fn flag(ui: &mut Ui, d: &Path, key: &str, label: &str, msg: &mut String) {
    let p = d.join(key);
    let mut on = p.exists();
    if ui.checkbox(&mut on, label).changed() {
        if key == "keys" && !tray::keys(on) {
            *msg = lang::tr("Kısayol kullanımda. Başka bir uygulamayı kontrol et.").into();
            return;
        }
        if let Err(e) = if on {
            fs::write(p, "1")
        } else {
            fs::remove_file(p)
        } {
            *msg = e.to_string()
        }
    }
}
pub fn content(a: &mut Panel, ui: &mut Ui) {
    ui.spacing_mut().item_spacing = vec2(10., 9.);
    ui.spacing_mut().interact_size.y = 26.;
    ui.spacing_mut().slider_width = 170.;
    let s = &mut a.studio;
    match s.tab {
        1 => {
            card(ui, lang::tr("01   /   Yön ve mesafe"), |ui| {
                ui.label(lang::tr("Rust efektleri 7.1 aktarımı üzerinden çalışır. Değişiklikleri Sese uygula ile etkinleştir."));
                let f = &mut a.mix.fx;
                tick(
                    ui,
                    &mut f.flags,
                    128,
                    lang::tr("Ekolayzırı devre dışı bırak • bantları koru"),
                );
                tick(
                    ui,
                    &mut f.flags,
                    2,
                    lang::tr("Stereo • oyun içi kulaklık işleme için çapraz beslemeyi atla"),
                );
                ui.add_enabled_ui(!f.on(2), |ui| {
                    tick(
                        ui,
                        &mut f.flags,
                        1,
                        lang::tr("Parametrik HRTF • yönlere göre kulak kepçesi yansımaları"),
                    );
                    ui.add_enabled(
                        f.on(1),
                        Slider::new(&mut f.elevation, -30..=45)
                            .suffix("°")
                            .text(lang::tr("Sanal yükseklik")),
                    );
                    ui.small(lang::tr(
                        "7.1 yatay düzlemini renklendirir. Oyundan nesne yüksekliği verisi almaz.",
                    ));
                });
            });
            card(ui, lang::tr("02   /   Dinamikler"), |ui| {
                let f = &mut a.mix.fx;
                tick(
                    ui,
                    &mut f.flags,
                    4,
                    lang::tr("Adım vurgusu • düşük seviyedeki orta ve üst frekanslar"),
                );
                ui.add_enabled(
                    f.on(4),
                    Slider::new(&mut f.amount, 0..=100)
                        .text(lang::tr("Vurgu"))
                        .suffix("%"),
                );
                tick(
                    ui,
                    &mut f.flags,
                    8,
                    lang::tr("Gece modu • yüksek sesleri kıs, düşük sesleri öne çıkar"),
                );
                tick(
                    ui,
                    &mut f.flags,
                    16,
                    lang::tr("Derin bas • düşük frekansları güçlendir"),
                );
                tick(
                    ui,
                    &mut f.flags,
                    32,
                    lang::tr("Akıllı sınırlayıcı • iki kanalı birlikte sınırla"),
                );
                ui.small(lang::tr("Sınırlayıcı APO öncesinde çalışır. Adım vurgusu aynı frekanstaki diğer sesleri de etkiler."));
            });
        }
        2 => {
            card(ui, lang::tr("Oyun eşleştirmeleri"), |ui| {
                let mut on = profiles::enabled();
                if ui
                    .checkbox(&mut on, lang::tr("Oyunu algıla ve profili otomatik uygula"))
                    .changed()
                {
                    profiles::toggle()
                }
                flag(
                    ui,
                    &a.dir,
                    "smart",
                    lang::tr("CS2 için otomatik stereo • oyun içi 3B ses açıksa kullan"),
                    &mut a.msg,
                );
                flag(
                    ui,
                    &a.dir,
                    "quiet",
                    lang::tr("Profil bildirimlerini sustur"),
                    &mut a.msg,
                );
                ui.horizontal_wrapped(|ui| {
                    for i in 7..10 {
                        ui.selectable_value(&mut s.game, i, profiles::label(i));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let p = a.dir.join(format!("game-{}.cloud", s.game));
                    flag(
                        ui,
                        &a.dir,
                        &format!("skip-{}", s.game),
                        lang::tr("Bu oyunu atla"),
                        &mut a.msg,
                    );
                    if ui.button(lang::tr("Ayarları getir")).clicked() {
                        a.mix = profiles::game_mix(&a.dir, s.game);
                        a.msg = lang::tr("Önizleme yüklendi.").into();
                    }
                    if ui.button(lang::tr("Bu oyuna kaydet")).clicked() {
                        a.msg = match a.mix.save(&p) {
                            Ok(()) => lang::tr("Sonraki otomatik geçiş için kaydedildi.").into(),
                            Err(e) => e.to_string(),
                        }
                    }
                    if ui
                        .add_enabled(p.exists(), Button::new(lang::tr("Önerileni geri yükle")))
                        .clicked()
                    {
                        a.mix = profiles::recommended(s.game);
                        a.msg = match a.mix.save(&p) {
                            Ok(()) => lang::tr("Önerilen profil kaydedildi.").into(),
                            Err(e) => e.to_string(),
                        };
                    }
                });
                ui.colored_label(accent(),match s.game{7=>lang::tr("Öneri • Oyun içi yön sesi, stereo ve sınırlayıcı"),8=>lang::tr("Öneri • Stereo, %15 adım vurgusu ve sınırlayıcı"),_=>lang::tr("Öneri • 7.1 kaynak, oyun içi kulaklık sanallaştırması kapalı, HRTF ve %25 adım vurgusu")});
                ui.small(lang::tr("EQ, genişlik, mesafe ve ses motoru ayarlarını düzenleyip bu oyuna kaydet. Çıkışta önceki profil geri gelir."));
            });
            card(ui, lang::tr("Kişisel profiller   /   .cloud"), |ui| {
                let folder = a.dir.join("profiles");
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut s.name)
                            .hint_text(lang::tr("Profil adı"))
                            .desired_width(180.),
                    );
                    if ui.button(lang::tr("Kaydet ve dışa aktar")).clicked() {
                        let name = s.name.trim();
                        if name.is_empty()
                            || name.len() > 64
                            || !name
                                .chars()
                                .all(|c| c.is_alphanumeric() || " _-".contains(c))
                        {
                            a.msg = lang::tr("Harf, rakam, boşluk, - veya _ kullan.").into()
                        } else {
                            let p = folder.join(format!("{name}.cloud"));
                            a.msg = match fs::create_dir_all(&folder).and_then(|_| a.mix.save(&p)) {
                                Ok(()) => lang::tr("Profil klasörüne kaydedildi.").into(),
                                Err(e) => e.to_string(),
                            };
                            s.files = list(&a.dir);
                        }
                    }
                    if ui.button(lang::tr("Klasörü aç")).clicked() {
                        let _ = fs::create_dir_all(&folder);
                        let _ = Command::new(r"C:\Windows\explorer.exe")
                            .arg(&folder)
                            .spawn();
                        s.files = list(&a.dir);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for p in &s.files {
                        let name = p.file_stem().unwrap().to_string_lossy();
                        if ui.button(name.as_ref()).clicked() {
                            s.path = p.display().to_string();
                            s.name = name.into_owned();
                            if let Some(m) = Mix::load(p) {
                                a.mix = m;
                                a.msg =
                                    lang::tr("Profil yüklendi. Sese uygula ile etkinleştir.").into()
                            } else {
                                a.msg = lang::tr("Geçersiz profil.").into()
                            }
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut s.path)
                            .desired_width(420.)
                            .hint_text(lang::tr("İçe aktarılacak .cloud dosyasının yolu")),
                    );
                    if ui.button(lang::tr("İçe aktar")).clicked() {
                        let p = Path::new(s.path.trim().trim_matches('"'));
                        if let Some(m) = Mix::load(p) {
                            a.mix = m;
                            s.name = p
                                .file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned();
                            a.msg = lang::tr("Önizleme yüklendi. Kalıcı olması için kaydet.").into()
                        } else {
                            a.msg = lang::tr("Dosya açılamadı veya profil geçersiz.").into()
                        }
                    }
                });
            });
        }
        3 => voice_ui(s, ui, &mut a.msg),
        4 => live(s, ui, &a.dir),
        _ => {
            card(ui, lang::tr("Dil"), |ui| {
                ui.horizontal(|ui| {
                    let mut i = lang::index();
                    for (k, name) in ["Türkçe", "English", "Deutsch"].iter().enumerate() {
                        if ui.selectable_value(&mut i, k, *name).changed() {
                            choose_language(&a.dir, &mut a.msg, i, ui.ctx())
                        }
                    }
                });
            });
            card(ui, lang::tr("Vurgu rengi"), |ui| {
                ui.horizontal(|ui| {
                    for (i, t) in [
                        lang::tr("Turkuaz"),
                        lang::tr("Lavanta"),
                        lang::tr("Kehribar"),
                        lang::tr("Buz"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        if ui.selectable_value(&mut s.theme, i, *t).changed() {
                            COLOR.store(i, Relaxed);
                            let _ = fs::write(a.dir.join("theme"), i.to_string());
                        }
                    }
                });
            });
            card(ui, lang::tr("Hızlı erişim"), |ui| {
                flag(
                    ui,
                    &a.dir,
                    "exit-x",
                    lang::tr("X ile tepsiye gizlemek yerine paneli kapat"),
                    &mut a.msg,
                );
                if ui
                    .checkbox(
                        &mut s.autostart,
                        lang::tr("Windows açılışında tepside başlat"),
                    )
                    .changed()
                {
                    if let Err(e) = crate::routing::panel_start(s.autostart) {
                        a.msg = e.to_string();
                        s.autostart = !s.autostart;
                    }
                }
                flag(
                    ui,
                    &a.dir,
                    "keys",
                    lang::tr("Genel klavye kısayollarını etkinleştir"),
                    &mut a.msg,
                );
                ui.label(lang::tr(
                    "Ctrl + Alt + F9 / F10     Önceki ve sonraki EQ profili",
                ));
                ui.label(lang::tr(
                    "Ctrl + Alt + F11              Oynatma efektlerini kapat veya aç",
                ));
                if ui.button(lang::tr("Mini ses paneline geç")).clicked() {
                    tray::MINI.store(true, Relaxed);
                }
                ui.small(lang::tr(
                    "Mini paneli saat yanındaki simgenin sağ tık menüsünden de açabilirsin.",
                ));
            });
        }
    }
}

fn voice_ui(s: &mut Studio, ui: &mut Ui, msg: &mut String) {
    card(ui, lang::tr("Cloud III   /   Doğrudan mikrofon"), |ui| {
        if let Some((mut v, mut mute)) = s.mic {
            ui.horizontal(|ui| {
                if ui
                    .add(
                        Slider::new(&mut v, 0..=100)
                            .text(lang::tr("Mikrofon seviyesi"))
                            .suffix("%"),
                    )
                    .changed()
                {
                    s.mic = volume::mic(Some(v), None).ok()
                }
                if ui.checkbox(&mut mute, lang::tr("Sessiz")).changed() {
                    s.mic = volume::mic(None, Some(mute)).ok()
                }
            });
            ui.small(lang::tr(
                "Fiziksel mikrofonu doğrudan yönetir. Bu sayfadaki değişiklikler anında uygulanır.",
            ));
        } else {
            ui.label(lang::tr("Cloud III mikrofonu bulunamadı."));
        }
    });
    card(
        ui,
        lang::tr("HyperX Virtual Audio   /   Rust mikrofon efektleri"),
        |ui| {
            if let Some(mut on) = s.clean {
                if ui
                    .checkbox(
                        &mut on,
                        lang::tr("CloudVoice • HyperX sanal girişindeki dip gürültüsünü temizle"),
                    )
                    .on_hover_text(lang::tr(
                        "Sürücüden sonra uygulanır. Kalıcıdır ve fiziksel mikrofonu etkilemez.",
                    ))
                    .changed()
                {
                    match voice::set_clean(on) {
                        Ok(()) => {
                            s.clean = Some(on);
                            *msg = if on {
                                lang::tr("CloudVoice açık.")
                            } else {
                                lang::tr("CloudVoice kapalı.")
                            }
                            .into()
                        }
                        Err(e) => *msg = e.to_string(),
                    }
                }
            } else {
                ui.small(lang::tr("CloudVoice yapılandırması bulunamadı."));
            }
            let v = &mut s.voice;
            for (i, t) in [
                lang::tr("İşlenmiş sesi HyperX mikrofonuna gönder"),
                lang::tr("Kendi sesimi kulaklıkta dinle"),
                lang::tr("Uyarlamalı gürültü azaltma"),
                lang::tr("Gürültü kapısı"),
                lang::tr("Konuşma EQ’su"),
                lang::tr("Kompresör"),
                lang::tr("Otomatik kazanç"),
            ]
            .iter()
            .enumerate()
            {
                let mut on = v.flags & (1 << i) != 0;
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut on, *t).changed() {
                        v.flags ^= 1 << i;
                    }
                    match i {
                        1 => {
                            ui.add(
                                Slider::new(&mut v.level, 0..=40)
                                    .suffix("%")
                                    .text(lang::tr("Dinleme")),
                            );
                        }
                        3 => {
                            ui.add(
                                Slider::new(&mut v.gate, 25..=70)
                                    .text(lang::tr("Eşik"))
                                    .custom_formatter(|x, _| format!("-{x:.0} dB")),
                            );
                        }
                        4 => {
                            ui.add(
                                Slider::new(&mut v.tone, -6..=6)
                                    .suffix(" dB")
                                    .text(lang::tr("Tiz")),
                            );
                        }
                        _ => (),
                    };
                });
            }
            v.update();
            ui.colored_label(
                accent(),
                if v.status.is_empty() {
                    lang::tr("Mikrofon işleme kapalı")
                } else {
                    lang::tr(&v.status)
                },
            );
            ui.small(lang::tr("İşlenmiş ses için Discord veya oyunda NGENUITY - Microphone seç. Tepsiye gizlendiğinde sürer. Panelden çıkınca durur."));
            ui.small(lang::tr(
                "CloudVoice ayarı kalıcıdır. Gönderim kapalıyken fiziksel mikrofonu seç.",
            ));
        },
    );
    card(
        ui,
        lang::tr("Oyun ve Discord   /   Windows oturumları"),
        |ui| {
            for i in 0..2 {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut s.mixers[i], [lang::tr("Oyunlar"), "Discord"][i]);
                    ui.add_enabled_ui(s.mixers[i], |ui| {
                        ui.add(Slider::new(&mut s.chat[i], 0..=100).suffix("%"));
                        if ui.button(lang::tr("Seviyeyi ayarla")).clicked() {
                            *msg = match volume::sessions(i == 1, s.chat[i]) {
                                Ok(0) => lang::tr("Açık ses oturumu bulunamadı.").into(),
                                Ok(n) => format!("{n} oturum güncellendi."),
                                Err(e) => e.to_string(),
                            }
                        }
                    });
                });
            }
            ui.small(lang::tr(
                "Windows, uygulama sesini saklar. Denetimi kapatmak son seviyeyi değiştirmez.",
            ));
        },
    );
}
fn live(s: &mut Studio, ui: &mut Ui, dir: &Path) {
    let old = s.mask;
    ui.horizontal(|ui| {
        for (bit, name) in [
            (1, lang::tr("FFT spektrumu")),
            (2, lang::tr("7.1 haritası")),
            (4, lang::tr("Performans")),
        ] {
            let mut on = s.mask & bit != 0;
            if ui.checkbox(&mut on, name).changed() {
                s.mask ^= bit
            }
        }
    });
    if old != s.mask {
        let _ = fs::write(dir.join("visual"), s.mask.to_string());
    }
    if s.mask == 0 {
        return;
    }
    s.map.beat(s.mask);
    ui.ctx().request_repaint_after(Duration::from_millis(100));
    if !s.map.recent(2) {
        ui.label(lang::tr("7.1 motoru bekleniyor…"));
        return;
    }
    let read = |i| s.map.read(i);
    if s.mask & 4 != 0 {
        card(ui, lang::tr("7.1 motoru   /   48 kHz"), |ui| {
            match lang::index() {
                1 => {
                    ui.label(format!("CPU (one core)   {:.2}%        Output queue   {:.1} ms        Dropped frames   {}        Empty buffers   {}",read(6)as f32/100.,read(3)as f32/48.,read(4),read(5)));
                }
                2 => {
                    ui.label(format!("CPU (ein Kern)   {:.2} %        Puffer   {:.1} ms        Verlorene Frames   {}        Leere Puffer   {}",read(6)as f32/100.,read(3)as f32/48.,read(4),read(5)));
                }
                _ => {
                    ui.label(format!("CPU (tek çekirdek)   %{:.2}        Çıkış kuyruğu   {:.1} ms        Atlanan kare   {}        Boş tampon   {}",read(6)as f32/100.,read(3)as f32/48.,read(4),read(5)));
                }
            }
            match lang::index() {
                1 => {
                    ui.small(format!("Queue time is only part of total latency. Frame difference from clock correction   {}",read(7)));
                }
                2 => {
                    ui.small(format!("Pufferzeit ist nur ein Teil der Latenz. Frame-Differenz durch Taktanpassung   {}",read(7)));
                }
                _ => {
                    ui.small(format!("Kuyruk süresi toplam gecikmenin yalnızca bir kısmıdır. Saat uyumu için yeniden örneklenen kare farkı  {}",read(7)));
                }
            }
        });
    }
    if s.mask & 1 != 0 {
        card(ui, lang::tr("Stereo toplamı   /   512 nokta"), |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 98.), Sense::hover());
            let w = r.width() / 32.;
            for i in 0..32 {
                let h = read(20 + i) as f32 * r.height() / 80.;
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        pos2(r.left() + w * i as f32, r.bottom() - h.max(2.)),
                        vec2(w - 4., h.max(2.)),
                    ),
                    2.,
                    accent(),
                );
            }
            ui.small("94 Hz                               1 kHz                                  4 kHz                                      12 kHz                       24 kHz");
        });
    }
    if s.mask & 2 != 0 {
        card(ui, lang::tr("Giriş kanalları   /   tepe seviye"), |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 200.), Sense::hover());
            let c = r.center();
            let p = ui.painter();
            p.circle_stroke(c, 72., Stroke::new(1f32, C::DARK_GRAY));
            p.circle_filled(c, 12., accent());
            for (i, (x, y, n)) in [
                (-1., -1., "FL"),
                (1., -1., "FR"),
                (0., -1., "C"),
                (0., 1., "LFE"),
                (-1., 1., "BL"),
                (1., 1., "BR"),
                (-1.4, 0., "SL"),
                (1.4, 0., "SR"),
            ]
            .into_iter()
            .enumerate()
            {
                let at = c + vec2(x * 175., y * 72.);
                let v = read(10 + i) as f32 / 80.;
                p.circle_filled(at, 4. + v * 17., accent().linear_multiply(0.3 + 0.7 * v));
                p.text(
                    at + vec2(26., 0.),
                    Align2::LEFT_CENTER,
                    n,
                    FontId::proportional(14.),
                    C::WHITE,
                );
            }
        });
    }
}

#[test]
fn dashboard() {
    let dir = std::env::temp_dir().join(format!("cloud-ui-smoke-test-{}", std::process::id()));
    let ctx = Context::default();
    let mut panel = Panel {
        studio: Studio::new(&dir),
        volume: Some((25, false)),
        prefs: false,
        tray_ok: true,
        mix: Mix::default(),
        dir,
        msg: lang::tr("Hazır").into(),
        rx: None,
        state: usb::State::Ready,
        route: Route::Headset,
        result: "Test",
        last: std::time::Instant::now(),
    };
    std::fs::create_dir_all(&panel.dir).unwrap();
    for language in [1, 2, 0] {
        lang::set(&panel.dir, language).unwrap();
        lang::init(&panel.dir);
        assert_eq!(lang::index(), language);
        assert_eq!(lang::tr("Dil"), ["Dil", "Language", "Sprache"][language]);
        assert_eq!(
            lang::msg("Müzik profili uygulandı."),
            [
                "Müzik profili uygulandı.",
                "Music profile applied.",
                "Profil Musik aktiviert."
            ][language]
        );
        for tab in 0..8 {
            panel.studio.tab = tab;
            panel.prefs = tab == 6;
            if tab == 7 {
                tray::MINI.store(true, Relaxed);
            }
            let size = if tab == 7 {
                vec2(380., 205.)
            } else {
                vec2(880., 580.)
            };
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| render(&mut panel, ctx),
            );
            assert!(out.shapes.len() > 10);
            assert!(!ctx.tessellate(out.shapes, 1.).is_empty());
        }
        tray::MINI.store(false, Relaxed);
    }
}
