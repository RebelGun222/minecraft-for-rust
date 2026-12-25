# Парный офлайн-аудит Atomic / Java 26.4 final (dev-only)

Никакой загрузки игры, ресурсов, авторизации, выполнения команд из JSON, записи миров или изменений игрового кода. Python 3 standard library. Инструмент **сопоставляет наблюдения**, не снимает их с Java. Законная native Java среда и независимые временные профили потребуются владельцу/тестеру отдельно. Данные не превращаются в runtime; synthetic тесты проверяют только компаратор, даже если два числа совпали. Нет общего процента паритета.

## Воспроизведение

```
python -m unittest -v
python compare.py --manifest fixtures/manifest.json --atomic fixtures/atomic-observed.jsonl --java fixtures/java-observed.jsonl --data fixtures/expected-from-data.jsonl
```

Синтетический пример напечатает `match`, `actual_pairs_manually_reviewed: 0`, exit 2. Отсутствие Java файла (не указывать `--java`) также 0 actual paired. 0 exit только когда ВСЕ конкретные cases в переданном manifest имеют отмеченные вручную review runtime пары и совпали; 1 подтверждённое вручную расхождение, 2 неполное/неподтверждённое сравнение, 3 schema/duplicate/extra/invalid. Это строго локальная область данного manifest, не вся игра и не весь каталог D00–D29. `java_comparison` и `data_comparison` независимы. Поля `actual_pairs_manually_reviewed` и `actual_pair_mismatches` — счётчики только таких пар; claimed capture source не доказательство.

## Формат

Manifest JSON `{schema:1,target:{edition:"Java",version:"26.4"},cases:[...]}`. Каждый case: `id` (`D00.name` ... `D29.name`), `context:{mode,clock,ticks,inputs}`, `outputs:{observable:{kind:"exact"}|{kind:"absolute-number",tolerance,unit}}`. Manifest составляет независимый тестер до наблюдений, конкретизирует все нужные выходы и единицы. Input включает difficulty, dimension, seed/fixture digest, настройки, точные события и их ticks где применимо; не считать произвольное стандартное значение подразумеваемым. `ticks` фиксирует точки измерения, не случайно измеренный результат; при event-based наблюдениях заранее допускается `[]` с явно обозначенным clock и последовательностью событий. Не переводить физический tick в wall-clock или наоборот без separate test; несопоставимые context получают `incomparable`. Вложенные inventory/state/coordinates допускаются как JSON exact: одинаковые ключи/типы/значения/порядок массивов. Не подменять отсутствие поля нулём/air. `null` неизвестно — reject; реально empty inventory задаётся `[]`, точный int0 — допустимо. Floats только отдельные scalar observables с tolerance и unit (даже tolerance=0 явный); для массивов координат — отдельные x/y/z либо точные fixed-point ints с документированным scale. Обе стороны обязаны иметь полный roster выходов; одинаково неполный набор не даёт match. Если нужен снимок всех слотов, manifest должен явно задать полную нумерацию и capture protocol; сравнение не может само подтвердить полноту вложенного массива, только совпадение предоставленного содержания.

Recording JSONL, одна строка на case, точные поля: `schema`, `source` (`java-observed`, `atomic-observed`, `expected-from-data`), `target`, `build` (точный commit/PE hash/native version), `capture` (`runtime`,`synthetic`,`diagnostic`,`data`), `id`, `context`, `status` (`observed`,`unsupported`,`error`), `outputs`, `reason`. Для `observed` reason пустая строка и все output keys. Для unsupported/error reason обязателен, outputs `{}`. Missing ID и side обозначаются отдельно; extra ID и duplicate ID/JSON key, неизвестное поле и версия — ошибка. Файлы ≤16MiB; записи не интерпретируются как команды. Сравнение strict type, включая bool≠int. Укажите полный план кейсов, иначе маленький выборочный roster не доказывает покрытие.

### Внешний receipt, НЕ криптографическое удостоверение

Чтобы runtime пара учитывалась, проверяющий должен лично сверить внешние следы (точный artifact, capture log/video, подпись при наличии и одноразовый профиль, одинаковый setup), создать отдельно от observations JSON:

```
{"schema":1,"receipts":[{"source":"java-observed","sha256":"<64 lower-case hex exact recording bytes>","build":"<exact recording build>","external_evidence":"<externally reviewed capture reference>","reviewer":"<reviewer>","review":"external-manual-runtime-capture-review"}]}
```

Добавить аналогичный receipt Atomic; запустить `--receipts reviewed.json --reviewed-receipts` только после внешней сверки. SHA проверяет привязку к байтам, build и runtime capture consistency; не идентифицирует автора и НЕ аутентифицирует источник. Сама строка `java-observed`, receipt JSON, даже флаг не подтверждают фактический запуск; это ручная процедура, ответственность тестера, без доверенного attestation. Без флага или обеих receipts actual pairs=0. `diagnostic`, `synthetic`, `expected-from-data` никогда не допускаются в этот счётчик. Фальсифицировать review нельзя; unit test заведомо симулирует receipt только в временной папке, не считает это реальным Java. Не использовать вывод компаратора как единственную проверку публикации.

## Адаптер существующего `--atomic-verify`

```
python adapt_atomic_verify.py atomic-verify.json --build '<точный commit и executable SHA>' > atomic-diag.jsonl
python adapt_atomic_verify.py atomic-verify.json --build '<тот же build>' --manifest > diagnostic-manifest.json
python compare.py --manifest diagnostic-manifest.json --atomic atomic-diag.jsonl
```

Для старых отчётов schema 1 адаптер сохраняет три наблюдения. Это время первой добычи бревна (D20), количество брёвен после двух открытий мира (D09) и координата Z после 15 шагов по 0,05 секунды в сторону стены (D13).

При наличии измерений `jump_mining` дополнительно выводятся `D20.jump-stone` и `D21.jump-pickup`. В подготовленном мире игрок непрерывно целится в центр камня деревянной киркой и прыгает на 23-м тике. Адаптер берёт из отчёта число тиков на земле и в воздухе, износ, задержку подбора и количество булыжника. При проверке подбора положение игрока фиксируется в момент разрушения блока. Пропущенные поля внутри `jump_mining` считаются ошибкой.

Все эти строки помечаются `diagnostic`. Без независимых записей Java и проверенных свидетельств запуска результат остаётся неполным (код 2, ноль подтверждённых пар). Протокол описывает работу контроллера Atomic и не измеряет частоту кадров или реальное время работы сервера.


## Каталог D00–D29: превратить каждую строку в конкретный manifest case

| ID | конкретизация обязательных inputs | наблюдения |
|---|---|---|
| D00 | обе exact versions, boot settings | edition/version/build metadata (сверяются как setup, не одинаковый build) |
| D01 | закрытый новый world, copied read-only | member names, bytes/magic, hash per member |
| D02 | region -1/-1, chunk -513/512, section positions | exact palette IDs/properties, all 4096 names+states |
| D03 | compression, external flag, truncation per fixture | accept/refuse and no writes |
| D04 | one copied native region, export to isolated copy | block identity, player state, chest stacks, readback |
| D05 | seed42/43/-1; XZ -16..15; y windows absolute | per-cell states/fluid/biome + missing-domain roster |
| D06 | y -96/-65/-64/31/32/319/320, XZ boundaries | valid/out-of-domain, block query |
| D07 | steps +X 8/16/32/128 | loaded chunk set, position, boundary |
| D08 | load idle, F5, normal close | file roster/hash before/after, camera separately |
| D09 | walk +4X,-2Z rotate and reopen twice | coordinate, heading, inventory, state, reopen count |
| D10 | frozen prior save fixture per edition | actual format migration, original hashes, preserved data |
| D11 | declared storage stress and capacity | accepted/denied, full contents, hash before/after |
| D12 | block state incl context and coordinates | collision/outline/interaction/camera/occlusion separate axes |
| D13 | .5/.6 step, gate, walls, headroom | feet/eye XYZ, grounded, collision, contact |
| D14 | distances 4.40/4.50/4.51/4.75/5/5.01 | ray hit, action outcome, actual block change |
| D15 | W, W+D, release, Ctrl+W, Shift+W | tick1/2/5/10/20 XYZ and speed, stance |
| D16 | jump/ceiling, fall3/4/10/37, void | position, velocity, health, landing and respawn tick |
| D17 | controlled fluid geometry | breath, movement, ray, position |
| D18 | default Creative double Space versus F | flight mode, XYZ, controls, bounds |
| D19 | 20/60/144Hz, 100/200ms stalls | native logical ticks and separate wall time, progress |
| D20 | dry/suspended/submerged, declared tool+enchants, exact state | progress, removal tick, tool damage, drops, inventory |
| D21 | same block break, precise player pose | dropped item velocity, age, first pickup tick, inventory |
| D22 | defaults WASD/Space/E | action trace, active page/hotbar |
| D23 | F5 twice | perspective and file write, independent outcomes |
| D24 | Esc, resume, return, exit and reopen | screen/action/persisted block/slot |
| D25 | named A/B world create, exact settings | available settings, applied seed/mode/difficulty |
| D26 | actual graphics, bindings, locale, accessibility | persisted values plus runtime effect, mouse angle |
| D27 | 2x2/3x3, Tab/arrow/Enter/Space/R/Shift+R | exact selected slots/action/consumed/output |
| D28 | private authorized loopback LAN, version protocol | join, shared block and inventory, reconnect |
| D29 | own tiny legal test pack | metadata result, admitted keys and actual rendered sentinel |

Use finite cases e.g. `D14.reach450`, `D14.reach451`; no giant manifest claims from one sample. Current menu limitations already audited: Singleplayer/Options/Game creation subset, no actual LAN join, no seed entry, F5 saves instead of perspective, no Recipe Repeat R, no full keyboard navigation, 2/12 graphics rows actionable; full native Java and Windows candidate runtime pairs still need independent capture. This development tool changes none of them.
