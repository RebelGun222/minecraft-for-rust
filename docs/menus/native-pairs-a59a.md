# Atomic: сравнение обычного GUI Windows/Linux на a59a

Сборка `a59adfb082baa2327cc2530421f75fa4e1d719c7`, [native run 52006215976](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52006215976). Это проверка равенства реально полученных квитанций Atomic на двух ОС, не oracle оригинальной Java 26.4 и не pixel-by-pixel сравнение PNG.

| Наблюдение | Linux | Windows | Между ОС |
|---|---:|---:|---|
| PNG с привязанной квитанцией after present | 77 | 77 | 77/77 квитанций полностью совпадают |
| Экранов этих квитанций | 17 | 17 | одинаковый набор |
| Экземпляров контролов | 819 | 819 | одинаковые полные записи, порядок, состояния, rect, label/detail, presentation, language/context |
| Различных буквальных пар (screen,id) | 202 | 202 | одинаковый набор |

Для каждого из 77 именованных PNG проверены наличие ZIP member, PNG signature, IHDR и соответствие размера квитанции. Изображения не сравниваются попиксельно. Повтор в `outcomes.json` и `container-receipts.json` проверяется на совпадение и не засчитывается дважды. 202 — буквальные видимые пары, а не 310 документированных контекстных идентичностей: семейства слотов, видимые строки мира, страницы Creative и альтернативные контексты не превращаются автоматически в новые функции.

Отдельные `armor/container-receipts.json:observed_render_receipts` не имеют связанного PNG; это RAW after-present geometry/control metadata. На Linux подтвердились inventory 45 (9 hotbar+27 bag+4 input+1 output+4 gear), workbench 46 (9+27+9+1) и furnace 39 (9+27+input+fuel+output). Все 130 записей — actual logical slots, не лейблы, отрисованные как текст в каждом слоте. Windows armor ещё не получен в срезе этой заметки: сравнение двух ОС для workbench/furnace не заявляется.

Архивы (не входят в репозиторий):

- [Linux menu 17935220757](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52006215976/artifacts/17935220757), SHA256 `43d6aa6527287596693ecf8492283f18ea5f3f96b50e037407346fa6e5cf0fa0`
- [Windows menu 17934916201](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52006215976/artifacts/17934916201), SHA256 `9188b51668f5b2f1785d173124df492de5b920ffbd309addf495a6788dceb4f7`
- [Linux armor 17935337333](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52006215976/artifacts/17935337333), SHA256 `ccdf805beafede16cb6d22c1dd415887ad6581581c9e4c4972dede786f4524a2`

Воспроизводимость (доступны только читаемые архивы, игра не запускается):

```sh
python tools/native-menu-pairs264/compare.py \
  --menu-linux /path/Atomic-current-menu-Linux-a59a.zip \
  --menu-windows /path/Atomic-current-menu-Windows-a59a.zip \
  --armor-linux /path/Atomic-current-armor-Linux-a59a.zip \
  --armor-windows /path/Atomic-current-armor-Windows-a59a.zip
python -m unittest discover -s tools/native-menu-pairs264 -v
```

Для проверки только 77 PNG-квитанций можно не указывать оба `--armor-*`; тогда RAW секция будет `null`, а не green. Если обе armor записи предоставлены, скрипт требует workbench и furnace с каждой ОС, сохраняет повторные кадры и точный порядок, сравнивает все поля и выводит конкретные различия. Он сообщает SHA256 реальных входов и наблюдаемые группы/координаты слотов; несовпадение даёт ненулевой код возврата.
