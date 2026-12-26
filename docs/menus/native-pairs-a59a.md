# Atomic: сравнение обычного GUI Windows/Linux на a59a

Сборка `a59adfb082baa2327cc2530421f75fa4e1d719c7`, [native run 52006215976](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52006215976). Это проверка равенства реально полученных квитанций Atomic на двух ОС, не oracle оригинальной Java 26.4 и не pixel-by-pixel сравнение PNG.

| Наблюдение | Linux | Windows | Между ОС |
|---|---:|---:|---|
| PNG с привязанной квитанцией after present | 77 | 77 | 77/77 квитанций полностью совпадают |
| Экранов этих квитанций | 17 | 17 | одинаковый набор |
| Экземпляров контролов | 819 | 819 | одинаковые полные записи, порядок, состояния, rect, label/detail, presentation, language/context |
| Различных буквальных пар (screen,id) в PNG-квитанциях | 202 | 202 | одинаковый набор |
| Отдельных RAW after-present контейнерных квитанций | 3 | 3 | 3/3 полностью совпадают |
| Logical slot instances в RAW | 130 | 130 | одинаковая полная геометрия, порядок, labels, kind, состояния и context |
| Объединение PNG+RAW: экранов | **19** | **19** | одинаковый набор: +workbench, +furnace |
| Объединение: экземпляров / буквальных пар (screen,id) | 949 / 287 | 949 / 287 | одинаковый набор; повтор inventory не даёт новые literal IDs |

Для каждого из 77 именованных PNG проверены наличие ZIP member, PNG signature, IHDR и соответствие размера квитанции. Изображения не сравниваются попиксельно. Повтор в `outcomes.json` и `container-receipts.json` проверяется на совпадение и не засчитывается дважды. 202 — буквальные видимые пары, а не 310 документированных контекстных идентичностей: семейства слотов, видимые строки мира, страницы Creative и альтернативные контексты не превращаются автоматически в новые функции.

Отдельные `armor/container-receipts.json:observed_render_receipts` не имеют связанного PNG; это RAW after-present geometry/control metadata. На обеих ОС полные три квитанции совпадают, включая язык `ru`, контекст `mode=survival; network=offline; origin=world`, размер 1000×680 и каждую координату и состояние. Все 130 записей — actual logical slots; label metadata на английском не является текстом, отрисованным в каждом слоте.

| RAW экран | Фактические слоты на каждой ОС | Примеры совпадающих rect (x,y,w,h), px |
|---|---|---|
| inventory | 45 = 9 hotbar + 27 bag + 4 input + 1 output + 4 gear | hot.0 (238,516,48,48); armor.0 (676,176,48,48) |
| workbench | 46 = 9 hotbar + 27 bag + 9 input + 1 output | ingredient.0 (366,168,48,48); output (600,218,48,48) |
| furnace | 39 = 9 hotbar + 27 bag + 1 input + 1 fuel + 1 output | input (366,166,48,48); fuel (366,270,48,48); output (586,218,48,48) |

Все 19 экранов имеют прямое наблюдение на обеих ОС; 17 — с PNG-квитанциями, 2 дополнительных — исключительно RAW в этом сравнении. Никаких несовпавших или отсутствующих пар: 77/77 PNG-bound receipt и 3/3 RAW receipt. Это не доказательство всех вариантов действий, полной матрицы, оригинального интерфейса либо попиксельного равенства.

Архивы (не входят в репозиторий):

- [Linux menu 17935220757](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52006215976/artifacts/17935220757), SHA256 `43d6aa6527287596693ecf8492283f18ea5f3f96b50e037407346fa6e5cf0fa0`
- [Windows menu 17934916201](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52006215976/artifacts/17934916201), SHA256 `9188b51668f5b2f1785d173124df492de5b920ffbd309addf495a6788dceb4f7`
- [Linux armor 17935337333](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52006215976/artifacts/17935337333), SHA256 `ccdf805beafede16cb6d22c1dd415887ad6581581c9e4c4972dede786f4524a2`
- [Windows armor 17936395174](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52006215976/artifacts/17936395174), SHA256 `83eed35770112f44707c312ee6a1d7a7297128bd3be56e891ea60dcf0839e1c3`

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
