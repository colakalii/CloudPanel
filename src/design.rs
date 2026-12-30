fn details(a: &mut Panel, ui: &mut Ui, r: Rect, active: bool, live: bool) {
    let p = ui.painter().clone();
    let x = r.left() + 24.;
    let y = r.top();
    let w = r.width();
    for (i, (icon, label)) in [
        ("field", "Oynatma ve aktarım"),
        ("power", "USB kurtarma"),
        ("save", "Profil ve sistem tepsisi"),
    ]
    .into_iter()
    .enumerate()
    {
        let z = y + i as f32 * 184.;
        card(&p, rect(pos2(x - 24., z), w, 168.));
        title(&p, pos2(x, z + 32.), icon, label);
    }
    let status = if active && live {
        fs::read_to_string(a.dir.join("route.txt")).unwrap_or_default()
    } else {
        "7.1 aktarımı durdu".into()
    };
    text(&p, pos2(x, y + 69.), START, status, 14., accent());
    text(
        &p,
        pos2(x, y + 92.),
        START,
        "Oyun çıkışı    NGENUITY - 8 Channel Spatial    /    HyperX Cloud III",
        14.,
        SUB,
    );
    if button(
        ui,
        rect(pos2(x, y + 117.), 180., 34.),
        "Windows ses ayarları",
        "",
        false,
    ) {
        let _ = Command::new(r"C:\Windows\System32\control.exe")
            .arg("mmsys.cpl")
            .spawn();
    }
    if button(
        ui,
        rect(pos2(x + 192., y + 117.), 154., 34.),
        "APO aygıt seçimi",
        "",
        false,
    ) {
        if let Err(e) = Command::new(r"C:\Program Files\EqualizerAPO\DeviceSelector.exe").spawn() {
            a.msg = e.to_string()
        }
    }
    if !Path::new(ROOT).exists()
        && button(
            ui,
            rect(pos2(x + 358., y + 117.), 174., 34.),
            "Equalizer APO indir",
            "",
            false,
        )
    {
        ui.ctx().open_url(egui::OpenUrl::new_tab(
            "https://sourceforge.net/projects/equalizerapo/files/1.4.2/",
        ))
    }
    let installed = Path::new(GUARD).exists();
    let z = y + 184.;
    text(
        &p,
        pos2(x, z + 69.),
        START,
        if installed {
            a.result
        } else {
            "Kurtarma kurulu değil"
        },
        14.,
        LIT,
    );
    text(
        &p,
        pos2(x, z + 92.),
        START,
        "Açılışta yalnızca kayıtlı USB bağlantısındaki Kod 43 tanımlayıcı hatasını onarır.",
        14.,
        SUB,
    );
    if a.rx.is_none() {
        if button(
            ui,
            rect(pos2(x, z + 117.), 190., 34.),
            if installed {
                "Kurtarmayı kaldır"
            } else {
                "Açılış onarımını kur"
            },
            "",
            false,
        ) {
            if installed {
                a.action("--remove", "Açılış görevi kaldırıldı.")
            } else {
                a.action("--install", "Açılış görevi kaydedildi.")
            }
        }
        if Path::new(LOG).exists()
            && button(
                ui,
                rect(pos2(x + 202., z + 117.), 142., 34.),
                "Günlüğü aç",
                "",
                false,
            )
        {
            let _ = Command::new(r"C:\Windows\System32\notepad.exe")
                .arg(LOG)
                .spawn();
        }
        if a.state == usb::State::Failed
            && button(
                ui,
                rect(pos2(x + 356., z + 117.), 130., 34.),
                "Şimdi onar",
                "",
                true,
            )
        {
            a.action("--repair", "USB ses arabirimi hazır.")
        }
    }
    let z = y + 368.;
    text(
        &p,
        pos2(x, z + 69.),
        START,
        if a.tray_ok {
            "X paneli sistem tepsisine gizler. Simgeye tıklayarak geri açabilirsin."
        } else {
            "Tepsi simgesi oluşturulamadı. X paneli kapatır."
        },
        14.,
        LIT,
    );
    text(
        &p,
        pos2(x, z + 92.),
        START,
        "Sağ tık menüsünden paneli kapatsan da bağımsız 7.1 aktarımı devam eder.",
        14.,
        SUB,
    );
    if button(
        ui,
        rect(pos2(x, z + 117.), 196., 34.),
        "APO profili dışa aktar",
        "save",
        false,
    ) {
        a.save(true)
    }
    if button(
        ui,
        rect(pos2(x + 208., z + 117.), 150., 34.),
        "Profil klasörü",
        "",
        false,
    ) {
        let _ = Command::new(r"C:\Windows\explorer.exe").arg(&a.dir).spawn();
    }
    if button(
        ui,
        rect(pos2(x + 370., z + 117.), 152., 34.),
        "Panelden çık",
        "power",
        false,
    ) {
        if !tray::target(true, false) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
pub fn draw(a: &mut Panel, ctx: &egui::Context) {
    let active = a.dir.join("enabled").is_file();
    let live = active && bridge::running();
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BASE))
        .show(ctx, |ui| {
            let all = ui.max_rect();
            let pad = 24.;
            let w = all.width() - pad * 2.;
            let p = ui.painter().clone();
            let x = all.left() + pad;
            let y = all.top();
            let right = x + w;
            let logo = rect(pos2(x, y + 16.), 46., 46.);
            p.rect_filled(logo, 13., accent());
            symbol(&p, logo.center(), "phones", BASE, 1.75);
            text(
                &p,
                pos2(x + 61., y + 29.),
                START,
                concat!(
                    "CloudPanel ",
                    env!("CARGO_PKG_VERSION_MAJOR"),
                    ".",
                    env!("CARGO_PKG_VERSION_MINOR")
                ),
                23.,
                LIT,
            );
            let note = match a.state {
                usb::State::Failed => "USB hatası • Kod 43",
                usb::State::Absent => "USB bulunamadı",
                usb::State::OtherPort => "Farklı USB bağlantısı",
                usb::State::Partial => "USB bekleniyor",
                _ => match a.route {
                    Route::Remote => "Uzaktan Ses • RDP",
                    Route::Missing => "Ses çıkışı görünmüyor",
                    Route::Headset => "USB bağlı   /   48 kHz",
                },
            };
            p.circle_filled(
                pos2(x + 65., y + 54.),
                3.5,
                if a.route == Route::Headset && a.state == usb::State::Ready {
                    accent()
                } else {
                    C::GOLD
                },
            );
            text(&p, pos2(x + 76., y + 54.), START, note, 13., SUB);
            if let Some((value, muted)) = a.volume {
                let mut wanted = value;
                slider(
                    ui,
                    pos2(x + 232., y + 28.),
                    (w - 675.).clamp(151., 255.),
                    if muted { "Sessizde" } else { "Kulaklık sesi" },
                    &mut wanted,
                    0,
                    100,
                    "%",
                );
                if wanted != value {
                    match volume::level(Some(wanted)) {
                        Ok(v) => a.volume = Some(v),
                        Err(e) => a.msg = e.to_string(),
                    }
                }
            } else {
                text(
                    &p,
                    pos2(x + 232., y + 39.),
                    START,
                    "Ses düzeyi kullanılamıyor",
                    13.,
                    SUB,
                );
            }
            let info = if live && a.studio.tab == 4 && !a.prefs {
                "7.1   /   48 kHz".to_owned()
            } else if live {
                fs::read_to_string(a.dir.join("route.txt")).unwrap_or_default()
            } else {
                "Stereo çıkış".to_string()
            };
            text(
                &p,
                pos2(right - 235., y + 39.),
                END,
                if info.chars().count() > 29 {
                    "Ses aygıtı bekleniyor"
                } else {
                    &info
                },
                14.,
                if live { accent() } else { SUB },
            );
            if button(
                ui,
                rect(pos2(right - 216., y + 20.), 165., 38.),
                if live {
                    "Aktarımı durdur"
                } else {
                    "7.1 aktarımını aç"
                },
                "power",
                false,
            ) {
                profiles::exit();
                a.msg = match routing::switch(&a.dir, !live) {
                    Ok(()) => {
                        if live {
                            "Aktarım durdu. Windows çıkışını Cloud III olarak seçin.".into()
                        } else {
                            "7.1 aktarımı başlatıldı.".into()
                        }
                    }
                    Err(e) => e.to_string(),
                };
            }
            if button(
                ui,
                rect(pos2(right - 40., y + 20.), 40., 38.),
                "",
                if a.prefs { "back" } else { "gear" },
                false,
            ) {
                a.prefs = !a.prefs
            }
            let bottom = all.bottom() - 74.;
            p.hline(all.x_range(), bottom, Stroke::new(1.0f32, LINE));
            let foot = bottom + 18.;
            let status = rect(pos2(x, foot - 7.), w - 520., 56.);
            let mut sub = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(status)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            sub.add(
                egui::Label::new(egui::RichText::new(lang::msg(&a.msg)).color(SUB).size(13.))
                    .wrap(),
            )
            .on_hover_text(lang::msg(&a.msg));
            if button(
                ui,
                rect(pos2(right - 502., foot), 132., 38.),
                "Efektleri kapat",
                "",
                false,
            ) {
                a.apply(true)
            }
            if button(
                ui,
                rect(pos2(right - 360., foot), 108., 38.),
                "Sıfırla",
                "reset",
                false,
            ) {
                a.mix = Mix::default();
                a.msg = "Ayarlar sıfırlandı. Sese uygula ile etkinleştir.".into()
            }
            if button(
                ui,
                rect(pos2(right - 242., foot), 100., 38.),
                "Kaydet",
                "save",
                false,
            ) {
                a.save(false)
            }
            if button(
                ui,
                rect(pos2(right - 132., foot), 132., 38.),
                "Sese uygula",
                "ok",
                true,
            ) {
                a.apply(false)
            }
            crate::studio::tabs(a, ui, rect(pos2(x, y + 76.), w, 36.));
            let mut body = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(
                pos2(x, y + 120.),
                pos2(right, bottom - 5.),
            )));
            egui::ScrollArea::vertical()
                .id_salt((a.prefs, a.studio.tab))
                .auto_shrink([false, false])
                .show(&mut body, |ui| {
                    if !a.prefs && a.studio.tab != 0 {
                        crate::studio::content(a, ui);
                        return;
                    }
                    let width = ui.available_width();
                    let h = (bottom - y - 144.).max(594.);
                    let (r, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
                    if a.prefs {
                        details(a, ui, r, active, live);
                        return;
                    }
                    let top_h = (h * 0.515).max(304.);
                    chart(ui, rect(r.min, width, top_h), &mut a.mix, active, &a.dir);
                    let l = r.left();
                    let top = r.top() + top_h + 16.;
                    let cw = (width - 16.) * 0.54;
                    let ch = r.bottom() - top;
                    let p = ui.painter().clone();
                    let rhs = l + cw + 16.;
                    card(&p, rect(pos2(l, top), cw, ch));
                    card(&p, rect(pos2(rhs, top), width - cw - 16., ch));
                    title(&p, pos2(l + 22., top + 31.), "field", "Ses alanı");
                    if active {
                        text(
                            &p,
                            pos2(l + cw - 22., top + 31.),
                            END,
                            "7.1   /   8 kanal",
                            14.,
                            accent(),
                        )
                    } else if button(
                        ui,
                        rect(pos2(l + cw - 165., top + 15.), 144., 31.),
                        if a.mix.surround {
                            "Stereoya geç"
                        } else {
                            "Sanal 7.1 aç"
                        },
                        "",
                        false,
                    ) {
                        a.mix.surround = !a.mix.surround;
                    }
                    let spatial = active || a.mix.surround;
                    field(&p, pos2(l + 111., top + ch * 0.5 + 21.), &a.mix, spatial);
                    let start = l + 219.;
                    let len = cw - 245.;
                    if spatial {
                        slider(
                            ui,
                            pos2(start, top + 79.),
                            len,
                            "Genişlik",
                            &mut a.mix.width,
                            0,
                            100,
                            "%",
                        );
                        slider(
                            ui,
                            pos2(start, top + 141.),
                            len,
                            "Mesafe",
                            &mut a.mix.distance,
                            0,
                            100,
                            "%",
                        );
                        let mut toggles = ui.new_child(egui::UiBuilder::new().max_rect(rect(
                            pos2(start, top + 196.),
                            len,
                            62.,
                        )));
                        if !active {
                            toggles.checkbox(&mut a.mix.pre, lang::tr("Uygulama başına işle"));
                        }
                        toggles.add_enabled(
                            active || a.mix.pre,
                            egui::Checkbox::new(
                                &mut a.mix.swap,
                                lang::tr("Yan ve arka kanalları değiştir"),
                            ),
                        );
                    } else {
                        slider(
                            ui,
                            pos2(start, top + 120.),
                            len,
                            "Çapraz besleme",
                            &mut a.mix.space,
                            0,
                            100,
                            "%",
                        );
                    }
                    title(&p, pos2(rhs + 22., top + 31.), "tone", "Ton ve denge");
                    let span = r.right() - rhs - 48.;
                    let m = &mut a.mix;
                    let dy = (ch - 115.) / 3.;
                    for (i, (name, v, lo, hi)) in [
                        ("Bas güçlendirme", &mut m.bass, 0, 6),
                        ("Konuşma netliği", &mut m.clarity, 0, 6),
                        ("Sol / sağ denge", &mut m.balance, -12, 12),
                        (
                            if m.trim > 0 {
                                "Kazanç • bozulma riski"
                            } else {
                                "Ses kazancı"
                            },
                            &mut m.trim,
                            -18,
                            6,
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        slider(
                            ui,
                            pos2(rhs + 24., top + 64. + i as f32 * dy),
                            span,
                            name,
                            v,
                            lo,
                            hi,
                            "dB",
                        );
                    }
                });
        });
}

use super::*;
use egui::{
    pos2, vec2, Align2, CursorIcon, FontId, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui,
};
const BASE: C = C::from_rgb(12, 16, 23);
const CARD: C = C::from_rgb(22, 28, 39);
const LINE: C = C::from_rgb(43, 54, 71);
const LIT: C = C::from_rgb(231, 240, 249);
const SUB: C = C::from_rgb(159, 176, 198);
const BLUE: C = C::from_rgb(129, 171, 255);
use crate::studio::accent;
const START: Align2 = Align2::LEFT_CENTER;
const MID: Align2 = Align2::CENTER_CENTER;
const END: Align2 = Align2::RIGHT_CENTER;
fn rect(c: Pos2, w: f32, h: f32) -> Rect {
    Rect::from_min_size(c, vec2(w, h))
}
fn text(p: &Painter, at: Pos2, a: Align2, label: impl ToString, size: f32, col: C) {
    p.text(
        at,
        a,
        lang::msg(&label.to_string()),
        FontId::proportional(size),
        col,
    );
}
fn card(p: &Painter, r: Rect) {
    p.rect(r, 15., CARD, Stroke::new(1.0f32, LINE));
}
fn symbol(p: &Painter, c: Pos2, kind: &str, col: C, k: f32) {
    let a = |x: f32, y: f32| c + vec2(x * k, y * k);
    let s = Stroke::new(1.7 * k, col);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| a(x, y)).collect(), s));
    };
    match kind {
        "phones" => {
            let mut pts = vec![a(-8., 4.)];
            for i in 0..=24 {
                let t = i as f32 * std::f32::consts::PI / 24.;
                pts.push(a(-8. * t.cos(), -8. * t.sin()))
            }
            pts.push(a(8., 4.));
            p.add(Shape::line(pts, s));
            for x in [-6.5, 6.5] {
                p.rect_filled(
                    Rect::from_center_size(a(x, 4.), vec2(4., 8.) * k),
                    1.7 * k,
                    col,
                );
            }
            for (x, h) in [(-3., 1.8), (0., 4.), (3., 1.8)] {
                line(&[(x, 1. - h), (x, 1. + h)])
            }
        }
        "eq" => {
            for (x, h) in [(-8., 3.), (-4., 6.), (0., 9.), (4., 4.), (8., 7.)] {
                line(&[(x, -h), (x, h)])
            }
        }
        "field" => {
            p.circle_stroke(c, 8. * k, s);
            p.circle_filled(c, 2. * k, col);
            for (x, y) in [(0., -8.), (-7., 4.), (7., 4.)] {
                p.circle_filled(a(x, y), 2.3 * k, col);
            }
        }
        "tone" => {
            for (y, x) in [(-6., -3.), (0., 4.), (6., -1.)] {
                line(&[(-9., y), (9., y)]);
                p.circle(a(x, y), 2.3 * k, CARD, s);
            }
        }
        "save" => {
            line(&[
                (-7., -8.),
                (4., -8.),
                (8., -4.),
                (8., 8.),
                (-7., 8.),
                (-7., -8.),
            ]);
            line(&[(-4., 8.), (-4., 1.), (5., 1.), (5., 8.)]);
            line(&[(-3., -8.), (-3., -4.), (3., -4.), (3., -8.)]);
        }
        "ok" => line(&[(-7., 0.), (-2., 5.), (8., -6.)]),
        "reset" => {
            line(&[(-8., -8.), (-8., -2.), (-2., -2.)]);
            p.add(Shape::line(
                (0..=30)
                    .map(|i| {
                        let t = 3.6 + i as f32 * 0.165;
                        a(7. * t.cos(), 7. * t.sin())
                    })
                    .collect(),
                s,
            ));
        }
        "power" => {
            p.add(Shape::line(
                (0..=28)
                    .map(|i| {
                        let t = -0.9 + i as f32 * 0.177;
                        a(7.5 * t.cos(), 7.5 * t.sin())
                    })
                    .collect(),
                s,
            ));
            line(&[(0., -9.), (0., 0.)])
        }
        "gear" => {
            p.circle_stroke(c, 6.8 * k, s);
            p.circle_stroke(c, 2.5 * k, s);
            for i in 0..8 {
                let t = i as f32 * std::f32::consts::FRAC_PI_4;
                line(&[(7. * t.cos(), 7. * t.sin()), (9.5 * t.cos(), 9.5 * t.sin())])
            }
        }
        "back" => line(&[(4., -7.), (-4., 0.), (4., 7.)]),
        _ => {}
    }
}
fn button(ui: &mut Ui, r: Rect, label: &str, icon: &str, primary: bool) -> bool {
    let res = ui
        .interact(r, ui.id().with((label, icon)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    let hover = res.hovered();
    let color = if primary {
        BASE
    } else if hover {
        C::WHITE
    } else {
        LIT
    };
    let fill = if primary {
        if hover {
            C::from_rgb(122, 248, 223)
        } else {
            accent()
        }
    } else if hover {
        C::from_rgb(51, 65, 83)
    } else {
        C::from_rgb(34, 43, 59)
    };
    p.rect_filled(r, 8., fill);
    if !icon.is_empty() {
        symbol(
            p,
            if label.is_empty() {
                r.center()
            } else {
                pos2(r.left() + 19., r.center().y)
            },
            icon,
            color,
            0.9,
        );
    }
    if !label.is_empty() {
        let available = r.width() - if icon.is_empty() { 6. } else { 36. };
        let w = p
            .layout_no_wrap(lang::tr(label).to_owned(), FontId::proportional(14.), color)
            .size()
            .x;
        let font = (14. * available / w.max(1.)).clamp(10., 14.);
        text(
            p,
            r.center() + vec2(if icon.is_empty() { 0. } else { 10. }, 0.),
            MID,
            label,
            font,
            color,
        )
    }
    res.clicked()
}
fn title(p: &Painter, at: Pos2, icon: &str, t: &str) {
    symbol(p, at + vec2(10., 0.), icon, accent(), 1.);
    text(p, at + vec2(32., 0.), START, t, 19., LIT)
}
fn slider(
    ui: &mut Ui,
    at: Pos2,
    width: f32,
    name: &str,
    v: &mut i32,
    lo: i32,
    hi: i32,
    unit: &str,
) {
    let r = rect(at + vec2(0., 15.), width, 22.);
    let res = ui
        .interact(r, ui.id().with(name), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeHorizontal);
    if let Some(pt) = res.interact_pointer_pos() {
        *v = (lo as f32 + (hi - lo) as f32 * ((pt.x - r.left()) / width).clamp(0., 1.)).round()
            as i32
    }
    if res.double_clicked() {
        *v = 0
    }
    let p = ui.painter();
    text(
        p,
        at,
        START,
        name,
        14.,
        if name.contains("riski") { C::GOLD } else { LIT },
    );
    text(
        p,
        at + vec2(width, 0.),
        END,
        format!("{} {unit}", *v),
        14.,
        accent(),
    );
    let y = r.center().y;
    let x = |t: i32| pos2(at.x + width * (t - lo) as f32 / (hi - lo) as f32, y);
    p.line_segment([x(lo), x(hi)], Stroke::new(4.0f32, LINE));
    p.line_segment(
        [x(if lo < 0 && hi > 0 { 0 } else { lo }), x(*v)],
        Stroke::new(4.0f32, accent()),
    );
    p.circle(
        x(*v),
        if res.hovered() { 7. } else { 5.5 },
        LIT,
        Stroke::new(1.5f32, accent()),
    );
}
fn chart(ui: &mut Ui, r: Rect, m: &mut Mix, active: bool, dir: &Path) {
    let p = ui.painter().clone();
    card(&p, r);
    let l = r.left() + 22.;
    let t = r.top();
    title(&p, pos2(l, t + 31.), "eq", "Ekolayzır");
    let mut options =
        ui.new_child(egui::UiBuilder::new().max_rect(rect(pos2(l + 157., t + 20.), 278., 26.)));
    let mut auto = profiles::enabled();
    if options.checkbox(&mut auto,lang::tr("Otomatik oyun profilleri")).on_hover_text(lang::tr("Oyun açılınca EQ uygulanır ve bildirim gönderilir. Kapanınca önceki profil geri gelir. MW4, ortak CoD HQ işlemini de tanır.")).changed(){profiles::toggle()}
    text(
        &p,
        pos2(r.right() - 23., t + 31.),
        END,
        format!(
            "Ön kazanç    {} dB",
            if active {
                let mut eq = m.clone();
                eq.surround = false;
                eq.space = 0;
                eq.headroom()
            } else {
                m.headroom()
            }
        ),
        14.,
        SUB,
    );
    let mut x = l;
    let scale = ((r.width() - 44.) / 858.).min(1.);
    for (i, (label, eq)) in PRESETS.into_iter().enumerate() {
        let size = if label.starts_with("Vincent") {
            112.
        } else if label == "Konuşma" {
            89.
        } else {
            72.
        };
        let size = size * scale;
        if button(ui, rect(pos2(x, t + 56.), size, 30.), label, "", m.eq == eq) {
            if i >= 7 {
                *m = profiles::game_mix(dir, i)
            } else {
                m.eq = eq
            }
        }
        x += size + 7. * scale;
    }
    let g = Rect::from_min_max(pos2(l + 52., t + 125.), r.right_bottom() - vec2(43., 38.));
    let dx = g.width() / 9.;
    let y = |v: f32| g.center().y - g.height() * v / 240.;
    for v in [-12, -6, 0, 6, 12] {
        let yy = y(v as f32 * 10.);
        p.hline(
            g.x_range(),
            yy,
            Stroke::new(
                1.0f32,
                if v == 0 {
                    C::from_rgb(66, 85, 107)
                } else {
                    LINE
                },
            ),
        );
        text(
            &p,
            pos2(l + 21., yy),
            END,
            if v == 0 {
                "0".to_string()
            } else {
                format!("{v:+}")
            },
            12.,
            SUB,
        )
    }
    let mut points = Vec::new();
    for i in 0..10 {
        let xx = g.left() + i as f32 * dx;
        p.vline(xx, g.y_range(), Stroke::new(1.0f32, LINE));
        let hit = Rect::from_center_size(pos2(xx, g.center().y), vec2(dx * 0.9, g.height() + 24.));
        let res = ui
            .interact(hit, ui.id().with(("band", i)), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeVertical);
        if let Some(at) = res.interact_pointer_pos() {
            m.eq[i] = ((g.center().y - at.y) / g.height() * 240.)
                .round()
                .clamp(-120., 120.) as i32;
        }
        if res.double_clicked() {
            m.eq[i] = 0;
        }
        let selected = res.hovered() || res.dragged();
        let pt = pos2(xx, y(m.eq[i] as f32));
        if selected {
            p.vline(xx, g.y_range(), Stroke::new(1.0f32, accent()));
        }
        let f = FREQ[i];
        text(
            &p,
            pos2(xx, g.bottom() + 19.),
            MID,
            if f >= 1000 {
                format!("{}k", f / 1000)
            } else {
                f.to_string()
            },
            13.,
            if selected { LIT } else { SUB },
        );
        text(
            &p,
            pos2(xx, t + 104.),
            MID,
            format!("{:+.1}", m.eq[i] as f32 / 10.),
            13.,
            if selected { LIT } else { accent() },
        );
        points.push((pt, selected));
    }
    let mut mesh = Mesh::default();
    for i in 0..10 {
        let pt = points[i].0;
        mesh.colored_vertex(pt, C::from_rgba_unmultiplied(43, 214, 196, 83));
        mesh.colored_vertex(
            pos2(pt.x, g.bottom()),
            C::from_rgba_unmultiplied(48, 144, 255, 5),
        );
        if i > 0 {
            let j = 2 * i as u32;
            mesh.add_triangle(j - 2, j - 1, j);
            mesh.add_triangle(j, j - 1, j + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    p.add(Shape::line(
        points.iter().map(|t| t.0).collect(),
        Stroke::new(2.4f32, accent()),
    ));
    for (pt, hover) in points {
        if hover {
            p.circle_filled(pt, 13., C::from_rgba_unmultiplied(53, 233, 223, 52));
        }
        p.circle(
            pt,
            if hover { 7. } else { 5.5 },
            BASE,
            Stroke::new(2.4f32, accent()),
        );
    }
}
fn field(p: &Painter, c: Pos2, m: &Mix, enabled: bool) {
    let depth = 62. + m.distance as f32 * 0.17;
    let w = 0.69 + m.width as f32 * 0.003;
    for radius in [86., 63., 39.] {
        p.circle_stroke(c, radius, Stroke::new(1.0f32, LINE));
    }
    for i in 0..48 {
        let d = vec2((i as f32 * 0.1309).sin(), (i as f32 * 0.1309).cos());
        p.line_segment(
            [c + d * 86., c + d * 89.],
            Stroke::new(1.0f32, SUB.gamma_multiply(0.45)),
        );
    }
    let mut nodes = vec![("L", -65., -57.), ("R", 65., -57.)];
    if enabled {
        nodes.extend([
            ("C", 0., -80.),
            ("SL", -94., 0.),
            ("SR", 94., 0.),
            ("BL", -63., depth),
            ("BR", 63., depth),
            ("LFE", 0., 45.),
        ])
    }
    for (name, x, y) in nodes {
        let pt = c + vec2(x * w, y);
        let col = if y > 0. { BLUE } else { accent() };
        p.line_segment([c, pt], Stroke::new(1.0f32, col.gamma_multiply(0.35)));
        p.circle(pt, 14., C::from_rgb(24, 45, 60), Stroke::new(1.0f32, col));
        text(p, pt, MID, name, 11.5, col);
    }
    p.circle_filled(c, 23., BASE);
    symbol(p, c, "phones", accent(), 1.5);
}
