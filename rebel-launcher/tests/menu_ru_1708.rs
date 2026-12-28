#![allow(dead_code)]
#[path = "../src/client_menu/model.rs"]
mod model;
use model::*;
#[test]
fn labels_and_availability_match_the_twelve_audited_1706_rows() {
    // ID-based assertions: a corrected label cannot silently change which control was checked.
    let prefs=Options::default();
    let mut actual=Vec::new();
    for page in [Page::Graphics,Page::Online,Page::Packs,Page::Accessibility] {
        actual.extend(options_page(page,&prefs));
    }
    let checks=[
        ("graphics.render_distance","Прорисовка",None),
        ("graphics.scale","Интерфейс",Some(Action::Scale)),
        ("graphics.vsync","V-Sync",None),
        ("online.realms_notifications","Новости и приглашения",None),
        ("packs.folder","Папка с наборами",Some(Action::OpenPackFolder)),
        ("accessibility.damage_tilt","Наклон при уроне",None),
        ("accessibility.distortion","Эффекты укачивания",None),
        ("accessibility.fov_effects","Эффекты поля зрения",None),
        ("accessibility.hide_lightning","Скрывать зарницы",None),
        ("accessibility.high_contrast","Контрастный режим",None),
        ("accessibility.notification_time","Время уведомления",None),
        ("accessibility.panorama_speed","Вращение фона",None),
    ];
    let mut bad=Vec::new();
    for (id,caption,action) in checks {
        let rows: Vec<_>=actual.iter().filter(|row| row.id==id).collect();
        assert_eq!(rows.len(),1,"expected one stable control: {id}");
        let row=rows[0];
        if row.label.ru!=caption {bad.push(id);}
        assert_eq!(row.action,action,"labels must not enable an unimplemented action");
    }
    assert!(bad.is_empty(),"wrong RU labels: {bad:?}");
}
